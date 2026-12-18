//! Public grammar. Valid source is ASCII. Drafts may include arbitrary text.
use super::*;
use std::ops::Range as Bytes;
pub const START: &str = "Join(\n  Orbit(9, 84),\n  Sparks(9),\n  Halo(38 + 8 * sin(3.0 * t))\n)";
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Span {
    pub token: Bytes<usize>,
    pub all: Bytes<usize>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Text {
    pub raw: String,
    pub spans: BTreeMap<Path, Span>,
    pub error: Option<(usize, String)>,
}
struct Tree {
    node: Node,
    span: Span,
    kids: Vec<Tree>,
}
impl Tree {
    fn new(op: &str, token: Bytes<usize>, all: Bytes<usize>, kids: Vec<Self>) -> Self {
        Self {
            node: Node::call(op, vec![]),
            span: Span { token, all },
            kids,
        }
    }
    fn finish(mut self, p: &mut Path, spans: &mut BTreeMap<Path, Span>) -> Node {
        spans.insert(p.clone(), self.span);
        for (i, k) in self.kids.into_iter().enumerate() {
            p.push(i);
            self.node.args.push(k.finish(p, spans));
            p.pop();
        }
        self.node
    }
}
type Result<T> = std::result::Result<T, (usize, String)>;
struct Parser<'a> {
    s: &'a str,
    pos: usize,
    lib: &'a Library,
    params: &'a [Input],
    budget: usize,
}
pub fn alias(name: &str) -> &str {
    match name {
        "sin" => "Sine",
        "cos" => "Cosine",
        "t" => "Time",
        "i" => "Index",
        "Offset" => "Move",
        _ => name,
    }
}
pub fn symbol(op: &str) -> &str {
    match op {
        "Sine" => "sin",
        "Cosine" => "cos",
        "Time" => "t",
        "Index" => "i",
        _ => op,
    }
}
impl Parser<'_> {
    fn peek(&self) -> u8 {
        self.s.as_bytes().get(self.pos).copied().unwrap_or(0)
    }
    fn ws(&mut self) {
        while self.peek().is_ascii_whitespace() {
            self.pos += 1
        }
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<Tree> {
        self.ws();
        let start = self.pos;
        if depth > 36 || self.budget == 0 {
            return Err((start, "Expression is too deep or large".into()));
        }
        self.budget -= 1;
        let mut lhs = match self.peek() {
            b'(' => {
                self.pos += 1;
                let mut n = self.expr(0, depth + 1)?;
                self.close(start)?;
                n.span.all = start..self.pos;
                n
            }
            b'+' | b'-'
                if !matches!(self.s.as_bytes().get(start + 1), Some(b'0'..=b'9' | b'.')) =>
            {
                let neg = self.peek() == b'-';
                self.pos += 1;
                let child = self.expr(3, depth + 1)?;
                let end = child.span.all.end;
                if neg {
                    Tree::new("Negate", start..start + 1, start..end, vec![child])
                } else {
                    let mut n = child;
                    n.span.all.start = start;
                    n
                }
            }
            b'0'..=b'9' | b'.' | b'-' | b'+' => {
                if matches!(self.peek(), b'-' | b'+') {
                    self.pos += 1
                }
                while self.peek().is_ascii_digit() {
                    self.pos += 1
                }
                if self.peek() == b'.' {
                    self.pos += 1;
                    while self.peek().is_ascii_digit() {
                        self.pos += 1
                    }
                }
                if matches!(self.peek(), b'E' | b'e') {
                    self.pos += 1;
                    if matches!(self.peek(), b'-' | b'+') {
                        self.pos += 1
                    }
                    while self.peek().is_ascii_digit() {
                        self.pos += 1
                    }
                }
                let value = self.s[start..self.pos]
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or((start, "Expected a finite number".into()))?;
                let mut n = Tree::new("", start..self.pos, start..self.pos, vec![]);
                n.node.value = value;
                n
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.call(start, depth)?,
            _ => return Err((start, "Expected a number or function".into())),
        };
        let mut chain = 0;
        loop {
            self.ws();
            let (prec, op) = match self.peek() {
                b'+' => (1, "Plus"),
                b'-' => (1, "Minus"),
                b'*' => (2, "Times"),
                b'/' => (2, "Divide"),
                _ => break,
            };
            if prec < min {
                break;
            }
            chain += 1;
            if chain > 36 {
                return Err((self.pos, "Formula is too long".into()));
            }
            let i = self.pos;
            self.pos += 1;
            let rhs = self.expr(prec + 1, depth + 1)?;
            lhs = Tree::new(op, i..i + 1, start..rhs.span.all.end, vec![lhs, rhs]);
        }
        Ok(lhs)
    }
    fn call(&mut self, start: usize, depth: usize) -> Result<Tree> {
        while self.peek().is_ascii_alphanumeric() || self.peek() == b'_' {
            self.pos += 1
        }
        let end = self.pos;
        let name = &self.s[start..end];
        self.ws();
        if self.peek() != b'('
            && let Some(i) = self.params.iter().position(|p| p.name == name)
        {
            return Ok(Tree::new(
                &["$", &i.to_string()].concat(),
                start..end,
                start..end,
                vec![],
            ));
        }
        let (key, spec) = self
            .lib
            .iter()
            .find(|(_, s)| s.name == alias(name) && !s.hidden)
            .ok_or_else(|| (start, format!("Unknown name {name}")))?;
        if matches!(name, "t" | "i")
            || (spec.inputs.is_empty() && self.peek() != b'(' && self.lib.contains_key("@vector"))
        {
            return Ok(Tree::new(key, start..end, start..end, vec![]));
        }
        if self.peek() != b'(' {
            return Err((end, format!("Expected ( after {name}")));
        }
        let open = self.pos;
        self.pos += 1;
        self.ws();
        let mut kids = vec![];
        if self.peek() != b')' && self.pos < self.s.len() {
            loop {
                let arg = self.expr(0, depth + 1)?;
                let i = if key == "Join" { 0 } else { kids.len() };
                let slot = spec
                    .inputs
                    .get(i)
                    .ok_or_else(|| (arg.span.all.start, format!("Too many inputs for {name}")))?;
                let kind = if arg.node.literal() {
                    Number
                } else if let Some(i) = arg.node.param() {
                    self.params[i].kind
                } else {
                    self.lib[&arg.node.op].output
                };
                if slot.kind != kind {
                    return Err((
                        arg.span.all.start,
                        format!("{name} · {} expects a {:?}", slot.name, slot.kind),
                    ));
                }
                if arg.node.literal() && !slot.range.valid(arg.node.value) {
                    let r = slot.range;
                    return Err((
                        arg.span.token.start,
                        format!(
                            "{name} · {} needs {}…{} {}",
                            slot.name, r.min, r.max, r.unit
                        ),
                    ));
                }
                kids.push(arg);
                self.ws();
                if self.peek() != b',' {
                    break;
                }
                self.pos += 1;
            }
        }
        self.close(open)?;
        let len = kids.len();
        if if key == "Join" {
            !(2..=8).contains(&len)
        } else {
            len != spec.inputs.len()
        } {
            return Err((start, format!("Expected {}", spec.signature())));
        }
        Ok(Tree::new(key, start..end, start..self.pos, kids))
    }
    fn close(&mut self, i: usize) -> Result<()> {
        self.ws();
        if self.peek() != b')' {
            return Err((i, "Unclosed ( · expected )".into()));
        }
        self.pos += 1;
        Ok(())
    }
}
impl Text {
    pub fn parse(raw: &str, lib: &Library, params: &[Input]) -> Result<(Self, Node)> {
        let mut p = Parser {
            s: raw,
            pos: 0,
            lib,
            params,
            budget: 850,
        };
        let tree = p.expr(0, 0)?;
        if p.pos != raw.len() {
            return Err((p.pos, "Unexpected text after expression".into()));
        }
        let mut text = Self {
            raw: raw.to_owned(),
            ..default()
        };
        let root = tree.finish(&mut vec![], &mut text.spans);
        Ok((text, root))
    }
    pub fn display(root: &Node, lib: &Library, params: &[Input]) -> Self {
        let raw = print(root, lib, params, 0, 38);
        Self::parse(&raw, lib, params)
            .map(|p| p.0)
            .unwrap_or_else(|e| Self {
                raw,
                error: Some(e),
                ..default()
            })
    }
    pub fn update(&self, before: &Node, after: &Node, lib: &Library, params: &[Input]) -> Self {
        if self.error.is_some() {
            return self.clone();
        }
        let mut raw = self.raw.clone();
        let mut changes = vec![];
        let mut covered: Vec<Path> = vec![];
        before.walk(&mut vec![], &mut |p, n| {
            if covered.iter().any(|a| p.starts_with(a)) {
                return;
            }
            let Some(span) = self.spans.get(p) else {
                return;
            };
            let next = after.at(p);
            if n.op != next.op || n.args.len() != next.args.len() {
                let mut replacement = print(next, lib, params, p.len(), 38);
                if !next.args.is_empty() {
                    let mut args = vec![];
                    for arg in &next.args {
                        let found = self
                            .spans
                            .iter()
                            .find(|(q, _)| q.starts_with(p) && before.at(q) == arg);
                        args.push(if let Some((_, s)) = found {
                            self.raw[s.all.clone()].to_owned()
                        } else {
                            print(arg, lib, params, p.len() + 1, 38)
                        });
                    }
                    replacement = call_text(&lib[&next.op].name, &args, p.len(), 38);
                }
                changes.push((span.all.clone(), replacement));
                covered.push(p.clone());
            } else if n.literal() && next.value != n.value {
                changes.push((span.token.clone(), next.value.to_string()));
            } else if !n.literal() && n.param().is_none() {
                let token = &self.raw[span.token.clone()];
                if token.len() > 1 && alias(token) != lib[&n.op].name {
                    changes.push((span.token.clone(), lib[&n.op].name.clone()));
                }
            }
        });
        changes.sort_by_key(|(r, _)| r.start);
        for (r, t) in changes.into_iter().rev() {
            raw.replace_range(r, &t)
        }
        Self::parse(&raw, lib, params)
            .map(|p| p.0)
            .unwrap_or_else(|_| Self::display(after, lib, params))
    }
}
pub fn call_text(name: &str, args: &[String], indent: usize, width: usize) -> String {
    let line = format!("{name}({})", args.join(", "));
    if !args.is_empty()
        && (name == "Join" || line.len() + indent * 2 > width || line.contains('\n'))
    {
        let pad = "  ".repeat(indent);
        format!(
            "{name}(\n{pad}  {}\n{pad})",
            args.join(&format!(",\n{pad}  "))
        )
    } else {
        line
    }
}
pub fn print(n: &Node, lib: &Library, params: &[Input], depth: usize, width: usize) -> String {
    if n.literal() {
        return n.value.to_string();
    }
    if let Some(i) = n.param() {
        return params[i].name.clone();
    }
    let name = symbol(&lib[&n.op].name);
    if matches!(name, "t" | "i") {
        return name.into();
    }
    let args = n
        .args
        .iter()
        .map(|a| print(a, lib, params, depth + 1, width))
        .collect::<Vec<_>>();
    call_text(name, &args, depth, width)
}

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
}

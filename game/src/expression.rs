//! A small typed expression language. Only the emitter writes WGSL. Number
//! tokens get stable uniform slots in source order, even inside definitions.
use std::{collections::BTreeMap, ops::Range};

pub const SLOTS: usize = 256;
type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone)]
pub struct Token {
    pub span: Range<usize>,
    pub text: String,
}

impl Token {
    pub fn number(&self) -> Option<f32> {
        self.text.parse().ok().filter(|v: &f32| v.is_finite())
    }
}

pub fn tokens(s: &str) -> Vec<Token> {
    let mut result: Vec<Token> = vec![];
    let mut it = s.char_indices().peekable();
    while let Some((start, c)) = it.next() {
        if c.is_whitespace() {
            continue;
        }
        // Take an adjacent unary sign with the literal. Dragging -0.3 to
        // the right must increase it, without swallowing the minus in x-0.3.
        let signed = c == '-'
            && it
                .peek()
                .is_some_and(|(_, next)| next.is_ascii_digit() || *next == '.')
            && result
                .last()
                .is_none_or(|t| matches!(t.text.as_str(), "(" | "," | "=" | "+" | "-" | "*" | "/"));
        if c.is_ascii_alphabetic() || c == '_' {
            while it
                .next_if(|(_, c)| c.is_ascii_alphanumeric() || *c == '_')
                .is_some()
            {}
        } else if c.is_ascii_digit() || c == '.' || signed {
            while it
                .next_if(|(_, c)| c.is_ascii_digit() || *c == '.')
                .is_some()
            {}
        }
        let end = it.peek().map_or(s.len(), |p| p.0);
        result.push(Token {
            span: start..end,
            text: s[start..end].into(),
        });
    }
    result
}

#[derive(Clone, Debug)]
enum Expr {
    Number(usize),
    Name(String),
    Call(String, Vec<Expr>),
}

struct Parser<'a> {
    words: std::iter::Peekable<std::vec::IntoIter<Token>>,
    values: &'a mut Vec<f32>,
}

impl Parser<'_> {
    fn take(&mut self, s: &str) -> bool {
        self.words.next_if(|word| word.text == s).is_some()
    }

    fn expr(&mut self, min: u8, depth: u8) -> Result<Expr> {
        if depth > 36 {
            return Err("Expression nested too deeply".into());
        }
        let mut lhs = if self.take("(") {
            let inner = self.expr(0, depth + 1)?;
            if !self.take(")") {
                return Err("Expected )".into());
            }
            inner
        } else if self.take("-") {
            Expr::Call("neg".into(), vec![self.expr(3, depth + 1)?])
        } else {
            let word = self.words.next().ok_or("Expected a value")?;
            if let Some(value) = word.number() {
                let slot = self.values.len();
                if slot >= SLOTS {
                    return Err(format!("Limit of {SLOTS} numbers"));
                }
                self.values.push(value);
                Expr::Number(slot)
            } else if self.take("(") {
                let mut args = vec![];
                if !self.take(")") {
                    loop {
                        args.push(self.expr(0, depth + 1)?);
                        if self.take(")") {
                            break;
                        }
                        if !self.take(",") {
                            return Err("Expected , or )".into());
                        }
                    }
                }
                Expr::Call(word.text, args)
            } else {
                Expr::Name(word.text)
            }
        };
        while let Some(op) = self.words.peek() {
            let prec = match op.text.as_str() {
                "+" | "-" => 1,
                "*" | "/" => 2,
                _ => break,
            };
            if prec < min {
                break;
            }
            let name = self.words.next().unwrap().text;
            lhs = Expr::Call(name, vec![lhs, self.expr(prec + 1, depth + 1)?]);
        }
        Ok(lhs)
    }
}

fn parse(s: &str, values: &mut Vec<f32>) -> Result<Expr> {
    let words = tokens(s);
    if words.len() > 350 {
        return Err("Expression too long".into());
    }
    let mut parser = Parser {
        words: words.into_iter().peekable(),
        values,
    };
    let tree = parser.expr(0, 0)?;
    if let Some(extra) = parser.words.next() {
        return Err(format!("Unexpected {}", extra.text));
    }
    Ok(tree)
}

#[derive(Debug)]
struct Definition {
    params: Vec<String>,
    body: Expr,
}

pub fn identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub const SHAPES: &[(&str, &str)] = &[
    ("jelly", "0.91, 0.67"),
    ("ember", "0.84, 0.59"),
    ("petals", "8, 0.46"),
    ("circle", "0.9"),
    ("oval", "0.9, 0.65"),
];
pub const WRAPS: &[(&str, &str)] = &[
    ("rotate", "0.4 * t"),
    ("scale", "0.85"),
    ("move", "0.2, 0.0"),
    ("wave", "0.06, 7, 2.0"),
];
pub fn defaults(k: &str) -> Option<&'static str> {
    SHAPES.iter().find(|(name, _)| *name == k).map(|p| p.1)
}

#[derive(PartialEq, Debug, Clone, Copy)]
enum Kind {
    Shape,
    Number,
}
use Kind::*;

#[derive(Default)]
struct Emitter {
    definitions: BTreeMap<String, Definition>,
    code: String,
    serial: usize,
    visits: usize,
}

impl Emitter {
    fn local(&mut self, rhs: String) -> String {
        self.serial += 1;
        let name = format!("v{}", self.serial);
        self.code.push_str(&format!("    let {name} = {rhs};\n"));
        name
    }

    fn emit(&mut self, tree: &Expr, p: &str, depth: usize) -> Result<(Kind, String)> {
        self.visits += 1;
        if depth > 40 || self.visits > 1024 {
            return Err("Recursive or oversized expression".into());
        }
        let (name, args) = match tree {
            Expr::Number(i) => return Ok((Number, format!("knobs[{}][{}]", i / 4, i % 4))),
            Expr::Name(k) => {
                return Ok((
                    Number,
                    match k.as_str() {
                        "t" => "t".into(),
                        "x" | "y" => format!("{p}.{k}"),
                        "r" => format!("length({p})"),
                        "a" => format!("polar({p})"),
                        "pi" => "3.14159265".into(),
                        _ => return Err(format!("Unknown value {k}")),
                    },
                ));
            }
            Expr::Call(k, a) => (k.as_str(), a),
        };
        if let Some(def) = self.definitions.get(name) {
            if args.len() != def.params.len() {
                return Err(format!("{name} needs {} inputs", def.params.len()));
            }
            let body = substitute(&def.body, &def.params, args, &mut 1024)?;
            return self.emit(&body, p, depth + 1);
        }
        if args.is_empty()
            && let Some(s) = defaults(name)
        {
            return Ok((Shape, self.local(primitive(name, p, s)?)));
        }
        let mut argument = |i: usize, kind: Kind| -> Result<String> {
            let node = args
                .get(i)
                .ok_or_else(|| format!("Missing input for {name}"))?;
            let (actual, value) = self.emit(node, p, depth + 1)?;
            if actual != kind {
                return Err(format!("{name} needs a {kind:?} at input {}", i + 1));
            }
            Ok(value)
        };
        let mut number = |i| argument(i, Number);
        let (kind, rhs) = match (name, args.len()) {
            ("+" | "-" | "*" | "/", 2) => (Number, format!("{} {name} {}", number(0)?, number(1)?)),
            ("neg", 1) => (Number, format!("-{}", number(0)?)),
            ("sin" | "cos" | "abs" | "sqrt" | "floor" | "fract", 1) => {
                (Number, format!("{name}({})", number(0)?))
            }
            ("min" | "max" | "pow", 2) => {
                (Number, format!("{name}({}, {})", number(0)?, number(1)?))
            }
            ("circle", 1) => (Shape, primitive(name, p, &number(0)?)?),
            ("oval" | "jelly" | "ember" | "petals", 2) => (
                Shape,
                primitive(name, p, &format!("{}, {}", number(0)?, number(1)?))?,
            ),
            ("union", 2) => (
                Shape,
                format!("min({}, {})", argument(0, Shape)?, argument(1, Shape)?),
            ),
            ("cut", 2) => (
                Shape,
                format!("max({}, -{})", argument(0, Shape)?, argument(1, Shape)?),
            ),
            ("blend", 3) => (
                Shape,
                format!(
                    "join_soft({}, {}, {})",
                    argument(0, Shape)?,
                    argument(1, Shape)?,
                    argument(2, Number)?
                ),
            ),
            ("rotate", 2) | ("scale", 2) | ("move", 3) | ("wave", 4) => {
                let a = number(1)?;
                let q = match name {
                    "rotate" => format!("turn({p},{a})"),
                    "scale" => format!("{p} / max(abs({a}),0.001)"),
                    "move" => format!("{p} - vec2({a}, {})", number(2)?),
                    _ => format!(
                        "{p} + vec2(0.0,{a}*sin({p}.x*{} + t*{}))",
                        number(2)?,
                        number(3)?
                    ),
                };
                let q = self.local(q);
                let (kind, inner) = self.emit(&args[0], &q, depth + 1)?;
                if kind != Shape {
                    return Err(format!("{name} wraps a shape"));
                }
                if name == "scale" {
                    (Shape, format!("{inner} * max(abs({a}),0.001)"))
                } else {
                    return Ok((Shape, inner));
                }
            }
            _ => return Err(format!("Check name and inputs of {name}")),
        };
        Ok((kind, self.local(rhs)))
    }
}

fn primitive(name: &str, p: &str, inputs: &str) -> Result<String> {
    Ok(match name {
        "circle" => format!("length({p}) - {inputs}"),
        "oval" => format!("oval({p},{inputs})"),
        "jelly" | "ember" | "petals" => format!("{name}({p},t,{inputs})"),
        _ => return Err("Unknown shape".into()),
    })
}

// Substitute syntax, not precomputed values: x/y in an input refer to the
// coordinates at the use site, including any enclosing transforms.
fn substitute(tree: &Expr, names: &[String], args: &[Expr], budget: &mut usize) -> Result<Expr> {
    *budget = budget
        .checked_sub(1)
        .ok_or("Function expansion too large")?;
    match tree {
        Expr::Name(k) if names.contains(k) => substitute(
            &args[names.iter().position(|v| v == k).unwrap()],
            &[],
            &[],
            budget,
        ),
        Expr::Call(k, a) => Ok(Expr::Call(
            k.clone(),
            a.iter()
                .map(|arg| substitute(arg, names, args, budget))
                .collect::<Result<_>>()?,
        )),
        _ => Ok(tree.clone()),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub code: String,
    pub values: Vec<f32>,
}

pub fn compile(forms: &[String; 2], library: &str) -> Result<Program> {
    let mut emitter = Emitter::default();
    let mut values = vec![];
    for line in library.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let (head, body) = line.split_once('=').ok_or("Use name(inputs) = shape")?;
        let (name, inputs) = head
            .trim()
            .strip_suffix(')')
            .and_then(|s| s.split_once('('))
            .ok_or("Expected function name(inputs)")?;
        let mut params = vec![];
        if !inputs.trim().is_empty() {
            for part in inputs.split(',') {
                let param = part.trim().to_owned();
                if !identifier(&param) || params.contains(&param) {
                    return Err("Choose distinct input names".into());
                }
                params.push(param);
            }
        }
        if !identifier(name)
            || defaults(name).is_some()
            || emitter.definitions.contains_key(name)
            || WRAPS.iter().any(|(k, _)| *k == name)
            || matches!(
                name,
                "sin"
                    | "cos"
                    | "abs"
                    | "sqrt"
                    | "floor"
                    | "fract"
                    | "min"
                    | "max"
                    | "pow"
                    | "neg"
                    | "union"
                    | "cut"
                    | "blend"
            )
        {
            return Err(format!("Choose a different name for {name}"));
        }
        emitter.definitions.insert(
            name.into(),
            Definition {
                params,
                body: parse(body, &mut values)?,
            },
        );
    }
    for (name, source) in ["left_form", "right_form"].into_iter().zip(forms) {
        let tree = parse(source, &mut values)?;
        emitter
            .code
            .push_str(&format!("fn {name}(p: vec2<f32>, t: f32) -> f32 {{\n"));
        let (kind, result) = emitter.emit(&tree, "p", 0)?;
        if kind != Shape {
            return Err("The result must be a shape".into());
        }
        emitter
            .code
            .push_str(&format!("    return {result};\n}}\n"));
    }
    Ok(Program {
        code: emitter.code,
        values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair(s: &str) -> [String; 2] {
        [s.into(), s.into()]
    }

    #[test]
    fn drag_across_zero_changes_only_shared_uniform() {
        let forms = pair("outer(0.7)");
        let build = |n: &str| {
            compile(
                &forms,
                &format!("outer(x) = inner(x)\ninner(size) = move(circle(size), {n}, 0)"),
            )
            .unwrap()
        };
        let a = build("0.12");
        let b = build("-0.4");
        assert_eq!(a.code, b.code);
        assert_eq!(b.values, [-0.4, 0., 0.7, 0.7]);
        assert_eq!(b.code.matches("knobs[0][0]").count(), 2);
    }

    #[test]
    fn transforms_change_coordinates_inside_inputs() {
        let program = compile(
            &pair("f(0.8 + x * sin(2.0 * t))"),
            "f(size) = move(circle(size), 0.1, 0)",
        )
        .unwrap();
        assert!(program.code.contains("v1.x"));
        assert!(!program.code.contains("p.x"));
    }

    #[test]
    fn reject_invalid_programs_before_the_gpu() {
        for s in [
            "circle(",
            "sin(circle())",
            "rotate(t,1)",
            "missing()",
            "1.2",
            "circle(1,2)",
            "circle(unknown)",
        ] {
            assert!(compile(&pair(s), "").is_err(), "{s}");
        }
        assert!(compile(&pair("f()"), "f() = g()\ng() = f()").is_err());
    }
}

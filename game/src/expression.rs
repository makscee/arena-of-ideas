//! A small typed expression language. Only the emitter writes WGSL. Number
//! tokens get stable uniform slots in source order, even inside definitions.
use std::collections::BTreeMap;

pub const SLOTS: usize = 256;
type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone)]
pub struct Token {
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
            text: s[start..end].into(),
        });
    }
    result
}

#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Focus(usize, Box<Expr>),
    Number(usize),
    Constant(f32),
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
                if value.abs() > 10000. {
                    return Err("Use numbers up to 10000".into());
                }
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

pub(crate) fn parse(s: &str, values: &mut Vec<f32>) -> Result<Expr> {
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

#[cfg(test)]
fn identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

// The editor and compiler use the same argument order and defaults.
// None of the implicit defaults consume a source literal's uniform slot.
pub struct Builtin {
    pub defaults: &'static str,
}

pub fn builtin(name: &str) -> Option<Builtin> {
    let (_, defaults) = match name {
        "jelly" => ("width, reach", "0.91, 0.67"),
        "ember" => ("radius, flame", "0.84, 0.59"),
        "petals" => ("copies, span", "8, 0.46"),
        "empty" => ("", ""),
        "circle" => ("radius", "0.9"),
        "tile" => ("width, height", "0.68, 0.41"),
        "diamond" => ("width, height", "0.63, 0.96"),
        "rgb" => ("red, green, blue, shape", "0.96, 0.42, 0.12, circle()"),
        "oval" => ("width, height", "0.9, 0.65"),
        "tentacle" => ("length, width, bend", "0.82, 0.058, 0.16"),
        "petal" => ("length, width", "0.76, 0.12"),
        "ring" => ("radius, width", "0.55, 0.026"),
        "eye" => ("radius", "0.19"),
        "orb" => ("radius", "0.25"),
        "fan" => ("copies, spread, arc, shape", "5, 0.3, 0, tentacle()"),
        "sway" => ("bend, speed, shape", "0.12, 3.0, oval()"),
        "finish" => ("light, shape, phase", "0, circle(), 0"),
        "radial" => ("copies, shape", "8, tentacle()"),
        "move" => ("x, y, shape", "0.35, 0, orb()"),
        "spin" => ("angle, shape", "0.3 * t, tentacle()"),
        "scale" => ("size, shape", "0.8, orb()"),
        "fbm" => ("shape, strength, frequency", "ring(), 0.09, 3.8"),
        "join" => ("a, b", "eye(), ring()"),
        "sin" | "cos" => ("angle", "2.0 * t"),
        "abs" => ("value", "sin(t)"),
        "floor" => ("value", "t"),
        "even" => ("value", "i"),
        "eq" => ("a, b", "i, 0"),
        "ifelse" => ("cond, then, else", "1, 1, 0"),
        "rand" => ("seed", "i"),
        "srgb" => ("channel", "1"),
        "ink" => (
            "shape, thickness, padding, alpha, factor, filled",
            "circle(), 1, 0, 1, 1, 0",
        ),
        "rgba" => ("red, green, blue, alpha, shape", "1, 1, 1, 1, circle()"),
        "lgrad" => (
            "shape, x1, y1, x2, y2, p1, p2, r1, g1, b1, a1, r2, g2, b2, a2, factor",
            "circle(), 0, -0.5, 0, 0.5, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1",
        ),
        "rgrad" => (
            "shape, cx, cy, radius, p1, p2, r1, g1, b1, a1, r2, g2, b2, a2, factor",
            "circle(), 0, 0, 1, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1",
        ),
        "fbm2" => (
            "shape, factor, octaves, lacunarity, gain, strength, ox, oy",
            "circle(), 1, 2, 2, 0.5, 0.2, 0, 0",
        ),
        "clip_disk" => ("shape, radius, padding", "circle(), 0.5, 0"),
        "clip_rect" => ("shape, width, height, padding", "tile(), 1, 1, 0"),
        "curve" => (
            "dx, dy, curvature, thickness, aa, alpha",
            "2, 0, 0.5, 0.5, 0.5, 1",
        ),
        "max" => ("a, b", "0, 1"),
        "outline" => ("shape, thickness", "tile(), 1.0"),
        "rotate" => ("shape, angle", "orb(), 0.4 * t"),
        "wave" => ("shape, height, frequency, speed", "ring(), 0.06, 7, 2.0"),
        _ => return None,
    };
    Some(Builtin { defaults })
}

fn implicit(s: &str) -> Result<Expr> {
    fn freeze(tree: &mut Expr, values: &[f32]) {
        match tree {
            Expr::Number(i) => *tree = Expr::Constant(values[*i]),
            Expr::Call(_, args) => {
                for arg in args {
                    freeze(arg, values)
                }
            }
            _ => {}
        }
    }
    let mut values = vec![];
    let mut tree = parse(s, &mut values)?;
    freeze(&mut tree, &values);
    Ok(tree)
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
    repeats: Vec<usize>,
    guards: Vec<String>,
}

impl Emitter {
    fn local(&mut self, rhs: String) -> String {
        self.serial += 1;
        let name = format!("v{}", self.serial);
        self.code.push_str(&format!("    let {name} = {rhs};\n"));
        name
    }

    fn copy_index(&self) -> String {
        self.repeats
            .last()
            .map_or_else(|| "0.0".into(), |id| format!("f32(idx{id})"))
    }

    // A bad divisor hides the innermost consuming shape. Keep valid
    // siblings and copies running while this input is out of domain.
    fn emit(&mut self, tree: &Expr, p: &str, depth: usize) -> Result<(Kind, String)> {
        let at = self.guards.len();
        let (kind, value) = self.emit_inner(tree, p, depth)?;
        if kind == Shape && self.guards.len() > at {
            let valid = self.guards.split_off(at).join(" && ");
            return Ok((kind, self.local(format!("visible_if({valid}, {value})"))));
        }
        Ok((kind, value))
    }
    fn emit_inner(&mut self, tree: &Expr, p: &str, depth: usize) -> Result<(Kind, String)> {
        self.visits += 1;
        if depth > 40 || self.visits > 1024 {
            return Err("Recursive or oversized expression".into());
        }
        let (name, args) = match tree {
            Expr::Focus(id, body) => {
                let (kind, local) = self.emit(body, p, depth)?;
                return Ok((
                    kind,
                    self.local(format!("highlight({local}, {id}.0, {})", self.copy_index())),
                ));
            }
            Expr::Constant(v) => return Ok((Number, format!("{v:?}"))),
            Expr::Number(i) => return Ok((Number, format!("knobs[{}][{}]", i / 4, i % 4))),
            Expr::Name(k) => {
                return Ok((
                    Number,
                    match k.as_str() {
                        "t" => "t".into(),
                        "i" => self.copy_index(),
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
        if let Some(spec) = builtin(name) {
            let mut missing = spec
                .defaults
                .split(", ")
                .filter(|s| !s.is_empty())
                .skip(args.len())
                .peekable();
            if missing.peek().is_some() {
                let mut filled = args.clone();
                for s in missing {
                    filled.push(implicit(s)?);
                }
                return self.emit(&Expr::Call(name.into(), filled), p, depth + 1);
            }
        }
        if let Some(def) = self.definitions.get(name) {
            if args.len() != def.params.len() {
                return Err(format!("{name} needs {} inputs", def.params.len()));
            }
            let body = substitute(&def.body, &def.params, args, &mut 1024)?;
            return self.emit(&body, p, depth + 1);
        }
        let index = self.copy_index();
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
            ("/", 2) => {
                let a = number(0)?;
                let b = number(1)?;
                self.guards.push(format!("abs({b}) > 0.000001"));
                (
                    Number,
                    format!("{a} / select(1.0, {b}, abs({b}) > 0.000001)"),
                )
            }
            ("+" | "-" | "*", 2) => (Number, format!("{} {name} {}", number(0)?, number(1)?)),
            ("neg", 1) => (Number, format!("-{}", number(0)?)),
            ("sin" | "cos" | "abs" | "sqrt" | "floor" | "fract", 1) => {
                (Number, format!("{name}({})", number(0)?))
            }
            ("srgb", 1) => (Number, format!("srgb_channel({})", number(0)?)),
            ("even", 1) => (Number, format!("even_f({})", number(0)?)),
            ("rand", 1) => (Number, format!("hash_f({})", number(0)?)),
            ("eq", 2) => (Number, format!("eq_f({}, {})", number(0)?, number(1)?)),
            ("ifelse", 3) => (
                Number,
                format!(
                    "select({}, {}, {} > 0.0)",
                    number(2)?,
                    number(1)?,
                    number(0)?
                ),
            ),
            ("min" | "max" | "pow", 2) => {
                (Number, format!("{name}({}, {})", number(0)?, number(1)?))
            }
            ("empty", 0) => (Shape, "solid(10000.0)".into()),
            ("circle" | "orb", 1) => (Shape, format!("solid(length({p}) - {})", number(0)?)),
            ("eye", 1) => (Shape, format!("iris({p},t,{})", number(0)?)),
            ("ring", 2) => (
                Shape,
                format!(
                    "solid(abs(length({p})-{}) - abs({}))",
                    number(0)?,
                    number(1)?
                ),
            ),
            ("tentacle", 3) => (
                Shape,
                format!(
                    "solid(arm({p},{index},{},{},{}))",
                    number(0)?,
                    number(1)?,
                    number(2)?
                ),
            ),
            ("petal", 2) => (
                Shape,
                format!("solid(leaf({p},{index},{},{}))", number(0)?, number(1)?),
            ),
            ("join", 2..=8) | ("union", 2) => {
                let mut d = argument(0, Shape)?;
                for j in 1..args.len() {
                    d = format!("combine({d},{})", argument(j, Shape)?);
                }
                (Shape, d)
            }
            ("radial", 2) | ("fan", 4) => {
                let copies = number(0)?;
                let layout = if name == "fan" {
                    Some((number(1)?, number(2)?))
                } else {
                    None
                };
                self.serial += 1;
                let id = self.serial;
                // Bound nested loops even as a count changes mid-drag.
                let budget = self
                    .repeats
                    .last()
                    .map_or("96".to_string(), |outer| format!("budget{outer}"));
                self.code.push_str(&format!(
                    "    let n{id} = min({budget}, i32(clamp(floor({copies}+0.5),1.0,24.0)));\n    let budget{id} = {budget}/n{id};\n    var result{id} = solid(10000.0);\n    for (var idx{id} = 0; idx{id} < n{id}; idx{id}++) {{\n"));
                self.repeats.push(id);
                let q = self.local(if let Some((spread, arc)) = layout {
                    format!("fan_point({p}, f32(idx{id}), f32(n{id}), {spread}, {arc})")
                } else {
                    format!("turn({p},6.283185*f32(idx{id})/f32(n{id}))")
                });
                let (kind, child) = self.emit(args.last().unwrap(), &q, depth + 1)?;
                self.repeats.pop();
                if kind != Shape {
                    return Err("radial repeats a shape".into());
                }
                self.code.push_str(&format!(
                    "        result{id} = combine(result{id}, {child});\n    }}\n"
                ));
                return Ok((Shape, format!("result{id}")));
            }
            ("tile" | "diamond", 2) => (
                Shape,
                format!("solid({name}({p},{},{}))", number(0)?, number(1)?),
            ),
            ("ink", 6) => {
                let shape = argument(0, Shape)?;
                let values = (1..6)
                    .map(|i| argument(i, Number))
                    .collect::<Result<Vec<_>>>()?;
                (
                    Shape,
                    format!("original_ink({shape}, {})", values.join(", ")),
                )
            }
            ("outline", 2) => (
                Shape,
                format!("outline({}, {})", argument(0, Shape)?, argument(1, Number)?),
            ),
            ("rgb", 4) => (
                Shape,
                format!(
                    "paint(vec3({}, {}, {}), {})",
                    number(0)?,
                    number(1)?,
                    number(2)?,
                    argument(3, Shape)?
                ),
            ),
            ("rgba", 5) => (
                Shape,
                format!(
                    "paint_rgba(vec4({}, {}, {}, {}), {})",
                    number(0)?,
                    number(1)?,
                    number(2)?,
                    number(3)?,
                    argument(4, Shape)?
                ),
            ),
            ("lgrad", 16) => {
                let shape = argument(0, Shape)?;
                let v: Vec<_> = (1..16)
                    .map(|i| argument(i, Number))
                    .collect::<Result<_>>()?;
                (
                    Shape,
                    format!(
                        "linear_gradient({p}, {shape}, {}, {}, {}, {}, {}, {}, vec4({}, {}, {}, {}), vec4({}, {}, {}, {}), {})",
                        v[0],
                        v[1],
                        v[2],
                        v[3],
                        v[4],
                        v[5],
                        v[6],
                        v[7],
                        v[8],
                        v[9],
                        v[10],
                        v[11],
                        v[12],
                        v[13],
                        v[14]
                    ),
                )
            }
            ("rgrad", 15) => {
                let shape = argument(0, Shape)?;
                let v: Vec<_> = (1..15)
                    .map(|i| argument(i, Number))
                    .collect::<Result<_>>()?;
                (
                    Shape,
                    format!(
                        "radial_gradient({p}, {shape}, {}, {}, {}, {}, {}, vec4({}, {}, {}, {}), vec4({}, {}, {}, {}), {})",
                        v[0],
                        v[1],
                        v[2],
                        v[3],
                        v[4],
                        v[5],
                        v[6],
                        v[7],
                        v[8],
                        v[9],
                        v[10],
                        v[11],
                        v[12],
                        v[13]
                    ),
                )
            }
            ("curve", 6) => {
                let v: Vec<_> = (0..6).map(|i| argument(i, Number)).collect::<Result<_>>()?;
                (Shape, format!("original_curve({p}, {})", v.join(", ")))
            }
            ("clip_disk", 3) => {
                let inner = argument(0, Shape)?;
                let r = argument(1, Number)?;
                let pad = argument(2, Number)?;
                let bound = self.local(format!("{r} + {pad}"));
                let inside = self.local(format!("{bound} > 0.0 && length({p}) <= {bound}"));
                (Shape, format!("clip_form({inside}, {inner})"))
            }
            ("clip_rect", 4) => {
                let inner = argument(0, Shape)?;
                let w = argument(1, Number)?;
                let h = argument(2, Number)?;
                let pad = argument(3, Number)?;
                let bw = self.local(format!("{w} + {pad}"));
                let bh = self.local(format!("{h} + {pad}"));
                let inside = self.local(format!(
                    "{bw} > 0.0 && {bh} >= 0.0 && abs({p}.x) * 2.0 <= {bw} && abs({p}.y) * 2.0 <= {bh}"
                ));
                (Shape, format!("clip_form({inside}, {inner})"))
            }
            ("fbm2", 8) => {
                let v: Vec<_> = (1..8).map(|i| argument(i, Number)).collect::<Result<_>>()?;
                let q = self.local(format!("fbm_warp_2024({p}, {})", v.join(", ")));
                let (kind, inner) = self.emit(&args[0], &q, depth + 1)?;
                if kind != Shape {
                    return Err("fbm2 wraps a shape".into());
                }
                return Ok((Shape, inner));
            }
            ("oval", 2) => (
                Shape,
                format!("solid(oval({p},{},{}))", number(0)?, number(1)?),
            ),
            ("finish", 3) => (
                Shape,
                format!(
                    "surface({}, {}, {})",
                    number(0)?,
                    number(2)?,
                    argument(1, Shape)?
                ),
            ),
            ("cut", 2) => (
                Shape,
                format!(
                    "subtract_shape({}, {})",
                    argument(0, Shape)?,
                    argument(1, Shape)?
                ),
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
            ("rotate" | "spin" | "scale", 2) | ("move" | "fbm" | "sway", 3) | ("wave", 4) => {
                let mut factor = None;
                let (child, q) = match name {
                    "spin" => (1, format!("turn({p},{})", number(0)?)),
                    "rotate" => (0, format!("turn({p},{})", number(1)?)),
                    "move" => (2, format!("{p} - vec2({}, {})", number(0)?, number(1)?)),
                    "scale" => {
                        let k = format!("max(abs({}),0.001)", number(0)?);
                        let q = format!("{p} / {k}");
                        factor = Some(k);
                        (1, q)
                    }
                    "sway" => (
                        2,
                        format!("sway_point({p},t,{index},{},{})", number(0)?, number(1)?),
                    ),
                    "fbm" => (0, format!("warp({p},t,{},{})", number(1)?, number(2)?)),
                    _ => (
                        0,
                        format!(
                            "{p} + vec2(0.0,{}*sin({p}.x*{} + t*{}))",
                            number(1)?,
                            number(2)?,
                            number(3)?
                        ),
                    ),
                };
                let q = self.local(q);
                let (kind, inner) = self.emit(&args[child], &q, depth + 1)?;
                if kind != Shape {
                    return Err(format!("{name} wraps a shape"));
                }
                if let Some(k) = factor {
                    (Shape, format!("rescale({inner}, {k})"))
                } else {
                    return Ok((Shape, inner));
                }
            }
            _ => return Err(format!("Check name and inputs of {name}")),
        };
        Ok((kind, self.local(rhs)))
    }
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

#[cfg(test)]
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
                if !identifier(&param)
                    || matches!(param.as_str(), "t" | "i")
                    || params.contains(&param)
                {
                    return Err("Choose distinct input names".into());
                }
                params.push(param);
            }
        }
        if !identifier(name)
            || (builtin(name).is_some() && !matches!(name, "jelly" | "ember" | "petals"))
            || matches!(name, "i" | "t")
            || emitter.definitions.contains_key(name)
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
    let trees = [
        parse(&forms[0], &mut values)?,
        parse(&forms[1], &mut values)?,
    ];
    finish(emitter, trees, values)
}

pub(crate) fn render(trees: [Expr; 2], values: Vec<f32>) -> Result<Program> {
    finish(Emitter::default(), trees, values)
}

fn finish(mut emitter: Emitter, trees: [Expr; 2], values: Vec<f32>) -> Result<Program> {
    for (name, tree) in ["left_form", "right_form"].into_iter().zip(trees) {
        emitter.form(name, tree)?;
    }
    Ok(Program {
        code: emitter.code,
        values,
    })
}

pub(crate) fn fixed_form(name: &str, tree: Expr) -> Result<String> {
    let mut emitter = Emitter::default();
    emitter.form(name, tree)?;
    Ok(emitter.code)
}

impl Emitter {
    fn form(&mut self, name: &str, tree: Expr) -> Result<()> {
        self.code
            .push_str(&format!("fn {name}(p: vec2<f32>, t: f32) -> Form {{\n"));
        let (kind, result) = self.emit(&tree, "p", 0)?;
        if kind != Shape {
            return Err("The result must be a shape".into());
        }
        self.code.push_str(&format!("    return {result};\n}}\n"));
        Ok(())
    }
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
                &format!("outer(x) = inner(x)\ninner(size) = move({n}, 0, circle(size))"),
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
            "f(size) = move(0.1, 0, circle(size))",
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

    #[test]
    fn implicit_inputs_do_not_displace_uniforms_or_change_on_count_drag() {
        let form = |n| {
            compile(&pair(&format!("join(radial({n}, tentacle(0.8, 0.05 + sin(t + i))), fbm(ring(0.3)), spin(), eye())")),"").unwrap()
        };
        let a = form(6);
        let b = form(9);
        assert_eq!(a.code, b.code);
        assert_eq!(b.values, [9., 0.8, 0.05, 0.3, 9., 0.8, 0.05, 0.3]);
        assert!(a.code.contains("f32(idx"));
        for k in [
            "tentacle", "petal", "orb", "ring", "eye", "radial", "spin", "move", "scale", "fbm",
            "join",
        ] {
            let form = compile(&pair(&format!("{k}()")), "").unwrap();
            assert!(form.values.is_empty());
        }
    }
}

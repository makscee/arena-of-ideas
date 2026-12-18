//! Lower only reachable recipes to the engine's typed shader expressions.
//! A literal owns one uniform even when its argument is used in many copies.
use super::*;
use expression::Expr::{self, Call, Constant as C, Name};

#[derive(Default)]
pub(super) struct Bindings {
    pub numbers: BTreeMap<(usize, Path), usize>,
    pub shapes: BTreeMap<(usize, Path), usize>,
}
#[derive(Default)]
struct Build {
    fixed: bool,
    values: Vec<f32>,
    bindings: Bindings,
    visits: usize,
}
fn call(op: &str, args: Vec<Expr>) -> Expr {
    Call(op.into(), args)
}
fn product(x: Expr, y: Expr) -> Expr {
    call("*", vec![x, y])
}

impl Build {
    fn lower(
        &mut self,
        lib: &Library,
        n: &Node,
        bindings: &[(Kind, Expr)],
        side: usize,
        path: &mut Path,
        depth: usize,
    ) -> Result<(Kind, Expr), String> {
        self.visits += 1;
        if depth > 36 || self.visits > 850 {
            return Err("Too deep or recursive. Limit: 36 levels and 850 expanded nodes.".into());
        }
        if let Some(i) = n.param() {
            let arg = bindings.get(i).ok_or("Missing recipe input")?;
            // Account for duplicated input subtrees before cloning them.
            fn cost(e: &Expr) -> usize {
                match e {
                    Call(_, args) => 1 + args.iter().map(cost).sum::<usize>(),
                    Expr::Focus(_, a) => cost(a),
                    _ => 1,
                }
            }
            self.visits += cost(&arg.1);
            if self.visits > 850 {
                return Err("Repeated inputs exceed the expression budget".into());
            }
            return Ok(arg.clone());
        }
        if n.literal() {
            if !n.value.is_finite() {
                return Err("Use a finite number".into());
            }
            if self.fixed {
                return Ok((Number, C(n.value)));
            }
            let i = self.values.len();
            if i >= expression::SLOTS {
                return Err("The two units share a limit of 256 numbers".into());
            }
            if side < 2 {
                self.bindings.numbers.insert((side, path.clone()), i);
            }
            self.values.push(n.value);
            return Ok((Number, Expr::Number(i)));
        }
        let spec = lib
            .get(&n.op)
            .ok_or_else(|| format!("Missing recipe {}", n.op))?;
        let join = n.op == "Join";
        if join && !(2..=8).contains(&n.args.len()) || !join && spec.inputs.len() != n.args.len() {
            return Err(format!("Check inputs for {}", spec.name));
        }
        let mut args = vec![];
        for (i, a) in n.args.iter().enumerate() {
            path.push(i);
            let arg = self.lower(lib, a, bindings, side, path, depth + 1)?;
            path.pop();
            let slot = &spec.inputs[if join { 0 } else { i }];
            if arg.0 != slot.kind {
                return Err(format!(
                    "{} needs a {:?} for {}",
                    spec.name, slot.kind, slot.name
                ));
            }
            args.push(arg);
        }
        let mut e = if let Some(body) = &spec.body {
            let (kind, e) = self.lower(lib, body, &args, 2, path, depth + 1)?;
            if kind != spec.output {
                return Err(format!("{} must return a {:?}", spec.name, spec.output));
            }
            e
        } else {
            let arg = |i: usize| args[i].1.clone();
            let pt = |i| product(arg(i), C(0.01));
            let half = |i| product(arg(i), C(0.005));
            let angle = || product(arg(0), C(std::f32::consts::PI / 180.));
            let time = || Name("t".into());
            match n.op.as_str() {
                "Disc" => call("circle", vec![pt(0)]),
                "Ring" => call("ring", vec![pt(0), half(1)]),
                "Tile" => call("tile", vec![half(0), half(1)]),
                "Diamond" => call("diamond", vec![half(0), half(1)]),
                "Oval" => call("oval", vec![half(0), half(1)]),
                "Eye" => call("eye", vec![pt(0)]),
                "Fin" => call("petal", vec![pt(0), pt(1)]),
                "Thread" => call("tentacle", vec![pt(0), pt(1), pt(2)]),
                "Join" => call("join", args.into_iter().map(|(_, a)| a).collect()),
                "Blend" => call("blend", vec![arg(0), arg(1), pt(2)]),
                "Cut" => call("cut", vec![arg(0), arg(1)]),
                "Scale" => call("scale", vec![arg(0), arg(1)]),
                "Radians" => call("rotate", vec![arg(0), arg(1)]),
                "Ink" => call("ink", args.into_iter().map(|(_, x)| x).collect()),
                "RgbaPaint" => call("rgba", args.into_iter().map(|(_, x)| x).collect()),
                "LinearGrad" => call("lgrad", args.into_iter().map(|(_, x)| x).collect()),
                "RadialGrad" => call("rgrad", args.into_iter().map(|(_, x)| x).collect()),
                "FbmWarp" => call("fbm2", args.into_iter().map(|(_, x)| x).collect()),
                "ClipDisk" => call("clip_disk", args.into_iter().map(|(_, x)| x).collect()),
                "ClipRect" => call("clip_rect", args.into_iter().map(|(_, x)| x).collect()),
                "CurveShape" => call("curve", args.into_iter().map(|(_, x)| x).collect()),
                "abs" => call("abs", vec![arg(0)]),
                "floor" => call("floor", vec![arg(0)]),
                "even" => call("even", vec![arg(0)]),
                "eq" => call("eq", vec![arg(0), arg(1)]),
                "If" => call("ifelse", vec![arg(0), arg(1), arg(2)]),
                "rand" => call("rand", vec![arg(0)]),
                "srgb" => call("srgb", vec![arg(0)]),
                "max" => call("max", vec![arg(0), arg(1)]),
                "Outline" => call("outline", vec![arg(0), arg(1)]),
                "Turn" => call("spin", vec![angle(), arg(1)]),
                "Spin" => call("spin", vec![product(angle(), time()), arg(1)]),
                "Move" => call("move", vec![pt(0), pt(1), arg(2)]),
                "Repeat" => call("radial", vec![arg(0), arg(1)]),
                "Fan" => call("fan", vec![arg(0), pt(1), arg(2), arg(3)]),
                "Sway" => call("sway", vec![arg(0), arg(1), arg(2)]),
                "Ripple" => call("wave", vec![arg(0), pt(1), arg(2), arg(3)]),
                "Warp" => call("fbm", vec![arg(0), pt(1), arg(2)]),
                "Color" => call("rgb", vec![arg(0), arg(1), arg(2), arg(3)]),
                "Finish" => call("finish", vec![arg(0), arg(1), arg(2)]),
                "Glow" | "Flat" | "Pearl" | "Fire" => {
                    let light = match n.op.as_str() {
                        "Glow" => 0.,
                        "Fire" => 1.,
                        "Pearl" => 2.,
                        _ => -1.,
                    };
                    call("finish", vec![C(light), arg(0), C(0.)])
                }
                "Mint" | "Gold" | "Coral" | "Rose" | "White" => {
                    let [r, g, b] = match n.op.as_str() {
                        "Mint" => [0.0999, 0.7835, 0.6172],
                        "Gold" => [1., 0.6514, 0.1441],
                        "Coral" => [1., 0.2159, 0.1221],
                        "Rose" => [1., 0.06125, 0.2384],
                        _ => [1.; 3],
                    };
                    call("rgb", vec![C(r), C(g), C(b), arg(0)])
                }
                "Time" => time(),
                "Index" => Name("i".into()),
                "Plus" => call("+", vec![arg(0), arg(1)]),
                "Times" => product(arg(0), arg(1)),
                "Divide" => call("/", vec![arg(0), arg(1)]),
                "Negate" => call("neg", vec![arg(0)]),
                "Minus" => call("-", vec![arg(0), arg(1)]),
                "Wave" => call(
                    "+",
                    vec![
                        arg(0),
                        product(arg(1), call("sin", vec![product(time(), arg(2))])),
                    ],
                ),
                "Sine" => call("sin", vec![arg(0)]),
                "Cosine" => call("cos", vec![arg(0)]),
                _ => return Err(format!("Unknown operation {}", n.op)),
            }
        };
        if side < 2 && spec.output == Shape {
            let id = self.bindings.shapes.len() + 1;
            self.bindings.shapes.insert((side, path.clone()), id);
            e = Expr::Focus(id, Box::new(e));
        }
        Ok((spec.output, e))
    }
}
impl Doc {
    pub(super) fn render(&self) -> Result<(Program, Bindings), String> {
        let mut build = Build::default();
        let mut unit = |i: usize| {
            build
                .lower(&self.lib, &self.roots[i], &[], i, &mut vec![], 0)
                .map(|p| p.1)
        };
        let trees = [unit(0)?, unit(1)?];
        let program = expression::render(trees, build.values)?;
        Ok((program, build.bindings))
    }
}

// Reserve examples use the same recipes without consuming either editor's uniform slots.
pub(crate) fn fixed_form(lib: &Library, root: &Node, name: &str) -> Result<String, String> {
    let mut build = Build {
        fixed: true,
        ..default()
    };
    let (_, tree) = build.lower(lib, root, &[], 2, &mut vec![], 0)?;
    expression::fixed_form(name, tree)
}

pub(crate) fn reserve_forms() -> String {
    let lib = library();
    let mut code = String::new();
    for (name, source) in [
        ("bloom_form", "Bloom(8,46)"),
        ("shards_form", "Spin(14,Join(Rosette(6,76),White(Star(3))))"),
        ("ember_form", "Ember(84,59)"),
        ("rays_form", "Join(Spin(-18,Orbit(5,79)),Spin(25,Star(5)))"),
    ] {
        code.push_str(&fixed_form(&lib, &recipe(source), name).unwrap());
    }
    code
}

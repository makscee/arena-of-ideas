//! Stable operation keys are separate from recipe names. All editable units
//! are in drawing points (100 per contact radius), degrees, turns or seconds.
use super::*;
use expression::Expr;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub op: String,
    pub args: Vec<Node>,
    pub value: f32,
    pub origin: Option<String>,
    pub pipe: Option<usize>,
}
impl Node {
    pub fn call(op: &str, args: Vec<Self>) -> Self {
        Self {
            op: op.into(),
            args,
            ..default()
        }
    }
    pub fn number(value: f32) -> Self {
        Self { value, ..default() }
    }
    pub fn literal(&self) -> bool {
        self.op.is_empty()
    }
    pub fn param(&self) -> Option<usize> {
        self.op.strip_prefix('$')?.parse().ok()
    }
    pub fn at(&self, path: &[usize]) -> &Self {
        path.iter().fold(self, |n, &i| &n.args[i])
    }
    pub fn walk(&self, path: &mut Path, f: &mut impl FnMut(&Path, &Node)) {
        f(path, self);
        for (i, n) in self.args.iter().enumerate() {
            path.push(i);
            n.walk(path, f);
            path.pop();
        }
    }
    pub fn bind(&self, args: &[Self]) -> Self {
        if let Some(i) = self.param() {
            return args[i].clone();
        }
        let mut out = self.clone();
        out.args = self.args.iter().map(|n| n.bind(args)).collect();
        out
    }
}

// Internal defaults use positional p0, p1, … placeholders. User input goes through syntax::Text.
pub fn recipe(s: &str) -> Node {
    fn convert(e: Expr, values: &[f32]) -> Node {
        match e {
            Expr::Number(i) => Node::number(values[i]),
            Expr::Call(op, args) => {
                Node::call(&op, args.into_iter().map(|a| convert(a, values)).collect())
            }
            Expr::Name(k) => Node::call(&k.replacen('p', "$", 1), vec![]),
            _ => unreachable!(),
        }
    }
    let mut values = vec![];
    convert(expression::parse(s, &mut values).unwrap(), &values)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Shape,
    Number,
    Tint,
}
pub use Kind::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub unit: &'static str,
}
impl Range {
    pub fn for_name(name: &str) -> Self {
        let (min, max, step, unit) = match name {
            "count" => (1., 24., 1., "copies"),
            "width" | "height" | "radius" | "weight" | "length" | "reach" => (0.1, 999., 1., "pt"),
            "x" | "y" | "spread" | "bend" => (-999., 999., 1., "pt"),
            "angle" => (-720., 720., 1., "°"),
            "speed" => (-360., 360., 1., "°/s"),
            "arc" => (0., 1., 0.01, "turn"),
            "red" | "blue" | "green" => (0., 1., 0.01, ""),
            "light" => (-1., 2., 0.05, ""),
            "size" => (0.01, 10., 0.01, "×"),
            "rate" | "phase" | "factor" | "sway" | "frequency" => (-100., 100., 0.05, ""),
            _ => (-999., 999., 1., ""),
        };
        Self {
            min,
            max,
            step,
            unit,
        }
    }
    pub fn valid(self, n: f32) -> bool {
        (self.min..=self.max).contains(&n) && (self.max != 24. || n.fract() == 0.)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub name: String,
    pub kind: Kind,
    pub range: Range,
    pub sample: Node,
}
impl Input {
    pub fn new(name: &str, kind: Kind, sample: Node) -> Self {
        Self {
            name: name.into(),
            kind,
            range: Range::for_name(name),
            sample,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub name: String,
    pub group: &'static str,
    pub help: &'static str,
    pub inputs: Vec<Input>,
    pub output: Kind,
    pub body: Option<Node>,
    pub revision: u64,
    pub hidden: bool,
}
impl Spec {
    #[cfg(test)]
    pub fn call(&self, key: &str) -> Node {
        Node::call(key, self.inputs.iter().map(|s| s.sample.clone()).collect())
    }
    pub fn signature(&self) -> String {
        format!(
            "{}({})",
            self.name,
            self.inputs
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}
pub type Library = BTreeMap<String, Spec>;

pub fn library() -> Library {
    let mut lib = Library::new();
    let mut define = |group, name: &str, params: &str, help, source: &str| {
        let inputs = params
            .split_whitespace()
            .map(|p| {
                let (field, s) = p.split_once(':').unwrap();
                let default = recipe(s);
                let kind = if default.literal() { Number } else { Shape };
                Input::new(field, kind, default)
            })
            .collect();
        lib.insert(
            name.to_string(),
            Spec {
                name: name.into(),
                group,
                inputs,
                help,
                output: if group == "Math" { Number } else { Shape },
                body: (!source.is_empty()).then(|| recipe(source)),
                revision: 0,
                hidden: false,
            },
        );
    };
    for (name, args, help) in [
        ("Disc", "radius:90", "A solid circle."),
        (
            "Ring",
            "radius:56 weight:4",
            "An open circle with an adjustable stroke.",
        ),
        (
            "Tile",
            "width:136 height:82",
            "A flat rectangle. Width and height span the full mark.",
        ),
        (
            "Diamond",
            "width:126 height:192",
            "Four straight sides with sharp tips.",
        ),
        ("Oval", "width:150 height:92", "A stretched disc."),
        (
            "Eye",
            "radius:19",
            "A blinking eye, visible even inside another shape.",
        ),
        (
            "Thread",
            "length:86 width:8 bend:17",
            "A tapered, curling arm.",
        ),
        ("Fin", "length:74 width:14", "A pointed petal."),
        (
            "Join",
            "first:Tile(90,36) second:Ring(64,5)",
            "Draw every child. Add appends another piece.",
        ),
        (
            "Cut",
            "base:Disc(78) hole:Disc(51)",
            "Remove the second shape from the first.",
        ),
        (
            "Blend",
            "first:Disc(60) second:Tile(140,32) softness:12",
            "Fuse two contours with a soft seam.",
        ),
    ] {
        define("Shapes", name, args, help, "")
    }
    for (name, args, help) in [
        (
            "Spin",
            "speed:24 part:Tile(76,25)",
            "Turn over time around the current origin.",
        ),
        (
            "Move",
            "x:24 y:0 part:Tile(76,25)",
            "Shift a piece in drawing points.",
        ),
        (
            "Repeat",
            "count:5 part:Move(58,0,Tile(40,12))",
            "Repeat around the origin. Move inside to open the center.",
        ),
        (
            "Turn",
            "angle:30 part:Tile(76,25)",
            "Rotate by a fixed angle in degrees.",
        ),
        (
            "Scale",
            "size:0.65 part:Tile(76,25)",
            "Multiply the size of the whole branch.",
        ),
        (
            "Fan",
            "count:5 spread:30 arc:0 part:Fin(70,13)",
            "Spread copies from a row to a wheel.",
        ),
        (
            "Sway",
            "sway:0.16 rate:3 part:Tile(22,99)",
            "Bend sideways in a traveling wave.",
        ),
        (
            "Ripple",
            "part:Disc(75) strength:4 frequency:12 rate:3",
            "Ripple a contour over time.",
        ),
        (
            "Warp",
            "part:Disc(75) strength:9 frequency:3",
            "Distort a mark with flowing noise.",
        ),
    ] {
        define("Motion", name, args, help, "")
    }
    define(
        "Motion",
        "Radians",
        "part:Tile(76,25) radians:0",
        "Rotate in radians.",
        "",
    );
    define(
        "Materials",
        "Outline",
        "part:Tile(76,25) thickness:1",
        "Draw the 2024 inward stroke.",
        "",
    );
    define(
        "Materials",
        "Ink",
        "part:Disc(50) thickness:1 padding:0 alpha:1 factor:1 filled:0",
        "Original line or fill with mesh clipping.",
        "",
    );
    define(
        "Materials",
        "RgbaPaint",
        "red:1 green:1 blue:1 alpha:1 part:Disc(80)",
        "Paint with linear RGBA channels.",
        "",
    );
    define(
        "Materials",
        "LinearGrad",
        "part:Disc(80) x1:0 y1:0 x2:0 y2:1 p1:0 p2:1 r1:1 g1:1 b1:1 a1:1 r2:0 g2:0 b2:0 a2:0 factor:1",
        "Original 2024 linear gradient fill.",
        "",
    );
    define(
        "Materials",
        "RadialGrad",
        "part:Disc(80) cx:0 cy:0 rad:1 p1:0 p2:1 r1:1 g1:1 b1:1 a1:1 r2:0 g2:0 b2:0 a2:0 factor:1",
        "Original 2024 radial gradient fill.",
        "",
    );
    define(
        "Motion",
        "FbmWarp",
        "part:Disc(80) factor:1 octaves:2 lacunarity:2 gain:0.5 strength:0.2 ox:0 oy:0",
        "Original 2024 simplex FBM coordinate warp.",
        "",
    );
    define(
        "Motion",
        "ClipDisk",
        "part:Disc(80) rad:0.5 padding:0",
        "Clip a warped 2024 circle to its unwarped mesh.",
        "",
    );
    define(
        "Motion",
        "ClipRect",
        "part:Tile(80,80) w:1 h:1 padding:0",
        "Clip a warped 2024 rectangle to its unwarped mesh.",
        "",
    );
    define(
        "Shapes",
        "CurveShape",
        "dx:2 dy:0 curvature:0.5 thickness:0.5 aa:0.5 alpha:1",
        "Original 2024 cubic Bezier curve ribbon.",
        "",
    );
    for (name, help) in [
        ("Gold", "Paint a warm yellow."),
        ("Mint", "Paint a cool green."),
        ("Coral", "Paint a warm coral."),
        ("Rose", "Paint deep pink."),
        ("White", "Paint white."),
        ("Glow", "Add a luminous glass surface."),
        ("Fire", "Light hot filaments."),
        ("Pearl", "Add pearly ribs."),
        ("Flat", "Suppress effects inside this branch."),
    ] {
        define("Materials", name, "part:Tile(76,25)", help, "")
    }
    define(
        "Materials",
        "Color",
        "red:0.1 green:0.8 blue:0.7 part:Disc(80)",
        "Set linear color channels from zero to one.",
        "",
    );
    define(
        "Materials",
        "Finish",
        "light:0 part:Disc(80) phase:0",
        "Flat at −1, glow at 0, fire at 1, pearl at 2. Use Time for an animated phase.",
        "",
    );
    for (name, args, help) in [
        ("Plus", "value:1 amount:1", "Add two values."),
        ("Times", "value:1 factor:2", "Multiply two values."),
        ("Minus", "value:1 amount:1", "Subtract the second value."),
        (
            "Wave",
            "value:50 range:8 rate:2",
            "Oscillate around the base value.",
        ),
        ("Divide", "value:1 divisor:2", "Divide by a nonzero number."),
        ("Negate", "value:1", "Reverse the sign."),
        ("abs", "value:0", "Absolute value."),
        ("floor", "value:0", "Round down to the nearest integer."),
        ("even", "value:0", "1 if integer part is even, 0 otherwise."),
        ("eq", "a:0 b:0", "1 if equal, 0 otherwise."),
        ("If", "cond:1 then:1 else:0", "Choose between two numbers."),
        (
            "rand",
            "seed:0",
            "Deterministic pseudo-random value in [0, 1).",
        ),
        ("srgb", "value:1", "Convert sRGB channel to linear."),
        ("max", "a:0 b:1", "Larger of two values."),
        ("Sine", "phase:0", "Sine of an angle in radians."),
        ("Cosine", "phase:0", "Cosine of an angle in radians."),
        ("Time", "", "Elapsed animation time in seconds."),
        (
            "Index",
            "",
            "Zero-based copy index in the nearest Repeat or Fan.",
        ),
    ] {
        define("Math", name, args, help, "")
    }
    // p0, p1, ... are lexical parameter references. Nothing is bound by display name.
    for (name, args, body) in [
        (
            "Orbit",
            "count:9 radius:84",
            "Repeat(p0,Move(p1,0,Turn(-32,Tile(38,13))))",
        ),
        (
            "Sparks",
            "count:9",
            "Gold(Turn(20,Repeat(p0,Move(112,0,Diamond(18,10)))))",
        ),
        ("Halo", "radius:38", "Coral(Ring(p0,4))"),
        (
            "Rosette",
            "count:9 radius:84",
            "Repeat(p0,Move(p1,0,Diamond(48,23)))",
        ),
        ("Star", "count:6", "Repeat(p0,Move(38,0,Diamond(66,16)))"),
        ("Marks", "", "Join(Orbit(9,84),Sparks(9),Halo(38))"),
        (
            "Jelly",
            "width:91 reach:67",
            "Scale(Wave(1,0.04,2.5),Join(Finish(0,Blend(Bell(p0),Arms(p1),9),Time()),Move(21,13,Eye(29))))",
        ),
        (
            "Bell",
            "width:91",
            "Cut(Move(0,12,Oval(Times(Wave(p0,6,2.8),2),Wave(152,-14,2.8))),Ripple(Move(0,-125,Oval(560,200)),4,12,2.8))",
        ),
        (
            "Arms",
            "reach:67",
            "Fan(5,31,0,Sway(0.16,3,Move(0,-12,Turn(-90,Thread(Plus(Plus(p0,51),Times(10,Sine(Plus(Times(2.8,Time()),Index())))),14,16)))))",
        ),
        (
            "Ember",
            "radius:84 length:59",
            "Finish(1,Turn(Wave(0,5,4),Blend(Move(25,0,Oval(Times(p0,1.36),Times(p0,1.62))),Plume(p1),14)),Time())",
        ),
        (
            "Plume",
            "length:59",
            "Turn(-90,Fan(5,22,0.12,Sway(0.13,6.2,Turn(-90,Fin(Plus(p0,Wave(53,24,5.5)),15)))))",
        ),
        (
            "Bloom",
            "count:8 length:46",
            "Finish(2,Join(Ring(34,12),Spin(19,Fan(p0,28,1,Sway(0.12,1.2,Turn(-90,Fin(Plus(p1,Wave(42,17,1.4)),17)))))),Time())",
        ),
    ] {
        define(
            "Recipes",
            name,
            args,
            match name {
                "Orbit" => "Space tilted bars around a circle.",
                "Rosette" => "Repeat slim diamonds around a circle.",
                "Halo" => "Draw a coral ring at this radius.",
                "Sparks" => "Scatter gold diamonds around the centre.",
                "Jelly" => "Pulse a bell with swaying arms and a blinking eye.",
                _ => "Open Source to inspect this recipe or expand one local copy.",
            },
            body,
        )
    }
    define(
        "Math",
        "Pulse",
        "value:14",
        "A reusable wave with a variable center.",
        "Wave(p0,4,2)",
    );
    lib
}

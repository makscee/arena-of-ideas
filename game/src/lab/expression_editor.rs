//! Visual Lab. Only a successful lowering changes the live preview.
use super::*;
use egui::{
    Key, TextEdit,
    text::{CCursor, CCursorRange},
};
type Span = std::ops::Range<usize>;

// Source colors and stats from the original 2024 hero/house records.
// The owner belongs to the draft, never to the expression copied out of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Visual {
    pub name: &'static str,
    pub house: &'static str,
    pub source: &'static str,
    pub srgb: [u8; 3],
    pub hp: i32,
    pub pwr: i32,
    pub rarity: u8,
}
pub(crate) const VISUALS: &[Visual] = include!("../../assets/visuals/catalog.rs");
type Snapshot = (String, Option<Visual>);

pub(crate) fn visual_index(name: &str) -> Option<usize> {
    VISUALS.iter().position(|v| v.name == name)
}

pub(crate) fn visual_linear(srgb: [u8; 3]) -> [f32; 3] {
    let c = bevy::color::Color::srgb_u8(srgb[0], srgb[1], srgb[2]).to_linear();
    [c.red, c.green, c.blue]
}

fn same_source(a: &str, b: &str) -> bool {
    let ta = crate::expression::tokens(a);
    let tb = crate::expression::tokens(b);
    ta.len() == tb.len() && ta.iter().zip(&tb).all(|(x, y)| x.text == y.text)
}

pub(crate) fn compile_gallery_wgsl(
    visual: Visual,
    source_override: Option<&str>,
) -> Result<String, String> {
    Ok(build_gallery_wgsl(&compile_hero_form(
        visual,
        source_override,
    )?))
}

pub(crate) fn compile_hero_form(
    visual: Visual,
    source_override: Option<&str>,
) -> Result<String, String> {
    let lib = vocabulary();
    let base_lib = library();
    let src = source_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| visual.source.trim());
    let (_, parsed) = syntax::Text::parse(src, &lib, &[])
        .map_err(|(_, e)| e)
        .or_else(|_| syntax::Text::parse(visual.source.trim(), &lib, &[]).map_err(|(_, e)| e))?;
    let lowered = lower(&parsed, false, visual_linear(visual.srgb), false)?;
    render::fixed_form(&base_lib, &lowered, "hero_form")
}

fn build_gallery_wgsl(hero_fn: &str) -> String {
    let template = include_str!("../spirit.wgsl");
    let (head, _) = template
        .split_once("// GALLERY_SPLIT")
        .expect("spirit.wgsl missing GALLERY_SPLIT marker");
    let (before_uniforms, after_start) = head
        .split_once("// SPIRIT_UNIFORMS_START")
        .expect("spirit.wgsl missing SPIRIT_UNIFORMS_START");
    let (_, body) = after_start
        .split_once("// SPIRIT_UNIFORMS_END")
        .expect("spirit.wgsl missing SPIRIT_UNIFORMS_END");
    const GALLERY_UNIFORMS: &str = r#"
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint_and_facing: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> focus: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> frame_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> clip_rect: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> occlude_rect: vec4<f32>;
"#;
    const GALLERY_FRAGMENT: &str = r#"
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    if mesh.world_position.x < clip_rect.x || mesh.world_position.x > clip_rect.z
        || mesh.world_position.y < clip_rect.y || mesh.world_position.y > clip_rect.w {
        discard;
    }
    if occlude_rect.z > occlude_rect.x && occlude_rect.w > occlude_rect.y
        && mesh.world_position.x >= occlude_rect.x && mesh.world_position.x <= occlude_rect.z
        && mesh.world_position.y >= occlude_rect.y && mesh.world_position.y <= occlude_rect.w {
        discard;
    }
    let t = focus.y;
    let p = (mesh.uv - vec2(0.5)) * vec2(1.0, -1.0) * 4.0;
    let shape = hero_form(p, t);
    let d = shape.d;
    let edge = max(fwidth(d) * 0.65, 0.001);
    let body = select(1.0 - smoothstep(-edge, edge, d), shape.coverage, shape.coverage >= 0.0);
    let tint = shape.tint;
    var color = vec4(tint, body);
    let fx = shape.effect;
    if fx.light >= 0.0 {
        let lit = shade(p, fx.d, fx.tint, fx.light, fx.phase);
        if shape.lit {
            color = vec4(lit.rgb, max(body, lit.a));
        } else {
            let alpha = body + (1.0 - body) * lit.a;
            color = vec4(mix(lit.rgb, tint, body / max(alpha, 0.00001)), alpha);
        }
    }
    let eye = shape.eye;
    let glance = smoothstep(0.83, 0.98, sin(t * 1.73));
    let pupil = eye - vec2(0.25 - 0.32 * glance, 0.074 * sin(t * 1.8) + 0.15 * glance);
    let aa = clamp(fwidth(length(eye)) * 0.6, 0.01, 0.09);
    var ink = mix(vec3(0.014), vec3(0.97, 0.98, 1.0), disc(eye, 0.85, aa));
    ink = mix(ink, 0.42 * tint, disc(pupil, 0.60, aa));
    ink = mix(ink, vec3(0.004, 0.006, 0.022), disc(pupil, 0.45, aa));
    ink = mix(ink, vec3(1.0), disc(pupil - vec2(0.16, 0.24), 0.15, aa));
    let out_rgb = mix(color.rgb, ink, disc(eye, 1.0, aa) * body);
    if frame_color.w > 0.5 {
        return apply_unit_frame(vec4(out_rgb, color.a), p, frame_color.rgb);
    }
    if abs(p.x) > 1.12 || abs(p.y) > 1.12 {
        discard;
    }
    var mask = 1.0;
    if focus.z > 0.5 {
        let orb_aa = max(fwidth(length(p)) * 1.1, 0.015);
        mask *= smoothstep(0.265 - orb_aa, 0.265 + orb_aa, length(p - vec2(-0.930, 0.954)));
        mask *= smoothstep(0.335 - orb_aa, 0.335 + orb_aa, length(p - vec2(-0.882, -0.882)));
        mask *= smoothstep(0.335 - orb_aa, 0.335 + orb_aa, length(p - vec2(0.882, -0.882)));
        if focus.z > 1.5 {
            mask *= smoothstep(0.290 - orb_aa, 0.290 + orb_aa, length(p - vec2(0.906, 0.930)));
        }
    }
    let out_a = color.a * tint_and_facing.w * mask;
    if out_a <= 0.002 {
        discard;
    }
    return vec4(out_rgb, out_a);
}
"#;
    format!("{before_uniforms}{GALLERY_UNIFORMS}{body}\n{hero_fn}\n{GALLERY_FRAGMENT}")
}

const EXAMPLE: &str =
    "Combine(Repeat(Translate(Circle, vec2(2.0 * sin(Time + Index * 0.5), Index)), 3), Rect)";
const SHAPES: &[(&str, &str)] = &[
    ("Circle", "Circle"),
    ("Rect", "Rect"),
    ("Square", "Square(1.13)"),
    ("Disk", "Disk(0.5)"),
    ("Rectangle", "Rectangle(1.0, 0.3)"),
    ("Stroke", "Stroke(Disk(0.5), 1.0, 0.0, 1.0)"),
    ("Fill", "Fill(Disk(0.5), 0.0, 1.0)"),
    (
        "LinearGradient",
        "LinearGradient(Fill(Disk(0.5), 0.0, 1.0), 0.0, -0.5, 0.0, 0.5, 0.0, 1.0, UnitColor, Rgba(0.0, 0.0, 0.0, 0.0))",
    ),
    (
        "RadialGradient",
        "RadialGradient(Fill(Disk(0.5), 0.0, 1.0), 0.0, 0.0, 1.0, 0.0, 1.0, UnitColor, Rgba(0.0, 0.0, 0.0, 0.0))",
    ),
    (
        "Fbm",
        "Fbm(Stroke(Disk(0.7), 1.0, 0.0, 1.0), 2, 2.0, 0.5, 0.3, 0.0, 0.0)",
    ),
    ("Curve", "Curve(2.0, 0.0, 0.5, 0.5, 0.5, 1.0)"),
    ("Shift", "Shift(Rect, 0.0, 0.0)"),
    ("Polar", "Polar(Rect, 0.0, 0.3)"),
    ("Rotate", "Rotate(Rect, 0.0)"),
    ("Outline", "Outline(Rect, 1.0)"),
    ("Color", "Color(Rect, UnitColor)"),
    ("Translate", "Translate(Circle, vec2(0.0, 0.0))"),
    ("Repeat", "Repeat(Circle, 3)"),
    ("Combine", "Combine(Circle, Rect)"),
];
const NUMBERS: &[(&str, &str)] = &[
    ("Time", "Time"),
    ("Index", "Index"),
    ("sin", "sin(0.0)"),
    ("cos", "cos(0.0)"),
    ("abs", "abs(0.0)"),
    ("floor", "floor(0.0)"),
    ("even", "even(0.0)"),
    ("eq", "eq(0.0, 0.0)"),
    ("If", "If(1.0, 1.0, 0.0)"),
    ("rand", "rand(0.0)"),
    ("max", "max(0.0, 1.0)"),
];
const MATH: &[(&str, &str)] = &[
    ("sin", "sin($)"),
    ("cos", "cos($)"),
    ("abs", "abs($)"),
    ("floor", "floor($)"),
    ("even", "even($)"),
    ("eq", "eq($, 0.0)"),
    ("If", "If($, 1.0, 0.0)"),
    ("rand", "rand($)"),
    ("max", "max($, 1.0)"),
    ("Multiply", "2.0 * $"),
    ("Add", "$ + 1.0"),
];
const WRAP: &[(&str, &str)] = &[
    ("Translate", "Translate($, vec2(0.0, 0.0))"),
    ("Repeat", "Repeat($, 3)"),
    ("Combine", "Combine($, Rect)"),
    ("Rotate", "Rotate($, 0.0)"),
    ("Outline", "Outline($, 1.0)"),
    ("Stroke", "Stroke($, 1.0, 0.0, 1.0)"),
    ("Fill", "Fill($, 0.0, 1.0)"),
    (
        "LinearGradient",
        "LinearGradient($, 0.0, -0.5, 0.0, 0.5, 0.0, 1.0, UnitColor, Rgba(0.0, 0.0, 0.0, 0.0))",
    ),
    (
        "RadialGradient",
        "RadialGradient($, 0.0, 0.0, 1.0, 0.0, 1.0, UnitColor, Rgba(0.0, 0.0, 0.0, 0.0))",
    ),
    ("Fbm", "Fbm($, 2, 2.0, 0.5, 0.3, 0.0, 0.0)"),
    ("Shift", "Shift($, 0.0, 0.0)"),
    ("Polar", "Polar($, 0.0, 0.3)"),
    ("Color", "Color($, UnitColor)"),
];

fn vocabulary() -> Library {
    let mut lib = library();
    lib.retain(|k, _| {
        matches!(
            k.as_str(),
            "Time"
                | "Index"
                | "abs"
                | "floor"
                | "even"
                | "eq"
                | "If"
                | "rand"
                | "max"
                | "Sine"
                | "Cosine"
                | "Join"
                | "Plus"
                | "Minus"
                | "Times"
                | "Divide"
                | "Negate"
        )
    });
    lib.get_mut("Join").unwrap().name = "Combine".into();
    for (key, name, fields) in [
        ("Circle", "Circle", ""),
        ("Rect", "Rect", ""),
        ("Square", "Square", "size"),
        ("Rectangle", "Rectangle", "width height"),
        ("Disk", "Disk", "radius"),
        ("Stroke", "Stroke", "shape thickness padding alpha"),
        ("Fill", "Fill", "shape padding alpha"),
        (
            "LinearGradient",
            "LinearGradient",
            "shape x1 y1 x2 y2 start end from to",
        ),
        (
            "RadialGradient",
            "RadialGradient",
            "shape cx cy radius start end from to",
        ),
        ("Fbm", "Fbm", "shape octaves lacunarity gain strength ox oy"),
        ("Curve", "Curve", "dx dy curvature thickness aa alpha"),
        ("Shift", "Shift", "shape x y"),
        ("Polar", "Polar", "shape radians distance"),
        ("Rotate", "Rotate", "shape radians"),
        ("Outline", "Outline", "shape thickness"),
        ("Color", "Color", "shape color"),
        ("UnitColor", "UnitColor", ""),
        ("Rgba", "Rgba", "r g b a"),
        ("@vector", "vec2", "x y"),
        ("Translate", "Translate", "shape offset"),
        ("Repeat", "Repeat", "shape count"),
    ] {
        let inputs = fields
            .split_whitespace()
            .map(|s| {
                Input::new(
                    s,
                    match s {
                        "shape" | "offset" => Shape,
                        "color" | "from" | "to" => Tint,
                        _ => Number,
                    },
                    Node::number(0.),
                )
            })
            .collect();
        lib.insert(
            key.into(),
            Spec {
                name: name.into(),
                inputs,
                group: "Visual Lab",
                output: if matches!(key, "UnitColor" | "Rgba") {
                    Tint
                } else {
                    Shape
                },
                help: "",
                body: None,
                revision: 0,
                hidden: false,
            },
        );
    }
    lib
}

fn primitive_scale(n: &Node) -> f32 {
    match n.op.as_str() {
        "Disk" | "Circle" => 1.,
        "Rectangle" | "Square" | "Rect" => 2.,
        "Stroke" | "Fill" | "Outline" | "Color" | "LinearGradient" | "RadialGradient" | "Fbm"
            if !n.args.is_empty() =>
        {
            primitive_scale(&n.args[0])
        }
        _ => 1.,
    }
}

enum MeshClip<'a> {
    Disk(&'a Node, &'a Node),
    Rect(&'a Node, &'a Node, &'a Node),
    Square(&'a Node, &'a Node),
}

fn extract_mesh_clip(n: &Node) -> Option<MeshClip<'_>> {
    match n.op.as_str() {
        "Color" | "LinearGradient" | "RadialGradient" if !n.args.is_empty() => {
            extract_mesh_clip(&n.args[0])
        }
        "Stroke" if n.args.len() >= 3 => {
            let pad = &n.args[2];
            match n.args[0].op.as_str() {
                "Disk" => Some(MeshClip::Disk(&n.args[0].args[0], pad)),
                "Rectangle" => Some(MeshClip::Rect(&n.args[0].args[0], &n.args[0].args[1], pad)),
                "Square" => Some(MeshClip::Square(&n.args[0].args[0], pad)),
                _ => None,
            }
        }
        "Fill" if n.args.len() >= 2 => {
            let pad = &n.args[1];
            match n.args[0].op.as_str() {
                "Disk" => Some(MeshClip::Disk(&n.args[0].args[0], pad)),
                "Rectangle" => Some(MeshClip::Rect(&n.args[0].args[0], &n.args[0].args[1], pad)),
                "Square" => Some(MeshClip::Square(&n.args[0].args[0], pad)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn lower_tint(n: &Node, inside: bool, color: [f32; 3]) -> Result<[Node; 4], String> {
    let num = Node::number;
    let call = Node::call;
    match n.op.as_str() {
        "UnitColor" => Ok([num(color[0]), num(color[1]), num(color[2]), num(1.)]),
        "Rgba" => Ok([
            call("srgb", vec![lower(&n.args[0], inside, color, false)?]),
            call("srgb", vec![lower(&n.args[1], inside, color, false)?]),
            call("srgb", vec![lower(&n.args[2], inside, color, false)?]),
            lower(&n.args[3], inside, color, false)?,
        ]),
        _ => Err("Expected UnitColor or Rgba(r, g, b, a)".into()),
    }
}

fn lower(n: &Node, inside: bool, color: [f32; 3], unclipped: bool) -> Result<Node, String> {
    let num = Node::number;
    let call = Node::call;
    if n.literal() {
        return Ok(n.clone());
    }
    let a = &n.args;
    let low = |node: &Node, nested| lower(node, nested, color, false);
    let units = |v: Node| call("Times", vec![num(28.), v]);
    Ok(match n.op.as_str() {
        "Color" => {
            if a[1].op == "UnitColor" {
                let [r, g, b] = color;
                call(
                    "Color",
                    vec![
                        num(r),
                        num(g),
                        num(b),
                        lower(&a[0], inside, color, unclipped)?,
                    ],
                )
            } else {
                let [r, g, b, alpha] = lower_tint(&a[1], inside, color)?;
                call(
                    "RgbaPaint",
                    vec![r, g, b, alpha, lower(&a[0], inside, color, unclipped)?],
                )
            }
        }
        "UnitColor" => return Err("Use UnitColor as the color in Color(shape, UnitColor)".into()),
        "Rgba" => return Err("Use Rgba as a color argument".into()),
        "Circle" => call("Disc", vec![num(13.)]),
        "Rect" => call("Tile", vec![num(34.), num(20.)]),
        "Disk" => call(
            "Disc",
            vec![call("Times", vec![num(100.), low(&a[0], inside)?])],
        ),
        "Rectangle" => call(
            "Tile",
            a.iter()
                .map(|x| Ok(call("Times", vec![num(100.), low(x, inside)?])))
                .collect::<Result<_, String>>()?,
        ),
        "Stroke" | "Fill" => {
            let filled = n.op == "Fill";
            let pad = if filled { 1 } else { 2 };
            let scale = if matches!(a[0].op.as_str(), "Disk" | "Circle") {
                1.
            } else {
                2.
            };
            call(
                "Ink",
                vec![
                    low(&a[0], inside)?,
                    if filled { num(0.) } else { low(&a[1], inside)? },
                    if unclipped {
                        num(1000.)
                    } else {
                        low(&a[pad], inside)?
                    },
                    low(&a[pad + 1], inside)?,
                    num(scale),
                    num(if filled { 1. } else { 0. }),
                ],
            )
        }
        "LinearGradient" => {
            let factor = primitive_scale(&a[0]);
            let c1 = lower_tint(&a[7], inside, color)?;
            let c2 = lower_tint(&a[8], inside, color)?;
            let mut out = vec![lower(&a[0], inside, color, unclipped)?];
            for item in &a[1..7] {
                out.push(low(item, inside)?);
            }
            out.extend(c1);
            out.extend(c2);
            out.push(num(factor));
            call("LinearGrad", out)
        }
        "RadialGradient" => {
            let factor = primitive_scale(&a[0]);
            let c1 = lower_tint(&a[6], inside, color)?;
            let c2 = lower_tint(&a[7], inside, color)?;
            let mut out = vec![lower(&a[0], inside, color, unclipped)?];
            for item in &a[1..6] {
                out.push(low(item, inside)?);
            }
            out.extend(c1);
            out.extend(c2);
            out.push(num(factor));
            call("RadialGrad", out)
        }
        "Fbm" => {
            let clip = extract_mesh_clip(&a[0]);
            let factor = primitive_scale(&a[0]);
            let inner = lower(&a[0], inside, color, clip.is_some())?;
            let warped = call(
                "FbmWarp",
                vec![
                    inner,
                    num(factor),
                    low(&a[1], inside)?,
                    low(&a[2], inside)?,
                    low(&a[3], inside)?,
                    low(&a[4], inside)?,
                    low(&a[5], inside)?,
                    low(&a[6], inside)?,
                ],
            );
            match clip {
                Some(MeshClip::Disk(r, pad)) => {
                    call("ClipDisk", vec![warped, low(r, inside)?, low(pad, inside)?])
                }
                Some(MeshClip::Rect(w, h, pad)) => call(
                    "ClipRect",
                    vec![warped, low(w, inside)?, low(h, inside)?, low(pad, inside)?],
                ),
                Some(MeshClip::Square(s, pad)) => {
                    let s = low(s, inside)?;
                    call("ClipRect", vec![warped, s.clone(), s, low(pad, inside)?])
                }
                None => warped,
            }
        }
        "Curve" => call(
            "CurveShape",
            a.iter()
                .map(|x| low(x, inside))
                .collect::<Result<_, String>>()?,
        ),
        "Shift" | "Polar" => {
            let x = low(&a[1], inside)?;
            let y = low(&a[2], inside)?;
            let (x, y) = if n.op == "Polar" {
                let component = |op| call("Times", vec![call(op, vec![x.clone()]), y.clone()]);
                (component("Cosine"), component("Sine"))
            } else {
                (x, y)
            };
            let points = |v| call("Times", vec![num(100.), v]);
            call("Move", vec![points(x), points(y), low(&a[0], inside)?])
        }
        "Square" => {
            let size = call("Times", vec![num(100.), low(&a[0], inside)?]);
            call("Tile", vec![size.clone(), size])
        }
        "Rotate" => call("Radians", vec![low(&a[0], inside)?, low(&a[1], inside)?]),
        "Translate" => {
            if a[1].op != "@vector" {
                return Err("Translate needs a vec2 offset".into());
            }
            let v = &a[1].args;
            call(
                "Move",
                vec![
                    units(low(&v[0], inside)?),
                    units(low(&v[1], inside)?),
                    low(&a[0], inside)?,
                ],
            )
        }
        "Repeat" => call(
            "Fan",
            vec![low(&a[1], inside)?, num(0.), num(0.), low(&a[0], true)?],
        ),
        "@vector" => return Err("Use vec2 as a Translate offset".into()),
        "Index" if !inside => return Err("Index needs an enclosing Repeat".into()),
        op => call(
            op,
            a.iter().map(|x| low(x, inside)).collect::<Result<_, _>>()?,
        ),
    })
}
fn format_call(text: &syntax::Text, path: &Path, depth: usize) -> String {
    let span = &text.spans[path];
    let raw = &text.raw[span.all.clone()];
    let name = &text.raw[span.token.clone()];
    if !matches!(
        name,
        "Disk"
            | "Rectangle"
            | "Stroke"
            | "Fill"
            | "LinearGradient"
            | "RadialGradient"
            | "Fbm"
            | "Curve"
            | "Rgba"
            | "Shift"
            | "Polar"
            | "Combine"
            | "Repeat"
            | "Translate"
            | "vec2"
            | "Square"
            | "Rotate"
            | "Outline"
            | "Color"
    ) {
        return raw.into();
    }
    let children: Vec<_> = (0..)
        .map(|i| child(path, i))
        .take_while(|p| text.spans.contains_key(p))
        .collect();
    let parts: Vec<_> = children
        .iter()
        .map(|p| format_call(text, p, depth + 1))
        .collect();
    let flat = format!("{}({})", name, parts.join(", "));
    if flat.len() + depth * 2 <= 42 && !flat.contains('\n') {
        return flat;
    }
    let pad = "  ".repeat(depth);
    format!(
        "{name}(\n{pad}  {}\n{pad})",
        parts.join(&format!(",\n{pad}  "))
    )
}
pub(super) fn score(name: &str, q: &str) -> usize {
    let name = name.to_ascii_lowercase();
    let q = q.to_ascii_lowercase();
    let mut chars = name.chars();
    if name == q {
        6
    } else if name.starts_with(&q) {
        5
    } else if name.contains(&q) {
        3
    } else if q.chars().all(|c| chars.any(|x| x == c)) {
        if name.as_bytes().first() == q.as_bytes().first() {
            return 4;
        }
        2
    } else if q.chars().all(|c| name.contains(c)) {
        1
    } else {
        0
    }
}
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Actions,
    Replace,
    Wrap,
    Add,
    Complete,
}
struct Picker {
    mode: Mode,
    range: Span,
    query: String,
    index: usize,
    kind: Kind,
    indexed: bool,
}
impl Picker {
    fn choices(&self) -> Vec<(&'static str, &'static str)> {
        let mut list = match (self.mode, self.kind) {
            (_, Tint) => vec![
                ("UnitColor", "UnitColor"),
                ("Rgba", "Rgba(1.0, 1.0, 1.0, 1.0)"),
            ],
            (Mode::Wrap, Number) => MATH.to_vec(),
            (Mode::Wrap, Shape) => WRAP.to_vec(),
            (Mode::Complete, Number) => NUMBERS.to_vec(),
            (Mode::Complete, Shape) => [SHAPES, &[("vec2", "vec2(0.0, 0.0)")]].concat(),
            (_, Number) => NUMBERS.to_vec(),
            _ => SHAPES.to_vec(),
        };
        list.retain(|(n, _)| *n != "Index" || self.indexed);
        list.sort_by_key(|(n, _)| std::cmp::Reverse(score(n, &self.query)));
        list
    }
}
pub(super) struct Editor {
    raw: String,
    lib: Library,
    parsed: Option<(syntax::Text, Node)>,
    dirty: bool,
    error: String,
    picker: Option<Picker>,
    selection: Option<Span>,
    folds: BTreeSet<Path>,
    hints: bool,
    auto: bool,
    drag: Option<(Span, f32, bool)>,
    scrubbing: bool,
    drag_recorded: bool,
    filter: String,
    unit_index: usize,
    owner: Option<Visual>,
    past: Vec<Snapshot>,
    future: Vec<Snapshot>,
    caret: usize,
    keyboard_actions: bool,
    #[cfg(test)]
    pub(super) points: Vec<egui::Pos2>,
    #[cfg(test)]
    pub(super) selection_visible: bool,
}
impl Editor {
    pub fn new() -> Self {
        Self {
            raw: String::new(),
            lib: vocabulary(),
            parsed: None,
            dirty: true,
            error: String::new(),
            picker: None,
            selection: None,
            folds: default(),
            hints: false,
            auto: true,
            drag: None,
            scrubbing: false,
            drag_recorded: false,
            filter: String::new(),
            unit_index: 0,
            owner: None,
            past: vec![],
            future: vec![],
            caret: 0,
            keyboard_actions: false,
            #[cfg(test)]
            points: vec![],
            #[cfg(test)]
            selection_visible: false,
        }
    }
    pub(super) fn owner(&self) -> Option<Visual> {
        self.owner
    }
    fn unit_color(&self, side: usize) -> [f32; 3] {
        let Some(Visual { srgb, .. }) = self.owner else {
            return crate::TINTS[side][0];
        };
        visual_linear(srgb)
    }
    pub(super) fn load_with_draft(&mut self, visual: Visual, draft: Option<&str>) {
        let source = draft.unwrap_or_else(|| visual.source.trim());
        self.change(0..self.raw.len(), source);
        self.owner = Some(visual);
        self.resume();
    }
    fn load(&mut self, visual: Visual) {
        self.load_with_draft(visual, None);
    }
    fn update(&mut self, lab: &mut Lab) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.parsed = None;
        if self.raw.is_empty() {
            lab.live_roots[lab.side] = None;
            if let Ok(program) = lab.render_live() {
                lab.program = program;
            }
            self.error.clear();
            return;
        }
        let result = syntax::Text::parse(&self.raw, &self.lib, &[])
            .map_err(|(_, s)| s)
            .and_then(|(text, n)| {
                let lowered = lower(&n, false, self.unit_color(lab.side), false)?;
                let mut doc = lab.doc.clone();
                for s in 0..2 {
                    if let Some(root) = &lab.live_roots[s] {
                        doc.roots[s] = root.clone();
                    }
                }
                doc.roots[lab.side] = lowered.clone();
                let output = doc.render()?;
                lab.live_roots[lab.side] = Some(lowered);
                self.parsed = Some((text, n));
                lab.program = output.0;
                if let Some(owner) = self.owner {
                    let trimmed = self.raw.trim();
                    if same_source(trimmed, owner.source) {
                        if lab.hero_drafts.remove(owner.name).is_some() {
                            lab.mark_gallery_dirty(owner.name);
                        }
                    } else if lab
                        .hero_drafts
                        .get(owner.name)
                        .is_none_or(|prev| prev != trimmed)
                    {
                        lab.hero_drafts.insert(owner.name, trimmed.to_owned());
                        lab.mark_gallery_dirty(owner.name);
                    }
                }
                Ok(())
            });
        self.error = result.err().unwrap_or_default();
    }
    fn layout(ui: &Ui, raw: &str, width: f32, marks: &Decorations) -> std::sync::Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        let mut rest = raw;
        while let Some(c) = rest.chars().next() {
            let offset = raw.len() - rest.len();
            if let Some(span) = marks.folds.iter().find(|r| r.contains(&offset)) {
                // Preserve one caret position per source character, including line breaks.
                let mark = match offset - span.start {
                    0 => "(",
                    1 => "…",
                    2 => ")",
                    _ => "\u{200b}",
                };
                job.append(
                    mark,
                    0.,
                    egui::text::TextFormat {
                        font_id: egui::FontId::monospace(if offset - span.start < 3 {
                            15.
                        } else {
                            0.1
                        }),
                        color: QUIET,
                        ..default()
                    },
                );
                rest = &rest[c.len_utf8()..];
                continue;
            }
            let len = if c.is_alphabetic() {
                rest.find(|v: char| !v.is_alphanumeric())
                    .unwrap_or(rest.len())
            } else {
                c.len_utf8()
            };
            let (token, tail) = rest.split_at(len);
            let hint = tail.starts_with(':');
            let color = if hint {
                QUIET
            } else if c.is_ascii_digit() || c == '.' {
                GOLD
            } else if matches!(token, "Time" | "Index" | "UnitColor") {
                LINK
            } else if c.is_alphabetic() {
                MINT
            } else {
                Color32::LIGHT_GRAY
            };
            job.append(
                token,
                marks.hints.get(&offset).map_or(0., |h| h.1),
                egui::text::TextFormat {
                    font_id: egui::FontId::monospace(if hint { 12. } else { 15. }),
                    line_height: Some(23.),
                    color,
                    ..default()
                },
            );
            rest = tail;
        }
        ui.fonts_mut(|f| {
            if marks.hints.is_empty() {
                return f.layout_job(job);
            }
            // egui drops leading_space at soft wraps. Turn the separator space
            // into a display-only newline so the next row keeps its hint.
            let galley = f.layout_job(job.clone());
            let mut changed = false;
            for &index in marks.hints.keys() {
                if index == 0 || raw.as_bytes()[index - 1] != b' ' {
                    continue;
                }
                let mut cursor = CCursor::new(index);
                let previous = galley.pos_from_cursor(cursor);
                cursor.prefer_next_row = true;
                if galley.pos_from_cursor(cursor).top() > previous.top() {
                    let byte = job.text.char_indices().nth(index - 1).unwrap().0;
                    job.text.replace_range(byte..byte + 1, "\n");
                    changed = true;
                }
            }
            if changed { f.layout_job(job) } else { galley }
        })
    }
    fn record(&mut self) {
        if self.past.len() >= 100 {
            self.past.remove(0);
        }
        self.past.push((self.raw.clone(), self.owner));
        self.future.clear();
    }
    fn change(&mut self, range: Span, s: &str) {
        self.record();
        self.raw.replace_range(range, s);
        if self.auto
            && let Ok((text, _)) = syntax::Text::parse(&self.raw, &self.lib, &[])
        {
            self.raw = format_call(&text, &vec![], 0)
        }
        self.dirty = true;
        self.folds.clear();
        self.picker = None;
        self.selection = None;
    }
    fn apply(&mut self, p: &Picker, template: &str) {
        let old = &self.raw[p.range.clone()];
        let target = self.parsed.as_ref().and_then(|(text, root)| {
            text.spans
                .iter()
                .find(|(_, s)| s.all == p.range)
                .map(|(path, _)| (path.clone(), root.at(path).op.clone()))
        });
        let value = match p.mode {
            Mode::Wrap if template.contains(" * ") || template.contains(" + ") => {
                let multiply = template.contains(" * ");
                let mut value = if multiply {
                    if let Some((path, op)) = &target
                        && matches!(op.as_str(), "Plus" | "Minus")
                        && let Some((text, _)) = &self.parsed
                        && text.spans[path].all.start == text.spans[&child(path, 0)].all.start
                    {
                        format!("2.0 * ({old})")
                    } else {
                        format!("2.0 * {old}")
                    }
                } else {
                    format!("{old} + 1.0")
                };
                if let Some((path, _)) = &target
                    && let Some((&slot, parent)) = path.split_last()
                    && let Some((_, root)) = &self.parsed
                {
                    let op = root.at(parent).op.as_str();
                    if op == "Negate"
                        || (!multiply && matches!(op, "Times" | "Divide"))
                        || (slot == 1 && (op == "Divide" || (!multiply && op == "Minus")))
                    {
                        value = format!("({value})");
                    }
                }
                value
            }
            Mode::Wrap => template.replace('$', old),
            Mode::Add if old.starts_with("Combine(") && old.ends_with(')') => {
                format!("{}, {template})", &old[..old.len() - 1])
            }
            Mode::Add => format!("Combine({old}, {template})"),
            _ => template.into(),
        };
        self.change(p.range.clone(), &value);
        if let Ok((text, _)) = syntax::Text::parse(&self.raw, &self.lib, &[]) {
            let inserted = target
                .and_then(|(path, _)| text.spans.get(&path))
                .or_else(|| {
                    text.spans
                        .values()
                        .filter(|s| s.token.start >= p.range.start)
                        .min_by_key(|s| s.token.start)
                });
            if let Some(span) = inserted {
                let next = text
                    .spans
                    .values()
                    .filter(|s| {
                        span.all.contains(&s.token.start)
                            && self.raw[s.token.clone()].parse::<f32>().is_ok()
                    })
                    .min_by_key(|s| s.token.start);
                self.selection =
                    Some(next.map_or_else(|| span.token.end..span.token.end, |s| s.token.clone()));
            }
        } else {
            let end = p.range.start + value.len();
            self.selection = Some(end..end);
        }
    }
    fn completion(&mut self) {
        let before = &self.raw[..self.caret];
        let word = before
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap();
        self.picker = None;
        if !word.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return;
        }
        let mut stack = vec![];
        for (i, c) in before.char_indices() {
            match c {
                '(' => stack.push((
                    before[..i]
                        .trim_end()
                        .rsplit(|c: char| !c.is_ascii_alphanumeric())
                        .next()
                        .unwrap_or(""),
                    0usize,
                )),
                ')' => {
                    stack.pop();
                }
                ',' => {
                    if let Some(x) = stack.last_mut() {
                        x.1 += 1
                    }
                }
                _ => {}
            }
        }
        self.picker = Some(Picker {
            mode: Mode::Complete,
            range: self.caret - word.len()..self.caret,
            query: word.into(),
            index: 0,
            kind: stack
                .iter()
                .rev()
                .find(|(name, _)| !name.is_empty())
                .and_then(|(name, i)| {
                    let key = if *name == "vec2" {
                        "@vector"
                    } else {
                        syntax::alias(name)
                    };
                    self.lib.get(key)?.inputs.get(*i).map(|input| input.kind)
                })
                .unwrap_or(Shape),
            indexed: stack.contains(&("Repeat", 0)),
        });
    }
    fn actions_at_caret(&mut self) {
        let Some((text, root)) = &self.parsed else {
            return;
        };
        // Repeating the shortcut climbs to the enclosing call without moving through punctuation.
        let current = self
            .picker
            .as_ref()
            .filter(|p| p.mode == Mode::Actions)
            .and_then(|p| {
                text.spans
                    .iter()
                    .find(|(_, s)| s.all == p.range)
                    .map(|(path, _)| path)
            });
        let found = if let Some(current) = current {
            (0..current.len())
                .rev()
                .filter(|&i| root.at(&current[..i]).op != "@vector")
                .find_map(|i| text.spans.get_key_value(&current[..i]))
                .or_else(|| text.spans.get_key_value(current))
        } else {
            text.spans
                .iter()
                .filter(|(path, s)| {
                    root.at(path).op != "@vector"
                        && (s.all.start..=s.all.end).contains(&self.caret)
                        && !(0..path.len()).any(|i| self.folds.contains(&path[..i]))
                })
                .max_by_key(|(path, s)| (s.token.contains(&self.caret), path.len()))
        };
        let Some((path, span)) = found else { return };
        let n = root.at(path);
        self.keyboard_actions = true;
        self.selection = Some(span.all.clone());
        self.picker = Some(Picker {
            mode: Mode::Actions,
            range: span.all.clone(),
            query: String::new(),
            index: 0,
            kind: if n.literal() {
                Number
            } else {
                self.lib[&n.op].output
            },
            indexed: (0..path.len()).any(|i| root.at(&path[..i]).op == "Repeat" && path[i] == 0),
        });
    }
    fn ui_picker(&mut self, ui: &mut Ui) {
        let Some(mut p) = self.picker.take() else {
            return;
        };
        if p.mode == Mode::Actions {
            let key = |key| ui.input(|i| i.key_pressed(key));
            let fold = self.parsed.as_ref().and_then(|(t, _)| {
                t.spans
                    .iter()
                    .find(|(_, s)| {
                        s.all == p.range && s.token.start == s.all.start && s.token.end < s.all.end
                    })
                    .map(|(path, _)| path.clone())
            });
            let mut rows = vec![("Replace", Mode::Replace, MINT), ("Wrap", Mode::Wrap, LINK)];
            if p.kind == Tint {
                rows.truncate(1);
            } else {
                rows.push(("Add", Mode::Add, GOLD));
            }
            if fold.is_some() {
                rows.push((
                    if fold.as_ref().is_some_and(|p| self.folds.contains(p)) {
                        "Expand"
                    } else {
                        "Collapse (…)"
                    },
                    Mode::Actions,
                    QUIET,
                ));
            }
            for (arrow, step) in [(Key::ArrowDown, 1), (Key::ArrowUp, rows.len() - 1)] {
                if key(arrow) {
                    p.index = (p.index + step) % rows.len();
                    if p.kind == Number && rows[p.index].1 == Mode::Add {
                        p.index = (p.index + step) % rows.len();
                    }
                }
            }
            let mut pick = key(Key::Enter).then_some(p.index);
            for (i, (name, _, color)) in rows.iter().enumerate() {
                if ui
                    .add_enabled(
                        !(p.kind == Number && rows[i].1 == Mode::Add),
                        egui::Button::selectable(p.index == i, RichText::new(*name).color(*color))
                            .min_size(vec2(ui.available_width(), 27.)),
                    )
                    .clicked()
                {
                    pick = Some(i)
                }
            }
            if let Some(index) = pick {
                p.mode = rows[index].1;
                p.index = 0;
                if p.mode == Mode::Actions
                    && let Some(path) = fold
                {
                    if !self.folds.remove(&path) {
                        self.folds.insert(path);
                    }
                    self.selection = None;
                    return;
                }
            }
        } else {
            if p.mode != Mode::Complete {
                let response = ui.add(
                    TextEdit::singleline(&mut p.query)
                        .id(egui::Id::new("expression-filter"))
                        .hint_text("Find a function"),
                );
                response.request_focus();
                if response.changed() {
                    p.index = 0
                }
            }
            let choices = p.choices();
            let count = choices
                .iter()
                .take_while(|(name, _)| score(name, &p.query) > 0)
                .count();
            let key = |key| ui.input(|i| i.key_pressed(key));
            if key(Key::ArrowDown) {
                p.index += 1
            }
            if key(Key::ArrowUp) {
                p.index = p.index.saturating_sub(1)
            }
            p.index = p.index.min(count.saturating_sub(1));
            let mut pick = None;
            if count > 0 && key(Key::Enter) {
                pick = Some(choices[p.index].1)
            }
            egui::ScrollArea::vertical()
                .id_salt("expression-choices")
                .max_height(ui.available_height().max(64.))
                .show(ui, |ui| {
                    for (i, (name, template)) in choices.iter().enumerate() {
                        let response = ui.add_enabled(
                            i < count,
                            egui::Button::selectable(
                                p.index == i && i < count,
                                RichText::new(*name).color(match *name {
                                    "Index" | "Time" | "UnitColor" => LINK,
                                    "Multiply" | "Add" | "sin" | "cos" => GOLD,
                                    _ => MINT,
                                }),
                            )
                            .min_size(vec2(ui.available_width(), 26.)),
                        );
                        if response.clicked() {
                            pick = Some(*template)
                        }
                        if p.index == i
                            && ui.input(|k| {
                                k.key_pressed(Key::ArrowDown) || k.key_pressed(Key::ArrowUp)
                            })
                        {
                            response.scroll_to_me(None)
                        }
                    }
                });
            if let Some(template) = pick {
                self.apply(&p, template);
                return;
            }
        }
        self.picker = Some(p);
    }
    fn unit_menu(&mut self, ui: &mut Ui) {
        let menu = ui.menu_button(self.owner.map_or("Units", |v| v.name), |ui| {
            self.picker = None;
            ui.set_width(180.);
            let key = |k| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
            let (up, down, enter) = (key(Key::ArrowUp), key(Key::ArrowDown), key(Key::Enter));
            let search = ui.add(TextEdit::singleline(&mut self.filter).hint_text("Find unit"));
            search.request_focus();
            let mut units: Vec<_> = VISUALS
                .iter()
                .filter(|v| score(v.name, &self.filter) > 0)
                .collect();
            units.sort_by_key(|v| std::cmp::Reverse(score(v.name, &self.filter)));
            if search.changed() {
                self.unit_index = 0;
            }
            if units.is_empty() {
                ui.weak("No matches");
                return;
            }
            if down {
                self.unit_index = (self.unit_index + 1) % units.len();
            }
            if up {
                self.unit_index = (self.unit_index + units.len() - 1) % units.len();
            }
            egui::ScrollArea::vertical()
                .max_height(280.)
                .show(ui, |ui| {
                    for (i, &v) in units.into_iter().enumerate() {
                        let selected = i == self.unit_index;
                        let row = ui.selectable_label(selected, v.name);
                        if selected && (up || down || search.changed()) {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() || (enter && selected) {
                            self.load(v);
                            ui.close();
                            break;
                        }
                    }
                });
        });
        if menu.inner.is_none() {
            self.filter.clear();
            self.unit_index = 0;
        }
    }
    pub fn ui(&mut self, ui: &mut Ui, lab: &mut Lab) {
        let shortcut = if self
            .picker
            .as_ref()
            .is_some_and(|p| matches!(p.mode, Mode::Replace | Mode::Add | Mode::Wrap))
        {
            None
        } else {
            ui.input_mut(|i| {
                let mut redo = None;
                i.events.retain(|e| {
                    if let egui::Event::Key {
                        key: Key::Z,
                        pressed: true,
                        modifiers,
                        ..
                    } = e
                        && modifiers.command
                    {
                        redo = Some(modifiers.shift);
                        false
                    } else {
                        true
                    }
                });
                redo
            })
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button("Example").clicked() {
                self.change(0..self.raw.len(), EXAMPLE);
                self.owner = None;
            }
            self.unit_menu(ui);
            if let Some(owner) = self.owner
                && !same_source(&self.raw, owner.source)
                && ui
                    .button(RichText::new("Reset").color(GOLD))
                    .on_hover_text("Restore original 2024 expression")
                    .clicked()
            {
                self.load(owner);
            }
            if ui.button("Clear").clicked() {
                self.change(0..self.raw.len(), "");
                self.owner = None;
            }
            for redo in [false, true] {
                let (src, dst, label) = if redo {
                    (&mut self.future, &mut self.past, "Redo")
                } else {
                    (&mut self.past, &mut self.future, "Undo")
                };
                if ui
                    .add_enabled(!src.is_empty(), egui::Button::new(label))
                    .clicked()
                    || (!src.is_empty() && shortcut == Some(redo))
                {
                    let (text, owner) = src.pop().unwrap();
                    dst.push((std::mem::replace(&mut self.raw, text), self.owner));
                    self.owner = owner;
                    self.dirty = true;
                    self.picker = None;
                    self.folds.clear();
                    let end = self.raw.chars().count();
                    self.selection = Some(end..end);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.hints, "Hints");
            ui.checkbox(&mut self.auto, "Auto format");

            ui.weak("F6 · Actions")
                .on_hover_text("Cmd+Enter or F6 at the caret · R Replace · W Wrap · A Add");
        });
        self.update(lab);
        let id = ui.id().with(("expression", lab.side));
        let ctx = ui.ctx().clone();
        // Consume Enter before the picker can accept its first row.
        let actions = ctx.input_mut(|i| {
            i.count_and_consume_key(egui::Modifiers::COMMAND, Key::Enter)
                + i.count_and_consume_key(egui::Modifiers::NONE, Key::F6)
        });
        if actions > 0 {
            for _ in 0..actions {
                self.actions_at_caret();
            }
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.picker = None;
            self.selection = Some(self.caret..self.caret);
        } else if self
            .picker
            .as_ref()
            .is_some_and(|p| p.mode == Mode::Actions)
        {
            if self.keyboard_actions {
                ctx.input_mut(|i| {
                    i.events.retain(|event| {
                        if let egui::Event::Text(s) = event
                            && let Some(p) = self.picker.as_mut()
                        {
                            let action = match s.to_lowercase().as_str() {
                                "r" => Some(Mode::Replace),
                                "w" if p.kind != Tint => Some(Mode::Wrap),
                                "a" if p.kind == Shape => Some(Mode::Add),
                                _ => None,
                            };
                            if let Some(mode) = action {
                                p.mode = mode;
                                p.index = 0;
                            }
                            return false;
                        }
                        true
                    })
                });
            } else if ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Text(_)
                            | egui::Event::Paste(_)
                            | egui::Event::Key {
                                key: Key::Backspace | Key::Delete,
                                pressed: true,
                                ..
                            }
                    )
                })
            }) {
                self.picker = None;
            }
        }
        let mut tab_target = None;
        if ctx.memory(|m| m.has_focus(id))
            && let Some((text, _)) = &self.parsed
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab))
        {
            tab_target = text
                .spans
                .values()
                .filter(|s| self.raw[s.token.clone()].parse::<f32>().is_ok())
                .min_by_key(|s| (s.token.start < self.caret, s.token.start))
                .map(|s| s.token.clone());
            self.picker = None;
        }
        let restore_focus = self.selection.is_some() && self.picker.is_none();
        if let Some(r) = self.selection.take() {
            let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(r.start),
                CCursor::new(r.end),
            )));
            state.store(&ctx, id);
            ctx.memory_mut(|m| m.request_focus(id));
        }
        if self
            .picker
            .as_ref()
            .is_some_and(|p| matches!(p.mode, Mode::Wrap | Mode::Add | Mode::Replace))
        {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("expression-filter")));
        }
        let marks = self.decorations(ui);
        let mut shown = self.raw.clone();
        let before = &self.raw;
        if self.drag.is_some()
            && ctx.input(|i| i.pointer.is_decidedly_dragging())
            && !self.scrubbing
        {
            self.scrubbing = true;
            self.drag_recorded = false;
            self.picker = None;
            self.selection = None;
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        let mut intercepted = vec![];
        if self
            .picker
            .as_ref()
            .is_some_and(|p| matches!(p.mode, Mode::Complete | Mode::Actions))
            && ctx.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowRight))
        {
            self.picker = None;
        }
        if self
            .picker
            .as_ref()
            .is_some_and(|p| matches!(p.mode, Mode::Complete | Mode::Actions))
        {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    if matches!(
                        e,
                        egui::Event::Key {
                            key: Key::Enter | Key::ArrowUp | Key::ArrowDown,
                            pressed: true,
                            ..
                        }
                    ) {
                        intercepted.push(e.clone());
                        false
                    } else {
                        true
                    }
                })
            });
        }
        let height = (ui.available_height() - 44.).max(64.);
        let empty = Decorations::default();
        let area = egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                TextEdit::multiline(&mut shown)
                    .lock_focus(true)
                    .id(id)
                    .interactive(!self.scrubbing)
                    .font(egui::FontId::monospace(15.))
                    .desired_width(ui.available_width())
                    .desired_rows(3)
                    .layouter(&mut |ui, t, width| {
                        Self::layout(
                            ui,
                            t.as_str(),
                            width,
                            if t.as_str() == before { &marks } else { &empty },
                        )
                    })
                    .hint_text("Type or choose a primitive")
                    .show(ui)
            });
        ctx.input_mut(|i| i.events.extend(intercepted));
        let out = area.inner;
        if restore_focus {
            out.response.request_focus();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let selected = out
                .cursor_range
                .map(|c| {
                    let r = c.as_sorted_char_range();
                    shown
                        .chars()
                        .skip(r.start)
                        .take(r.len())
                        .collect::<String>()
                })
                .unwrap_or_default();
            web_selection(&selected);
        }
        // egui resolves Tab focus traversal during widget layout. Restore the
        // source selection on the next pass before processing the next key.
        if tab_target.is_some() {
            self.selection = tab_target;
            ctx.request_repaint();
        }
        #[cfg(test)]
        {
            self.selection_visible = out.cursor_range.is_some_and(|r| !r.is_empty());
            self.points = (0..before.chars().count())
                .map(|i| {
                    let at = |j| out.galley.pos_from_cursor(CCursor::new(j));
                    at(i).union(at(i + 1)).center() + out.galley_pos.to_vec2()
                })
                .collect();
        }
        if let Some(r) = out.cursor_range {
            self.caret = r.primary.index;
        }
        let at = |b| {
            out.galley
                .pos_from_cursor(CCursor::new(b))
                .translate(out.galley_pos.to_vec2())
        };
        if shown == self.raw {
            let paint = ui.painter().with_clip_rect(area.inner_rect);
            for (index, (hint, width)) in &marks.hints {
                let pos = at(*index).left_center() - vec2(*width, 0.);
                paint.text(
                    pos,
                    egui::Align2::LEFT_CENTER,
                    hint,
                    egui::FontId::monospace(12.),
                    QUIET,
                );
            }
        }
        if shown != self.raw {
            self.record();
            self.raw = shown;
            self.dirty = true;
            self.folds.clear();
            let pos = out.cursor_range.map_or(0, |r| r.primary.index);
            self.caret = self
                .raw
                .char_indices()
                .nth(pos)
                .map_or(self.raw.len(), |(i, _)| i);
            self.completion();
        } else if out.response.clicked() || out.response.dragged() || out.response.hovered() {
            let pointer = ctx.pointer_hover_pos().unwrap_or_default();
            let idx = out.galley.cursor_from_pos(pointer - out.galley_pos).index;
            let offset = idx;
            let mut hit = false;
            if let Some((text, root)) = &self.parsed {
                for (path, s) in &text.spans {
                    let folded = self.folds.contains(path);
                    if !folded && !(s.token.start..=s.token.end + 1).contains(&offset) {
                        continue;
                    }
                    if marks.folds.iter().any(|r| r.contains(&s.token.start)) {
                        continue;
                    }
                    let rect = at(s.token.start).union(at(s.token.end)).expand(1.);
                    let can_fold = s.token.start == s.all.start
                        && text.raw[s.token.end..s.all.end].starts_with('(');
                    let bracket =
                        at(s.token.end).union(at(if folded { s.all.end } else { s.token.end + 1 }));
                    if can_fold && !folded && bracket.contains(pointer) {
                        ui.painter()
                            .rect_filled(bracket, 2., GOLD.gamma_multiply(0.35));
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        out.response.clone().on_hover_text("Collapse call");
                        if out.response.clicked() {
                            self.folds.insert(path.clone());
                            self.picker = None;
                            self.selection = None;
                            ctx.memory_mut(|m| m.surrender_focus(id));
                        }
                        hit = true;
                        break;
                    }
                    if !(rect.contains(pointer) || (folded && bracket.contains(pointer))) {
                        continue;
                    }
                    hit = true;
                    let n = root.at(path);
                    let kind = if n.literal() {
                        Number
                    } else {
                        self.lib[&n.op].output
                    };
                    let repeat = (0..path.len())
                        .rev()
                        .find(|&i| root.at(&path[..i]).op == "Repeat" && path[i] == 0);
                    let indexed = repeat.is_some();
                    ui.painter()
                        .rect_filled(rect, 2., MINT.gamma_multiply(0.23));
                    ctx.set_cursor_icon(if n.literal() {
                        egui::CursorIcon::ResizeHorizontal
                    } else {
                        egui::CursorIcon::PointingHand
                    });
                    if kind == Tint && self.picker.is_none() && self.drag.is_none() {
                        if n.op == "UnitColor" {
                            let [r, g, b] = self.unit_color(lab.side);
                            let color = bevy::color::Color::linear_rgb(r, g, b).to_srgba();
                            instant_value(&ctx, rect, color.to_hex());
                        } else if n.op == "Rgba" && n.args.len() == 4 {
                            let ch = |i| {
                                (evaluate(&self.lib, &n.args[i], lab.clock, 0.).clamp(0., 1.)
                                    * 255.)
                                    .round() as u8
                            };
                            instant_value(
                                &ctx,
                                rect,
                                format!("#{:02X}{:02X}{:02X}{:02X}", ch(0), ch(1), ch(2), ch(3)),
                            );
                        }
                    }
                    if (kind == Number || n.op == "@vector")
                        && self.picker.is_none()
                        && self.drag.is_none()
                    {
                        let value = |index| {
                            let eval = |node| evaluate(&self.lib, node, lab.clock, index);
                            if n.op == "@vector" {
                                format!("({:.3}, {:.3})", eval(&n.args[0]), eval(&n.args[1]))
                            } else {
                                format!("{:.3}", eval(n))
                            }
                        };
                        let mut uses_index = false;
                        n.walk(&mut vec![], &mut |_, v| uses_index |= v.op == "Index");
                        let label = if let Some(i) = repeat
                            && uses_index
                        {
                            let count =
                                evaluate(&self.lib, &root.at(&path[..i]).args[1], lab.clock, 0.)
                                    .round()
                                    .clamp(1., 24.) as usize;
                            (0..count)
                                .map(|k| format!("Index {k}   {}", value(k as f32)))
                                .collect::<Vec<_>>()
                                .join("\n")
                        } else {
                            value(0.)
                        };
                        instant_value(&ctx, rect, label);
                    }
                    if out.response.clicked() {
                        if folded {
                            self.folds.remove(path);
                            ctx.memory_mut(|m| m.surrender_focus(id));
                            self.picker = None;
                        } else {
                            self.keyboard_actions = false;
                            self.selection = Some(s.all.clone());
                            if n.op == "@vector" {
                                self.picker = None;
                                break;
                            }
                            self.picker = Some(Picker {
                                mode: Mode::Actions,
                                range: s.all.clone(),
                                query: String::new(),
                                index: 0,
                                kind,
                                indexed,
                            });
                        }
                    }
                    if n.literal()
                        && self.drag.is_none()
                        && ctx.input(|i| i.pointer.primary_pressed())
                    {
                        let count = path.last() == Some(&1)
                            && root.at(&path[..path.len() - 1]).op == "Repeat";
                        self.drag = Some((s.token.clone(), n.value, count));
                    }
                    break;
                }
            }
            if !hit && out.response.clicked() {
                self.picker = None;
            }
        }
        if let Some((r, start, count)) = self.drag.clone() {
            if self.scrubbing && ctx.input(|i| i.pointer.primary_down()) {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let m = ctx.input(|i| i.modifiers);
                let factor = if m.shift {
                    0.1
                } else if m.command {
                    10.
                } else {
                    1.
                };
                let delta =
                    ctx.input(|i| i.pointer.total_drag_delta().unwrap_or_default().x) * factor;
                let v = if count {
                    (start + delta / 6.).round().clamp(1., 24.)
                } else {
                    (start + delta * 0.02).clamp(-999., 999.)
                };
                let value = format!("{}", (v * 1000.).round() / 1000.);
                if self.raw.get(r.clone()).is_some_and(|s| s != value) {
                    if !self.drag_recorded {
                        self.record();
                        self.drag_recorded = true;
                    }
                    self.raw.replace_range(r.clone(), &value);
                    self.dirty = true;
                    self.picker = None;
                    self.drag = Some((r.start..r.start + value.len(), start, count));
                }
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.scrubbing = false;
                self.drag = None
            }
        }
        self.update(lab);
        if self.raw.is_empty() && self.picker.is_none() {
            ui.label("Primitives");
            ui.horizontal(|ui| {
                for (label, value) in [("○ Circle", "Circle"), ("□ Rect", "Rect")] {
                    if ui.button(label).clicked() {
                        self.change(0..0, value);
                        break;
                    }
                }
            });
        }
        if self.picker.is_none() && !self.raw.is_empty() && !self.error.is_empty() {
            ui.colored_label(GOLD, &self.error);
        }
        if let Some(p) = &self.picker {
            let actions = p.mode == Mode::Actions;
            let anchor = at(if p.mode == Mode::Complete {
                self.caret
            } else {
                p.range.start
            });
            let screen = ctx.content_rect();
            let height = if actions { 152. } else { 230. };
            let y = if anchor.bottom() + height < screen.bottom() {
                anchor.bottom() + 4.
            } else {
                anchor.top() - height
            };
            let pos = egui::pos2(
                anchor.left().min(screen.right() - 245.),
                y.max(screen.top()),
            );
            let popup = egui::Area::new(id.with("actions"))
                .order(egui::Order::Foreground)
                .movable(false)
                .fixed_pos(pos)
                .default_width(228.)
                .fade_in(false)
                .show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(216.);
                        ui.style_mut().spacing.item_spacing.y = 3.;
                        ui.set_max_height(height - 14.);
                        self.ui_picker(ui);
                    });
                });
            if popup.response.clicked_elsewhere() && !out.response.clicked() {
                self.picker = None;
            }
        }
        self.update(lab);
    }
    fn decorations(&self, ui: &Ui) -> Decorations {
        let mut marks = Decorations::default();
        if let Some((text, _)) = &self.parsed {
            for p in &self.folds {
                if let Some(s) = text.spans.get(p)
                    && !marks.folds.iter().any(|r| r.contains(&s.token.start))
                {
                    marks.folds.push(s.token.end..s.all.end);
                }
            }
        }
        // Keep hints even while a replacement name is only partly typed.
        if self.hints && self.raw.is_ascii() {
            let mut calls: Vec<(&str, usize)> = Vec::new();
            let mut pending = false;
            for (i, c) in self.raw.char_indices() {
                if c.is_whitespace() {
                    continue;
                }
                if pending
                    && let Some(&(name, arg)) = calls.last()
                    && self
                        .lib
                        .get(name)
                        .is_some_and(|spec| spec.group == "Visual Lab")
                    && let Some(input) = self.lib[name].inputs.get(arg)
                    && !marks.folds.iter().any(|r| r.contains(&i))
                {
                    let label = format!("{}: ", input.name);
                    let width = ui
                        .painter()
                        .layout_no_wrap(label.clone(), egui::FontId::monospace(12.), QUIET)
                        .size()
                        .x;
                    marks.hints.insert(i, (label, width));
                }
                pending = false;
                match c {
                    '(' => {
                        let name = self.raw[..i]
                            .trim_end()
                            .rsplit(|ch: char| !ch.is_ascii_alphanumeric())
                            .next()
                            .unwrap_or("");
                        calls.push((if name == "vec2" { "@vector" } else { name }, 0usize));
                        pending = true;
                    }
                    ',' => {
                        if let Some((_, arg)) = calls.last_mut() {
                            *arg += 1;
                            pending = true;
                        }
                    }
                    ')' => {
                        calls.pop();
                    }
                    _ => {}
                }
            }
        }
        marks
    }
}
#[derive(Default)]
struct Decorations {
    hints: BTreeMap<usize, (String, f32)>,
    folds: Vec<Span>,
}
fn instant_value(ctx: &egui::Context, rect: egui::Rect, label: String) {
    let paint = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("live value"),
    ));
    let galley = paint.layout_no_wrap(label, egui::FontId::monospace(13.), Color32::WHITE);
    let bounds = ctx.content_rect().shrink(4.);
    let size = galley.size() + vec2(16., 10.);
    let y = if rect.bottom() + size.y + 5. < bounds.bottom() {
        rect.bottom() + 5.
    } else {
        rect.top() - size.y - 5.
    };
    let pos = egui::pos2(
        rect.left().min(bounds.right() - size.x).max(bounds.left()),
        y.max(bounds.top()),
    );
    paint.rect_filled(egui::Rect::from_min_size(pos, size), 4., SURFACE);
    paint.galley(pos + vec2(8., 5.), galley, Color32::WHITE);
}
impl Editor {
    pub fn resume(&mut self) {
        self.dirty = true;
        self.drag = None;
        self.scrubbing = false;
        self.picker = None;
        self.caret = self.caret.min(self.raw.chars().count());
        self.selection = Some(self.caret..self.caret);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walkthrough() {
        let mut lab = Lab::default();
        let original = lab.doc.clone();
        let mut e = Editor::new();
        e.change(0..0, "Circle");
        for (token, mode, name, number) in [
            ("Circle", Mode::Wrap, "Translate", false),
            ("0.0", Mode::Wrap, "sin", true),
            ("0.0", Mode::Replace, "Time", true),
            ("sin", Mode::Wrap, "Multiply", true),
            ("Translate", Mode::Wrap, "Repeat", false),
            ("0.0", Mode::Replace, "Index", true),
            ("Repeat", Mode::Add, "Rect", false),
        ] {
            e.update(&mut lab);
            let (t, _) = e
                .parsed
                .as_ref()
                .unwrap_or_else(|| panic!("{} {}", e.raw, e.error));
            let range = t
                .spans
                .values()
                .find(|s| &e.raw[s.token.clone()] == token)
                .unwrap()
                .all
                .clone();
            let p = Picker {
                mode,
                range,
                query: name.into(),
                kind: if number { Number } else { Shape },
                indexed: true,
                index: 0,
            };
            e.apply(&p, p.choices()[0].1);
        }
        e.update(&mut lab);
        assert!(e.error.is_empty(), "{} {}", e.raw, e.error);
        assert!(e.raw.contains("2.0 * sin(Time)"));
        assert!(e.raw.contains("Index"));
        assert!(e.raw.contains("Rect"));
        assert!(lab.doc == original);
        let last = lab.program.clone();
        e.raw.pop();
        e.dirty = true;
        e.update(&mut lab);
        assert_eq!(lab.program, last);
    }
    #[test]
    fn folds_and_hints_are_only_presentation() {
        let mut lab = Lab::default();
        let mut e = Editor::new();
        e.change(0..0, EXAMPLE);
        e.update(&mut lab);
        assert!(e.error.is_empty(), "{}", e.error);
        let source = e.raw.clone();
        e.hints = true;
        let ctx = egui::Context::default();
        e.folds.insert(vec![0]);
        let _ = ctx.run(default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let marks = e.decorations(ui);
                assert_eq!(marks.folds.len(), 1);
                let layout = Editor::layout(ui, &source, 400., &marks);
                assert_eq!(layout.text().chars().count(), source.chars().count());
            });
        });
        assert_eq!(e.raw, source);
    }
    #[test]
    fn fuzzy_completion_respects_scope() {
        let mut e = Editor::new();
        for (s, index) in [
            ("id", false),
            ("Repeat(Translate(Circle, vec2(0, id", true),
            ("Repeat(Circle, id", false),
        ] {
            e.raw = s.into();
            e.caret = s.len();
            e.completion();
            assert_eq!(
                e.picker
                    .as_ref()
                    .unwrap()
                    .choices()
                    .iter()
                    .any(|(n, _)| *n == "Index"),
                index
            );
        }
        assert!(score("Translate", "tnsl") > score("Translate", "zz"));
    }
}
#[cfg(test)]
impl Editor {
    pub(super) fn source(&self) -> &str {
        &self.raw
    }
}

#[cfg(test)]
#[test]
fn arithmetic_wrap_keeps_only_required_groups() {
    let mut lab = Lab::default();
    for (source, token, op, expected) in [
        ("Time", "Time", "Multiply", "2.0 * Time"),
        ("Time + 1.0", "+", "Multiply", "2.0 * (Time + 1.0)"),
        ("Time * 3.0", "3.0", "Add", "Time * (3.0 + 1.0)"),
        ("Time / 3.0", "3.0", "Multiply", "Time / (2.0 * 3.0)"),
        ("sin(Time)", "sin", "Multiply", "2.0 * sin(Time)"),
    ] {
        let mut editor = Editor::new();
        editor.auto = false;
        editor.change(0..0, &format!("Translate(Circle, vec2({source}, 0))"));
        editor.update(&mut lab);
        editor.caret = editor.raw.find(token).unwrap();
        editor.actions_at_caret();
        let mut picker = editor.picker.take().unwrap();
        picker.mode = Mode::Wrap;
        let template = picker
            .choices()
            .into_iter()
            .find(|(name, _)| *name == op)
            .unwrap()
            .1;
        editor.apply(&picker, template);
        assert_eq!(
            editor.raw,
            format!("Translate(Circle, vec2({expected}, 0))")
        );
    }
}

pub fn evaluate(lib: &Library, n: &Node, t: f32, index: f32) -> f32 {
    if n.literal() {
        return n.value;
    }
    if let Some(body) = &lib[&n.op].body {
        return evaluate(lib, &body.bind(&n.args), t, index);
    }
    let a = |i: usize| evaluate(lib, &n.args[i], t, index);
    match n.op.as_str() {
        "Plus" => a(0) + a(1),
        "Negate" => -a(0),
        "Index" => index,
        "Divide" => {
            if a(1).abs() <= 0.000001 {
                f32::NAN
            } else {
                a(0) / a(1)
            }
        }
        "Minus" => a(0) - a(1),
        "Times" => a(0) * a(1),
        "Wave" => a(0) + a(1) * (t * a(2)).sin(),
        "Time" => t,
        "abs" => a(0).abs(),
        "floor" => a(0).floor(),
        "even" => {
            if (a(0) as i32) % 2 == 0 {
                1.
            } else {
                0.
            }
        }
        "eq" => {
            if (a(0) - a(1)).abs() < 0.0001 {
                1.
            } else {
                0.
            }
        }
        "If" => {
            if a(0) > 0. {
                a(1)
            } else {
                a(2)
            }
        }
        "rand" => {
            let mut x = ((a(0) + 0.5).floor() as i32) as u32;
            x = ((x >> 16) ^ x).wrapping_mul(0x45d9f3b);
            x = ((x >> 16) ^ x).wrapping_mul(0x45d9f3b);
            x = (x >> 16) ^ x;
            (x & 0x00ff_ffff) as f32 / 16_777_216.0
        }
        "max" => a(0).max(a(1)),
        "Sine" => a(0).sin(),
        "Cosine" => a(0).cos(),
        _ => 0.,
    }
}

#[test]
fn rose_matches_the_original_mapping() {
    let lib = vocabulary();
    let (_, root) = syntax::Text::parse(
        VISUALS
            .iter()
            .find(|v| v.name == "Rose")
            .unwrap()
            .source
            .trim(),
        &lib,
        &[],
    )
    .unwrap();
    assert_eq!(root.op, "Color");
    assert_eq!(root.args[1].op, "UnitColor");
    let repeat = &root.args[0];
    assert_eq!(repeat.op, "Repeat");
    assert_eq!(repeat.args[1].value, 7.);
    let rotate = &repeat.args[0];
    assert_eq!(rotate.op, "Rotate");
    let outline = &rotate.args[0];
    assert_eq!(outline.op, "Outline");
    assert_eq!(outline.args[1].value, 1.);
    assert_eq!(outline.args[0].op, "Square");
    assert_eq!(outline.args[0].args[0].value, 1.13);
    for t in [0., std::f32::consts::FRAC_PI_2, 4.5] {
        for i in 0..7 {
            let angle = evaluate(&lib, &rotate.args[1], t, i as f32);
            assert_eq!(angle, i as f32 * 0.1 * t.sin());
        }
    }
}

#[test]
fn unit_color_is_only_offered_in_a_color_slot() {
    let mut editor = Editor::new();
    for invalid in [
        "Color(Rect, Time)",
        "Color(Rect, Circle)",
        "Rotate(Rect, UnitColor)",
    ] {
        assert!(syntax::Text::parse(invalid, &editor.lib, &[]).is_err());
    }
    editor.raw = "Color(Circle, uc".into();
    editor.caret = editor.raw.len();
    editor.completion();
    assert_eq!(
        editor.picker.unwrap().choices(),
        [
            ("UnitColor", "UnitColor"),
            ("Rgba", "Rgba(1.0, 1.0, 1.0, 1.0)"),
        ]
    );
}

#[test]
fn fighter_offsets_match_the_original_unit_vectors() {
    let lib = vocabulary();
    let (_, root) = syntax::Text::parse(
        VISUALS
            .iter()
            .find(|v| v.name == "Fighter")
            .unwrap()
            .source
            .trim(),
        &lib,
        &[],
    )
    .unwrap();
    let repeat = &root.args[0];
    assert_eq!(repeat.args[1].value, 7.);
    let offset = &repeat.args[0].args[1];
    for t in [0., std::f32::consts::FRAC_PI_2, 4.5] {
        for index in 0..7 {
            let i = index as f32;
            for (axis, component) in offset.args.iter().zip([i.cos(), i.sin()]) {
                let actual = evaluate(&lib, axis, t, i) * 0.28;
                let expected = i * 0.04 * t.sin() * component;
                assert!((actual - expected).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn chains_roster_uses_original_visuals() {
    let audit: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/data/audit_2024.json")).unwrap();
    let originals = audit["heroes"].as_array().unwrap();
    let roster = arena::chains::production_roster();
    assert_eq!(roster.heroes.len(), 40);
    for hero in &roster.heroes {
        let original = originals
            .iter()
            .find(|h| h["name"] == hero.name)
            .unwrap_or_else(|| panic!("{} is absent from the 2024 catalog", hero.name));
        let visual = VISUALS[visual_index(&hero.portrait).expect("known portrait")];
        assert_eq!(visual.name, hero.name);
        assert_eq!(original["house"], visual.house);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/visuals")
            .join(original["visual"].as_str().unwrap());
        assert_eq!(
            visual.source,
            std::fs::read_to_string(path).unwrap(),
            "{}",
            hero.name
        );
    }
}

#[test]
fn every_import_compiles_before_and_after_formatting() {
    assert_eq!(VISUALS.len(), 101);
    let mut editor = Editor::new();
    let mut lab = Lab::default();
    let mut max_values = 0usize;
    let mut heaviest = VISUALS[0];
    for &visual in VISUALS {
        let mut original = None;
        for auto in [false, true] {
            editor.auto = auto;
            editor.load(visual);
            editor.update(&mut lab);
            assert!(
                editor.error.is_empty(),
                "{}: {} ({})",
                visual.name,
                editor.error,
                editor.raw
            );
            assert!(lab.program.values.iter().all(|v| v.is_finite()));
            if let Some(before) = original.replace(lab.program.clone()) {
                assert_eq!(before, lab.program, "Formatting changed {}", visual.name);
            }
        }
        if lab.program.values.len() > max_values {
            max_values = lab.program.values.len();
            heaviest = visual;
        }
    }
    // Load the heaviest visual on both sides simultaneously to verify shared uniform & visit budgets.
    let mut both = Lab::default();
    let mut left = Editor::new();
    let mut right = Editor::new();
    both.side = 0;
    left.load(heaviest);
    left.update(&mut both);
    assert!(
        left.error.is_empty(),
        "left {}: {}",
        heaviest.name,
        left.error
    );
    both.side = 1;
    right.load(heaviest);
    right.update(&mut both);
    assert!(
        right.error.is_empty(),
        "right {}: {}",
        heaviest.name,
        right.error
    );
    assert!(
        both.program.values.len() <= expression::SLOTS,
        "exceeded {} slots with {} on both sides",
        expression::SLOTS,
        heaviest.name
    );
}

#[test]
fn every_import_produces_valid_wgsl() {
    use bevy::asset::AssetId;
    use bevy::render::render_resource::DownlevelFlags;
    use bevy::render::settings::WgpuFeatures;
    use bevy::shader::{
        PipelineCacheError, Shader, ShaderCache, ShaderCacheSource, ShaderDefVal, ValidateShader,
    };

    #[allow(clippy::result_large_err)]
    fn accept(_: &(), _: ShaderCacheSource, _: &ValidateShader) -> Result<(), PipelineCacheError> {
        Ok(())
    }

    let reserves = crate::lab::reserve_forms();
    let stub = Shader::from_wgsl(
        "#define_import_path bevy_sprite::mesh2d_vertex_output\nstruct VertexOutput { @location(0) world_position: vec4<f32>, @location(2) uv: vec2<f32> };",
        "stub.wgsl",
    );
    let stub_id = AssetId::from(bevy::asset::uuid::Uuid::from_u128(1));
    let defs = [ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 2)];
    let mut cache = ShaderCache::new(WgpuFeatures::empty(), DownlevelFlags::empty(), accept);
    cache.set_shader(stub_id, stub);

    let mut editor = Editor::new();
    let mut lab = Lab::default();
    for (idx, &visual) in VISUALS.iter().enumerate() {
        editor.load(visual);
        editor.update(&mut lab);
        assert!(editor.error.is_empty(), "{}: {}", visual.name, editor.error);
        let wgsl = include_str!("../spirit.wgsl")
            .replace("// LAB_FUNCTIONS", &lab.program.code)
            .replace("// RESERVE_FUNCTIONS", &reserves);
        let id = AssetId::from(bevy::asset::uuid::Uuid::from_u128(100 + idx as u128));
        cache.set_shader(id, Shader::from_wgsl(wgsl, format!("{}.wgsl", visual.name)));
        cache
            .get(&(), idx, id, &defs)
            .unwrap_or_else(|err| panic!("WGSL failed for {}: {err:?}", visual.name));

        if arena::tier_one::roster()
            .iter()
            .any(|h| h.name == visual.name)
        {
            let battle = include_str!("../spirit.wgsl").replace(
                "// LAB_FUNCTIONS",
                &compile_hero_form(visual, None).unwrap(),
            );
            let bid = AssetId::from(bevy::asset::uuid::Uuid::from_u128(2000 + idx as u128));
            cache.set_shader(
                bid,
                Shader::from_wgsl(battle, format!("battle_{}.wgsl", visual.name)),
            );
            let battle_defs = [defs[0].clone(), ShaderDefVal::from("BATTLE_HERO")];
            cache
                .get(&(), 2000 + idx, bid, &battle_defs)
                .unwrap_or_else(|err| panic!("Battle WGSL failed for {}: {err:?}", visual.name));
        }

        let gallery_wgsl = compile_gallery_wgsl(visual, None)
            .unwrap_or_else(|err| panic!("Gallery WGSL build failed for {}: {err}", visual.name));
        let gid = AssetId::from(bevy::asset::uuid::Uuid::from_u128(1000 + idx as u128));
        cache.set_shader(
            gid,
            Shader::from_wgsl(gallery_wgsl, format!("gallery_{}.wgsl", visual.name)),
        );
        cache
            .get(&(), 1000 + idx, gid, &defs)
            .unwrap_or_else(|err| panic!("Gallery WGSL failed for {}: {err:?}", visual.name));
    }
}

#[test]
fn imported_features_match_2024_semantics() {
    let lib = vocabulary();
    let by_name = |name: &str| VISUALS.iter().find(|v| v.name == name).unwrap();

    // Math: Even, If, eq, floor, rand
    let (_, crusader) = syntax::Text::parse(by_name("Crusader").source.trim(), &lib, &[]).unwrap();
    let rot = &crusader.args[0].args[0].args[0].args[1];
    assert_eq!(evaluate(&lib, rot, 0., 0.), 1.0);
    assert_eq!(evaluate(&lib, rot, 0., 1.), 0.0);
    assert_eq!(evaluate(&lib, rot, 0., 2.), 1.0);

    let (_, hypnotist) =
        syntax::Text::parse(by_name("Hypnotist").source.trim(), &lib, &[]).unwrap();
    let alpha = &hypnotist.args[0].args[0].args[0].args[2];
    assert_eq!(evaluate(&lib, alpha, 0., 0.), 1.0);
    assert_eq!(evaluate(&lib, alpha, 0., 1.), 0.1);
    assert_eq!(evaluate(&lib, alpha, 0., 5.), 0.1);

    // Seeded random: Virus uses distinct seeds for X (Index) and Y (Index + 100),
    // while Scavenger reuses the same per-copy seed across size, thickness and rotation.
    let (_, virus) = syntax::Text::parse(by_name("Virus").source.trim(), &lib, &[]).unwrap();
    let shift = &virus.args[0].args[0];
    let rx = evaluate(&lib, &shift.args[1], 1.2, 3.0);
    let ry = evaluate(&lib, &shift.args[2], 1.2, 3.0);
    assert!(rx.is_finite() && ry.is_finite());
    assert_ne!(
        evaluate(&lib, &Node::call("rand", vec![Node::number(3.0)]), 0., 0.),
        evaluate(&lib, &Node::call("rand", vec![Node::number(103.0)]), 0., 0.),
    );

    // FBM + Gradient + Curves emit the expected 2024 WGSL helpers.
    let mut editor = Editor::new();
    let mut lab = Lab::default();
    for (name, needle) in [
        ("Balista", "linear_gradient("),
        ("Plague_Doctor", "radial_gradient("),
        ("Addict", "fbm_warp_2024("),
        ("Addict", "clip_form("),
        ("Absolver", "fbm_warp_2024("),
        ("Absolver", "clip_form("),
        ("Cursed", "original_curve("),
        ("Hag", "original_curve("),
        ("Syren", "original_curve("),
        ("Harbinger", "radial_gradient("),
        ("Distractor", "paint_rgba("),
    ] {
        editor.load(*by_name(name));
        editor.update(&mut lab);
        assert!(editor.error.is_empty(), "{name}: {}", editor.error);
        assert!(
            lab.program.code.contains(needle),
            "{name} missing {needle} in:\n{}",
            lab.program.code
        );
    }
}

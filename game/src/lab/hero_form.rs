//! Hero catalog and expression lowering shared by the Visual Lab and battle renderer.
use super::*;

// Source colors and stats from the original 2024 hero/house records.
// The owner belongs to the draft, never to the expression copied out of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Visual {
    pub name: &'static str,
    pub house: &'static str,
    pub source: &'static str,
    pub srgb: [u8; 3],
    pub hp: i32,
    pub pwr: i32,
    pub rarity: u8,
}
pub const VISUALS: &[Visual] = include!("../../assets/visuals/catalog.rs");
pub fn visual_index(name: &str) -> Option<usize> {
    VISUALS.iter().position(|v| v.name == name)
}

pub fn visual_linear(srgb: [u8; 3]) -> [f32; 3] {
    let c = bevy::color::Color::srgb_u8(srgb[0], srgb[1], srgb[2]).to_linear();
    [c.red, c.green, c.blue]
}

pub fn compile_hero_form(visual: Visual, source_override: Option<&str>) -> Result<String, String> {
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

pub(super) fn vocabulary() -> Library {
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

pub(super) fn lower(
    n: &Node,
    inside: bool,
    color: [f32; 3],
    unclipped: bool,
) -> Result<Node, String> {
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

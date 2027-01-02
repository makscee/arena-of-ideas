//! Shared plumbing: battle data, icons, colours and portraits.
use bevy_egui::egui::*;
use serde::Deserialize;
use serde_json::{Map, Value};
pub use super::content::{ability_rgb, bright, look_rgb};
use std::collections::BTreeMap;

/// Spot of a node relative to the trigger at (0,0). Y grows downward.
#[derive(Deserialize, Clone, Debug)]
pub struct Node {
    pub ability: String,
    pub level: i64,
    /// -1 is the trigger, otherwise an earlier node.
    pub parent: i32,
    /// Whom it touches, in the words of the rules. Empty in recorded fights.
    #[serde(default)]
    pub whom: String,
    /// The ability above that repeats it.
    #[serde(default)]
    pub every: String,
    #[serde(default)]
    pub side: String,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Unit {
    pub id: String,
    pub side: String,
    pub look: String,
    /// Every hero in a fused unit, the host first.
    #[serde(default)]
    pub looks: Vec<String>,
    /// None for a summoned Treant.
    pub trigger: Option<String>,
    pub nodes: Vec<Node>,
    pub spots: Vec<[i32; 2]>,
}
/// A unit right after an event.
#[derive(Deserialize, Clone, Debug)]
pub struct State {
    pub alive: bool,
    /// 0 is the front.
    pub rank: i32,
    pub p: i64,
    pub hp: i64,
    pub max: i64,
    pub sh: i64,
    pub expose: i64,
    pub plague: i64,
    pub bomb: i64,
    #[serde(default)]
    pub thorns: i64,
    #[serde(default)]
    pub siphoned: i64,
}
/// Common fields are typed. Everything else is in `more` (see EVENTS.md).
#[derive(Deserialize, Clone, Debug)]
pub struct Event {
    pub turn: i32,
    /// Triggers left this turn.
    pub budget: i64,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub cause: Option<usize>,
    #[serde(default)]
    pub a: Option<i64>,
    #[serde(default)]
    pub c: Option<i64>,
    pub after: BTreeMap<String, State>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Battle {
    pub name: String,
    pub budget: i64,
    pub units: Vec<Unit>,
    pub events: Vec<Event>,
}
/// A number as the board shows it. Four digits stay exact, longer ones keep three
/// and are cut, never rounded up: a hit never looks bigger than it is.
pub fn short(v: i64) -> String {
    let n = v.unsigned_abs();
    if n < 10_000 {
        return v.to_string();
    }
    let sign = if v < 0 { "-" } else { "" };
    for (unit, name) in [(1_000_000_000_000_000u64, "Q"), (1_000_000_000_000, "T"), (1_000_000_000, "B"), (1_000_000, "M"), (1_000, "k")] {
        if n >= unit {
            let (whole, part) = (n / unit, n % unit * 10 / unit);
            return if whole >= 100 { format!("{sign}{whole}{name}") } else { format!("{sign}{whole}.{part}{name}") };
        }
    }
    unreachable!()
}
/// Every digit, in groups of three once the board would cut it.
pub fn exact(v: i64) -> String {
    let s = v.unsigned_abs().to_string();
    let mut out = if v < 0 { String::from("-") } else { String::new() };
    for (i, c) in s.chars().enumerate() {
        if v.unsigned_abs() >= 10_000 && i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
impl Unit {
    pub fn looks(&self) -> Vec<String> {
        if self.looks.is_empty() { vec![self.look.clone()] } else { self.looks.clone() }
    }
}
/// Keep the previous save format for wins and losses. A neutral floor is null.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(from = "Option<bool>", into = "Option<bool>")]
pub enum Outcome { Win, Loss, Draw }
impl From<Option<bool>> for Outcome {
    fn from(value: Option<bool>) -> Self {
        match value { Some(true) => Self::Win, Some(false) => Self::Loss, None => Self::Draw }
    }
}
impl From<Outcome> for Option<bool> {
    fn from(value: Outcome) -> Self {
        match value { Outcome::Win => Some(true), Outcome::Loss => Some(false), Outcome::Draw => None }
    }
}
impl From<arena_alchemy::Winner> for Outcome {
    fn from(winner: arena_alchemy::Winner) -> Self {
        use arena_alchemy::Winner;
        match winner {
            Winner::A => Self::Win,
            Winner::Draw if super::content::rules().keep_life_on_draw => Self::Draw,
            _ => Self::Loss,
        }
    }
}
impl Battle {
    pub fn outcome(&self) -> Outcome {
        use arena_alchemy::Winner;
        match self.events.last().and_then(|e| e.more.get("winner")?.as_str()) {
            Some("A") => Winner::A,
            Some("draw") => Winner::Draw,
            _ => Winner::B,
        }.into()
    }
    pub fn unit(&self, id: &str) -> &Unit {
        self.units.iter().find(|u| u.id == id).expect("unit")
    }
}

pub fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub fn fade(c: Color32, alpha: f32) -> Color32 {
    c.gamma_multiply(alpha.clamp(0., 1.))
}

/// One hero's art. A fused unit is drawn as all of its heroes on top of each other.
#[derive(Clone)]
pub struct Layer {
    pub look: String,
    pub alpha: f32,
    pub turn: f32,
    pub size: f32,
}
/// A portrait to draw this frame. Portraits sit under everything egui paints.
pub struct Body {
    pub layers: Vec<Layer>,
    /// 1 faces right, -1 left.
    pub face: f32,
    pub at: Pos2,
    pub radius: f32,
    pub turn: f32,
    pub stretch: Vec2,
    pub depth: f32,
    /// Animates the portrait itself.
    pub clock: f32,
    pub alpha: f32,
    /// 0 whole, 1 burnt away.
    pub dissolve: f32,
    pub flash: f32,
    pub pain: f32,
    pub glow: f32,
    pub buff: f32,
    /// Linear RGB.
    pub ring: [f32; 3],
    pub accent: [f32; 3],
    /// 1 draws the game's own ring and stat badges.
    pub frame: f32,
}
impl Body {
    pub fn new(looks: &[String], at: Pos2, radius: f32, clock: f32) -> Self {
        Self {
            layers: looks.iter().map(|l| Layer { look: l.clone(), alpha: 1., turn: 0., size: 1. }).collect(),
            face: 1.,
            at,
            radius,
            turn: 0.,
            stretch: Vec2::splat(1.),
            depth: 0.,
            clock,
            alpha: 1.,
            dissolve: 0.,
            flash: 0.,
            pain: 0.,
            glow: 0.,
            buff: 0.,
            ring: [1.; 3],
            accent: [1.; 3],
            frame: 0.,
        }
    }
}

pub struct Stage<'a> {
    pub ui: &'a mut Ui,
    pub size: Vec2,
    pub paint: Painter,
    bodies: &'a mut Vec<Body>,
}
impl<'a> Stage<'a> {
    pub fn new(ui: &'a mut Ui, bodies: &'a mut Vec<Body>) -> Self {
        let size = ui.max_rect().size();
        let paint = ui.painter().clone();
        Self {
            ui,
            size,
            paint,
            bodies,
        }
    }
    pub fn body(&mut self, b: Body) {
        self.bodies.push(b);
    }
    /// `key` is a trigger or an ability name from the battle data.
    pub fn icon(&self, trigger: bool, key: &str, at: Pos2, size: f32, c: Color32) {
        let r = Rect::from_center_size(at, Vec2::splat(size));
        self.paint.image(self.picture(trigger, key), r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), c);
    }
    pub fn turned(&self, key: &str, at: Pos2, size: f32, by: f32, c: Color32) {
        let mut m = epaint::Mesh::with_texture(self.picture(false, key));
        m.add_rect_with_uv(Rect::from_center_size(at, Vec2::splat(size)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), c);
        m.rotate(emath::Rot2::from_angle(by), at);
        self.paint.add(Shape::mesh(m));
    }
    fn picture(&self, trigger: bool, key: &str) -> TextureId {
        let id = Id::new(("lab-icon", trigger, key));
        let ctx = self.ui.ctx();
        ctx
            .data(|d| d.get_temp::<TextureHandle>(id))
            .unwrap_or_else(|| {
                let alpha = icon_alpha(trigger, key);
                let px = alpha
                    .iter()
                    .map(|&a| Color32::from_rgba_unmultiplied(255, 255, 255, a))
                    .collect();
                let img = ColorImage::new([128, 128], px);
                let opts = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
                let t = ctx.load_texture(format!("{trigger}{key}"), img, opts);
                ctx.data_mut(|d| d.insert_temp(id, t.clone()));
                t
            })
            .id()
    }
}

/// A plain disc for whatever has no icon yet.
static NO_ICON: &[u8; 128 * 128] = &{
    let mut a = [0u8; 128 * 128];
    let mut i = 0;
    while i < a.len() {
        let (x, y) = ((i % 128) as i32 - 64, (i / 128) as i32 - 64);
        if x * x + y * y < 30 * 30 {
            a[i] = 255;
        }
        i += 1;
    }
    a
};
macro_rules! icons {
    ($trigger:expr, $key:expr, $($name:literal)+) => {
        match format!("{}{}", if $trigger { "t" } else { "a" }, $key).as_str() {
            $($name => include_bytes!(concat!("icons/", $name, ".alpha")),)+
            _ => NO_ICON,
        }
    };
}
fn icon_alpha(trigger: bool, key: &str) -> &'static [u8; 128 * 128] {
    icons!(trigger, key,
        "tstart" "tstrike" "tdealt" "ttaken" "tasummon" "tesummon" "tadeath" "tedeath" "tehurt" "tashield"
        "tadebuff" "tedebuff" "teshield" "tehp" "tahp" "tapower" "ashot" "aricochet" "asplit" "aplague" "abomb" "aexpose"
        "abone" "afatigue" "atreant" "areanimate" "ashield" "aheal" "avitality" "astrength"
        "tanydeath" "tarob" "athorns" "asiphon" "arob" "agrow" "ablessing" "abreak" "acleanse")
}

const FONTS: &[(&str, &[u8])] = &[
    ("type", include_bytes!("../../assets/fonts/SometypeMono-Regular.ttf")),
    ("type_bold", include_bytes!("../../assets/fonts/SometypeMono-Bold.ttf")),
];
pub fn bold() -> FontFamily {
    if arena::ui_fonts::fonts_ready() {
        FontFamily::Name("type_bold".into())
    } else {
        FontFamily::Proportional
    }
}
pub fn install_fonts(ctx: &Context) {
    let ready = ctx.fonts_mut(|f| f.families().contains(&FontFamily::Name("type_bold".into())));
    arena::ui_fonts::set_fonts_ready(ready);
    let key = Id::new("lab-fonts");
    if ready || ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key, true));
    let mut defs = FontDefinitions::default();
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (name, bytes) in FONTS {
        defs.font_data
            .insert((*name).into(), FontData::from_static(bytes).into());
        let mut list = vec![name.to_string()];
        list.extend(fallback.clone());
        defs.families.insert(FontFamily::Name((*name).into()), list);
    }
    ctx.set_fonts(defs);
}

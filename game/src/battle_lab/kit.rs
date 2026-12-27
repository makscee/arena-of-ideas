//! Shared plumbing: battle data, icons, words, colours and portraits.
#![allow(dead_code)]
use bevy_egui::egui::*;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Spot of a node relative to the trigger at (0,0). Y grows downward.
#[derive(Deserialize, Clone, Debug)]
pub struct Node {
    pub ability: String,
    pub level: i64,
    /// -1 is the trigger, otherwise an earlier node.
    pub parent: i32,
    /// U, R, D or L.
    pub dir: String,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Unit {
    pub id: String,
    pub side: String,
    pub look: String,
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
}
/// Common fields are typed. Everything else is in `more` (see EVENTS.md).
#[derive(Deserialize, Clone, Debug)]
pub struct Event {
    pub i: usize,
    pub turn: i32,
    pub round: i32,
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
    /// Units still waiting to act.
    pub queue: Vec<String>,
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
impl Battle {
    pub fn unit(&self, id: &str) -> &Unit {
        self.units.iter().find(|u| u.id == id).expect("unit")
    }
}

pub fn battles() -> Vec<Battle> {
    [
        include_str!("scenes/1-first.json"),
        include_str!("scenes/2-interrupt.json"),
        include_str!("scenes/3-broken.json"),
    ]
    .iter()
    .map(|s| serde_json::from_str(s).expect("battle"))
    .collect()
}

/// The fight the shop session leads to. It is drawn as battle `FIGHT`.
pub const FIGHT: usize = 1;
pub fn fight() -> Battle {
    serde_json::from_str(include_str!("scenes/4-shop.json")).expect("fight")
}

/// Portraits of shop units use this battle number and the unit's shop id.
pub const SHOP: usize = 9;
/// One recorded shop session. See lab/SESSION.md.
#[derive(Deserialize, Clone, Debug)]
pub struct Session {
    pub steps: Vec<Step>,
    /// Shop id to its id in the fight.
    pub same: BTreeMap<String, String>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Step {
    pub i: usize,
    pub kind: String,
    #[serde(default)]
    pub unit: Option<String>,
    /// Key of an ability, or "trigger".
    #[serde(default)]
    pub node: Option<String>,
    /// Which offer it was dragged from.
    #[serde(default)]
    pub offer: Option<usize>,
    /// Its new place in the row, 0 is the front.
    #[serde(default)]
    pub rank: Option<usize>,
    /// The unit it fuses into.
    #[serde(default)]
    pub into: Option<String>,
    #[serde(default)]
    pub trigger: Option<String>,
    /// The ability it is pushed in front of.
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub held: Option<Held>,
    /// Everything right after this step.
    pub state: ShopState,
}
#[derive(Deserialize, Clone, Debug)]
pub struct ShopState {
    pub offers: Vec<Option<ShopUnit>>,
    /// Front unit first.
    pub team: Vec<ShopUnit>,
    pub links: Vec<Link>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct ShopUnit {
    pub id: String,
    pub look: String,
    pub p: i64,
    pub hp: i64,
    pub trigger: String,
    /// What its number starts as: power, hp, shield, damage. None starts at zero.
    pub source: Option<String>,
    /// Triggers it could swap to.
    pub spare: Vec<String>,
    pub nodes: Vec<ShopNode>,
    pub spots: Vec<[i32; 2]>,
    pub open: Vec<Open>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct ShopNode {
    /// Stays the same through fusing and moving.
    pub key: String,
    pub ability: String,
    pub level: i64,
    pub parent: i32,
    pub dir: String,
    /// Whom it touches: us or foe.
    pub side: String,
}
/// A free arrow: an ability could go here.
#[derive(Deserialize, Clone, Debug)]
pub struct Open {
    pub parent: String,
    pub dir: String,
    pub at: [i32; 2],
    pub side: String,
}
/// The rest of the unit while one of its abilities is in the hand.
#[derive(Deserialize, Clone, Debug)]
pub struct Held {
    pub nodes: Vec<ShopNode>,
    pub at: Vec<[i32; 2]>,
    pub spots: Vec<Open>,
}
/// This ability wakes that unit.
#[derive(Deserialize, Clone, Debug)]
pub struct Link {
    pub from: String,
    pub node: String,
    pub to: String,
    pub trigger: String,
    /// Only if someone dies or gets hurt.
    pub maybe: bool,
}
pub fn session() -> Session {
    serde_json::from_str(include_str!("scenes/shop.json")).expect("session")
}

/// The approved short words. `{n}` is the amount, `{c}` the count.
pub fn when(trigger: &str) -> String {
    words("when", trigger)
}
pub fn does(ability: &str, n: i64, c: i64) -> String {
    let s = words("does", ability).replace("{n}", &n.to_string());
    if s.contains("{c}") {
        s.replace("{c}", &c.to_string())
    } else if c > 1 {
        format!("{s} ×{c}")
    } else {
        s
    }
}
fn words(group: &str, key: &str) -> String {
    thread_local!(static W: Value = serde_json::from_str(include_str!("scenes/words.json")).unwrap());
    W.with(|w| w[group][key].as_str().unwrap_or(key).to_string())
}

/// The game's own colour for each family. Triggers are near white.
pub fn ability_rgb(ability: &str) -> [u8; 3] {
    match ability {
        "shot" | "ricochet" | "split" => [0x1e, 0x88, 0xe5],
        "shield" | "reanimate" => [0xf0, 0x62, 0x92],
        "treant" => [0xef, 0x6c, 0x00],
        "expose" => [0xff, 0xd6, 0x00],
        "heal" | "vitality" => [0x2e, 0xd9, 0xc3],
        "bone" | "bomb" => [0x9b, 0x4d, 0xc2],
        "plague" => [0x7d, 0xad, 0x2a],
        "strength" => [0xff, 0x8a, 0x3c],
        _ => [0xf2; 3],
    }
}
pub fn look_rgb(look: &str) -> [u8; 3] {
    match look {
        "Planter" | "Gardener" | "Treant" | "Spore" => [0xef, 0x6c, 0x00],
        "Guardian" | "Protector" | "Victim" => [0xf0, 0x62, 0x92],
        "Balista" | "Caster" | "Wizard" | "Passer" => [0x1e, 0x88, 0xe5],
        "Detective" | "Digger" => [0xff, 0xd6, 0x00],
        "Henchman" => [0x9b, 0x4d, 0xc2],
        "Morbid" => [0x9a, 0x8c, 0xff],
        "Virus" | "Injector" => [0x7d, 0xad, 0x2a],
        "Bat" => [0xba, 0x00, 0x2f],
        _ => [0xea, 0x80, 0xfc],
    }
}
pub fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub fn fade(c: Color32, alpha: f32) -> Color32 {
    c.gamma_multiply(alpha.clamp(0., 1.))
}

/// A portrait to draw this frame. Portraits sit under everything egui paints.
pub struct Body {
    pub battle: usize,
    pub unit: String,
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
    pub fn new(battle: usize, unit: &str, at: Pos2, radius: f32, clock: f32) -> Self {
        Self {
            battle,
            unit: unit.into(),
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
    pub fn bodies_mut(&mut self) -> &mut Vec<Body> {
        self.bodies
    }
    pub fn body(&mut self, b: Body) {
        self.bodies.push(b);
    }
    pub fn text(&self, at: Pos2, size: f32, c: Color32, s: impl ToString) -> Rect {
        self.paint
            .text(at, Align2::CENTER_CENTER, s, FontId::new(size, bold()), c)
    }
    /// `key` is a trigger or an ability name from the battle data.
    pub fn icon(&self, trigger: bool, key: &str, at: Pos2, size: f32, c: Color32) {
        let id = Id::new(("lab-icon", trigger, key));
        let ctx = self.ui.ctx();
        let tex = ctx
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
            });
        self.paint.image(
            tex.id(),
            Rect::from_center_size(at, Vec2::splat(size)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            c,
        );
    }
}

macro_rules! icons {
    ($trigger:expr, $key:expr, $($name:literal)+) => {
        match format!("{}{}", if $trigger { "t" } else { "a" }, $key).as_str() {
            $($name => include_bytes!(concat!("icons/", $name, ".alpha")),)+
            other => panic!("no icon {other}"),
        }
    };
}
fn icon_alpha(trigger: bool, key: &str) -> &'static [u8] {
    icons!(trigger, key,
        "tstart" "tstrike" "tdealt" "ttaken" "tasummon" "tesummon" "tadeath" "tedeath" "tashield"
        "teshield" "tahp" "tapower" "ashot" "aricochet" "asplit" "aplague" "abomb" "aexpose"
        "abone" "atreant" "areanimate" "ashield" "aheal" "avitality" "astrength")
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

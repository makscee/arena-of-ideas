//! Native, fixed-stage drawing primitives shared by the shop and battle.
//! Hit testing and keyboard order come from the same scene as the pixels.
use super::{app::Action, model::*};
use bevy::{prelude::*, text::LineHeight};
use std::collections::HashMap;
mod face;
mod motion;
pub use face::ChainCardFace;
pub(crate) use motion::{Motion, animate};
#[cfg(test)]
mod tests;

pub const DESIGN: Vec2 = Vec2::new(1920., 1080.);
pub const INK: u32 = 0x080a14;
pub const PANEL: u32 = 0x101424;
pub const LINE: u32 = 0x48465a;
pub const TEXT: u32 = 0xf0e5cd;
pub const MUTED: u32 = 0xafaec1;
pub const GOLD: u32 = 0xefc278;
pub const BLUE: u32 = 0x83bde9;
pub const GREEN: u32 = 0x89cda0;
pub const ROSE: u32 = 0xec897b;
pub fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
pub fn ink(id: Id) -> u32 {
    match id.def().family {
        "Cobalt" => 0x81bfee,
        "Crimson" => 0xef8070,
        "Solar" => GOLD,
        "Emerald" => 0x89d7aa,
        _ => 0xd4a0ed,
    }
}

#[derive(Resource)]
pub struct Art {
    sky: Handle<Image>,
    frames: HashMap<&'static str, Handle<Image>>,
    serif: Handle<Font>,
    title: Handle<Font>,
    body: Handle<Font>,
    value: Handle<Font>,
    rule: Handle<Font>,
    images: HashMap<Id, Handle<Image>>,
}
pub fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.insert_resource(Art {
        sky: assets.load("chains/Firmament.png"),
        frames: ["Cobalt", "Crimson", "Emerald", "Solar", "Violet"]
            .into_iter()
            .map(|name| (name, assets.load(format!("chains/Frame{name}.png"))))
            .collect(),
        serif: assets.load("fonts/PTSerif-Bold.ttf"),
        title: assets.load("fonts/UnifrakturCook-Bold.ttf"),
        body: assets.load("fonts/DejaVuSans-Bold.ttf"),
        value: assets.load("chains/Jersey10-Regular.ttf"),
        rule: assets.load("chains/BarlowSemiCondensed-Medium.ttf"),
        images: roster()
            .iter()
            .map(|def| (def.id, assets.load(format!("chains/{:?}.png", def.id))))
            .collect(),
    });
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area(pub f32, pub f32, pub f32, pub f32);
impl Area {
    pub fn center(self) -> Vec2 {
        Vec2::new(self.0 + self.2 / 2., self.1 + self.3 / 2.)
    }
    fn node(self) -> Node {
        Node {
            position_type: PositionType::Absolute,
            left: px(self.0),
            top: px(self.1),
            width: px(self.2),
            height: px(self.3),
            ..default()
        }
    }
    pub fn inset(self, n: f32) -> Self {
        Self(self.0 + n, self.1 + n, self.2 - n * 2., self.3 - n * 2.)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Type {
    Ui,
    Serif,
    Title,
    Value,
    Rule,
}

impl Type {
    fn leading(self) -> LineHeight {
        match self {
            Self::Value => LineHeight::RelativeToFont(1.0),
            Self::Rule => LineHeight::Px(20.),
            _ => LineHeight::RelativeToFont(1.16),
        }
    }
}

impl Art {
    fn font(&self, role: Type, font_size: f32) -> TextFont {
        let (font, weight) = match role {
            Type::Serif => (&self.serif, FontWeight::BOLD),
            Type::Ui => (&self.body, FontWeight::BOLD),
            Type::Title => (&self.title, FontWeight::BOLD),
            Type::Value => (&self.value, FontWeight::NORMAL),
            Type::Rule => (&self.rule, FontWeight::MEDIUM),
        };
        TextFont {
            font: font.clone(),
            font_size,
            weight,
            ..default()
        }
    }
}
#[derive(PartialEq)]
enum Item {
    Fill(u32),
    Frame(Id),
    Plaque(u32, u32, f32),
    Inlay(u32),
    Text(String, f32, u32, bool, Type),
    Rule(Id, u32),
    Portrait(Id),
}
#[derive(Default, PartialEq)]
pub struct Scene {
    faces: Vec<(std::ops::Range<usize>, Area, bool)>,
    lifted: Option<Area>,
    items: Vec<(Area, Item)>,
    pub targets: Vec<(Area, Action)>,
}
impl Scene {
    pub fn fill(&mut self, a: Area, c: u32) {
        self.items.push((a, Item::Fill(c)))
    }
    pub fn border(&mut self, Area(x, y, w, h): Area, n: f32, c: u32) {
        for a in [
            Area(x, y, w, n),
            Area(x, y + h - n, w, n),
            Area(x, y, n, h),
            Area(x + w - n, y, n, h),
        ] {
            self.fill(a, c)
        }
    }
    pub fn text(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        let s = s.into();
        let role = if s.is_ascii() || s.chars().all(|c| c.is_ascii() || "·½×–’".contains(c))
        {
            Type::Serif
        } else {
            Type::Ui
        };
        self.items.push((a, Item::Text(s, size, c, false, role)));
    }
    pub fn center(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, Type::Ui)))
    }
    pub fn title(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, Type::Title)))
    }
    pub fn serif(&mut self, a: Area, name: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(name.into(), size, c, true, Type::Serif)));
    }
    pub fn panel(&mut self, a: Area) {
        self.items.push((a, Item::Plaque(0x0b1020, 0x443d35, 0.82)));
    }
    pub fn diamond(&mut self, x: f32, y: f32, r: f32, c: u32) {
        self.items
            .push((Area(x - r, y - r, 2. * r, 2. * r), Item::Inlay(c)));
    }
    pub fn divider(&mut self, x: f32, y: f32, w: f32) {
        self.fill(Area(x, y, w, 1.5), 0x6b5537);
        self.diamond(x + w * 0.5, y, 5., 0xbd9354);
        self.diamond(x + w * 0.5, y, 2.5, INK);
    }
    pub fn heading(&mut self, x: f32, w: f32, text: &str, c: u32) {
        for dx in [x, x + w * 0.5 + 155.] {
            self.fill(Area(dx, 41., w * 0.5 - 155., 1.5), 0x775e3d);
        }
        for dx in [-138., 138.] {
            self.diamond(x + w * 0.5 + dx, 42., 4., GOLD);
        }
        self.title(Area(x, 3., w, 70.), text, 47., c);
    }
    pub fn rail(&mut self) {
        for x in [882., 1037.] {
            self.fill(Area(x, 22., 1., 952.), 0x453e34);
            for y in [22., 974.] {
                self.diamond(x, y, 3.8, 0xb58a50);
            }
        }
        self.divider(900., 6., 120.);
    }
    pub fn button(&mut self, a: Area, name: &str, action: Action, enabled: bool, primary: bool) {
        let (bg, fg) = match (enabled, primary) {
            (false, _) => (0x090b14, 0x848399),
            (true, true) => (0x422a12, 0xffe1a1),
            _ => (0x11182a, TEXT),
        };
        let rim = match (enabled, primary) {
            (true, true) => 0xc5964e,
            (true, false) => 0x555d77,
            _ => 0x282b3c,
        };
        self.items.push((a, Item::Plaque(bg, rim, 0.95)));
        if primary && enabled {
            self.border(a.inset(4.), 1., 0x8c6335);
        }
        if name
            .chars()
            .any(|c| matches!(c, '↑' | '→' | '↓' | '←' | '⌫'))
        {
            self.center(a, name, 19., fg);
        } else {
            self.serif(a, name, if primary { 21. } else { 19. }, fg);
        }
        if enabled {
            self.targets.push((a, action))
        }
    }
    // Price plates travel with the card, including during the opening deal.
    pub fn price(&mut self, area: Area, cost: u32, affordable: bool) {
        let tag = Area(area.0 + 144., area.1 + 43., 45., 29.);
        self.fill(tag, INK);
        self.border(tag, 1., if affordable { 0x9a753b } else { LINE });
        self.serif(
            tag,
            format!("{cost}g"),
            18.,
            if affordable { GOLD } else { MUTED },
        );
        let (range, face, _) = self.faces.last_mut().expect("price requires a face");
        debug_assert_eq!(area, *face);
        range.end = self.items.len();
    }
    pub fn has(&self, action: Action) -> bool {
        self.targets.iter().any(|t| t.1 == action)
    }
    pub fn hit(&self, p: Vec2) -> Option<Action> {
        self.targets
            .iter()
            .rev()
            .find(|(Area(x, y, w, h), _)| p.x >= *x && p.x < x + w && p.y >= *y && p.y < y + h)
            .map(|t| t.1)
    }
    pub fn highlight(&mut self, hover: Option<Action>, focus: Option<Action>) {
        for (a, c) in [(hover, BLUE), (focus, GOLD)] {
            if let Some((area, _)) = self.targets.iter().find(|t| Some(t.1) == a) {
                if a == hover && self.faces.iter().any(|f| f.1 == *area) {
                    self.lifted = Some(*area);
                } else {
                    self.border(area.inset(-2.), 2., c)
                }
            }
        }
    }
    pub(crate) fn spawn(
        &self,
        commands: &mut Commands,
        art: &Art,
        offset: Vec2,
        motion: &Motion,
    ) -> Entity {
        commands
            .spawn((
                Area(offset.x, offset.y, 1920., 1080.).node(),
                ImageNode::new(art.sky.clone()),
            ))
            .with_children(|root| {
                let mut i = 0;
                for (range, area, active) in &self.faces {
                    for (a, item) in &self.items[i..range.start] {
                        paint(root, *a, item, art);
                    }
                    let lifted = self.lifted == Some(*area);
                    let shadow = if *active || lifted {
                        BoxShadow::new(
                            color(GOLD).with_alpha(if *active { 0.36 } else { 0.22 }),
                            px(0.),
                            px(0.),
                            px(2.),
                            px(11.),
                        )
                    } else {
                        BoxShadow::new(
                            Color::BLACK.with_alpha(0.78),
                            px(1.),
                            px(6.),
                            px(0.),
                            px(10.),
                        )
                    };
                    root.spawn((area.node(), motion.card(*area, lifted), shadow))
                        .with_children(|card| {
                            for (a, item) in &self.items[range.clone()] {
                                paint(card, Area(a.0 - area.0, a.1 - area.1, a.2, a.3), item, art);
                            }
                        });
                    i = range.end;
                }
                for (a, item) in &self.items[i..] {
                    paint(root, *a, item, art);
                }
                motion.spawn(root, art);
            })
            .id()
    }
}
fn paint(root: &mut ChildSpawnerCommands, a: Area, item: &Item, art: &Art) {
    match item {
        Item::Frame(id) => {
            root.spawn((
                a.node(),
                ImageNode::new(art.frames[id.def().family].clone()),
            ));
        }
        Item::Inlay(c) => {
            root.spawn((
                a.node(),
                BackgroundColor(color(*c)),
                UiTransform::from_rotation(Rot2::degrees(45.)),
            ));
        }
        Item::Plaque(bg, rim, alpha) => {
            root.spawn((
                Node {
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(3.)),
                    ..a.node()
                },
                BackgroundColor(color(*bg).with_alpha(*alpha)),
                BorderColor::all(color(*rim)),
            ));
        }
        Item::Fill(c) => {
            root.spawn((a.node(), BackgroundColor(color(*c))));
        }
        Item::Portrait(id) => {
            let mut image = ImageNode::new(art.images[id].clone());
            if a.3 < 114. {
                let crop = 114. - a.3;
                image.rect = Some(Rect::new(0., crop, 388., 248. - crop));
            }
            root.spawn((a.node(), image));
        }
        Item::Rule(id, value) => {
            let font = art.font(Type::Rule, face::rule_size(a, *id));
            root.spawn(Node {
                align_items: AlignItems::Center,
                ..a.node()
            })
            .with_children(|row| {
                row.spawn((
                    Text::default(),
                    Label,
                    font.clone(),
                    face::leading(a),
                    Node {
                        width: percent(100),
                        ..default()
                    },
                ))
                .with_children(|text| {
                    for (part, ink) in face::rule(*id, *value) {
                        text.spawn((
                            TextSpan::new(part),
                            font.clone(),
                            TextColor(color(ink)),
                            face::leading(a),
                        ));
                    }
                });
            });
        }
        Item::Text(s, size, c, center, role) => {
            let align = if *center {
                Justify::Center
            } else {
                Justify::Left
            };
            root.spawn(Node {
                align_items: AlignItems::Center,
                justify_content: if *center {
                    JustifyContent::Center
                } else {
                    JustifyContent::Start
                },
                ..a.node()
            })
            .with_child((
                Text::new(s.clone()),
                Label,
                art.font(*role, *size),
                TextColor(color(*c)),
                TextLayout::new_with_justify(align),
                role.leading(),
            ));
        }
    }
}

pub fn square(right: bool, i: usize) -> Area {
    Area(
        if right { 1052. } else { 34. } + (i % 4) as f32 * 212.,
        104. + (i / 4) as f32 * 298.,
        198.,
        278.,
    )
}
pub fn slot(s: &mut Scene, a: Area, label: &str, entry: bool) {
    let Area(x, y, w, h) = a;
    let c = if entry { 0xc69b59 } else { 0x535973 };
    let rim = if entry { 0x685131 } else { 0x252b42 };
    s.items.push((
        a,
        Item::Plaque(
            if entry { 0x22190f } else { 0x060918 },
            rim,
            if entry { 0.64 } else { 0.33 },
        ),
    ));
    for dx in [0., w - 2.] {
        for dy in [0., h - 2.] {
            s.fill(Area(x + dx * 0.89, y + dy, w - 0.89 * (w - 2.), 2.), c);
            s.fill(Area(x + dx, y + dy * 0.92, 2., h - 0.92 * (h - 2.)), c);
        }
    }
    let p = a.center();
    if label.len() == 2 {
        s.diamond(p.x, p.y - 13., 9., c);
        s.diamond(p.x, p.y - 13., 7., INK);
        s.fill(Area(p.x - 1., p.y - 34., 2., 13.), c);
        s.fill(Area(p.x - 1., p.y - 5., 2., 13.), c);
        s.serif(
            Area(x, p.y + 10., w, 36.),
            label,
            20.,
            if entry { GOLD } else { 0x9093aa },
        );
    } else {
        s.serif(a, label, 20., MUTED);
    }
}
pub fn board(s: &mut Scene, right: bool, b: &Board, active: Option<usize>, round: u8) {
    for (i, c) in b.iter().enumerate() {
        let a = square(right, i);
        if let Some(card) = c {
            ChainCardFace {
                card: *card,
                active: active == Some(i),
                offer: false,
            }
            .draw(s, a)
        } else {
            slot(s, a, &coord(i), i == 4)
        }
    }
    let x = square(right, 0).0;
    if right {
        s.center(Area(x - 19., 518., 20., 44.), "→", 19., GOLD);
    } else {
        s.center(Area(x - 33., 518., 32., 44.), "→", 28., GOLD);
    }
    for (y, at, arrow) in [(69., 3, "↓"), (978., 5, "↑")] {
        let open = round >= at;
        s.center(
            Area(x + 636., y, 198., 32.),
            if open {
                arrow.to_string()
            } else {
                format!("{arrow}   Round {at}")
            },
            17.,
            if open { GOLD } else { MUTED },
        );
    }
}

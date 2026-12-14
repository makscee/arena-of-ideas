//! Native, fixed-stage drawing primitives shared by the shop and battle.
//! Hit testing and keyboard order come from the same scene as the pixels.
use super::{app::Action, model::*};
use bevy::{prelude::*, text::LineHeight};
use std::collections::HashMap;
mod sigil;

pub const DESIGN: Vec2 = Vec2::new(1920., 1080.);
pub const INK: u32 = 0x100f19;
pub const PANEL: u32 = 0x1b1927;
pub const LINE: u32 = 0x454052;
pub const TEXT: u32 = 0xf5f2e9;
pub const MUTED: u32 = 0xb1abc1;
pub const GOLD: u32 = 0xffcf76;
pub const BLUE: u32 = 0x86c8ff;
pub const GREEN: u32 = 0x83efbb;
pub const ROSE: u32 = 0xff9387;
pub fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
pub fn ink(id: Id) -> u32 {
    match id.def().family {
        "Cobalt" => BLUE,
        "Crimson" => ROSE,
        "Solar" => GOLD,
        "Emerald" => GREEN,
        _ => 0xe5a1ff,
    }
}

#[derive(Resource)]
pub struct Art {
    title: Handle<Font>,
    body: Handle<Font>,
    images: HashMap<Id, Handle<Image>>,
}
pub fn setup(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    commands.spawn(Camera2d);
    commands.insert_resource(Art {
        title: assets.load("fonts/UnifrakturCook-Bold.ttf"),
        body: assets.load("fonts/DejaVuSans-Bold.ttf"),
        images: roster()
            .iter()
            .map(|def| (def.id, images.add(sigil::image(def.id))))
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
#[derive(PartialEq)]
enum Item {
    Fill(u32),
    Text(String, f32, u32, bool, bool),
    Portrait(Id),
}
#[derive(Default, PartialEq)]
pub struct Scene {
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
        self.items
            .push((a, Item::Text(s.into(), size, c, false, false)))
    }
    pub fn center(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, false)))
    }
    pub fn title(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, true)))
    }
    pub fn button(&mut self, a: Area, name: &str, action: Action, enabled: bool, primary: bool) {
        let (bg, fg) = match (enabled, primary) {
            (false, _) => (0x161522, 0x928ba3),
            (true, true) => (GOLD, INK),
            _ => (0x292639, TEXT),
        };
        self.fill(a, bg);
        self.border(a, 1., if primary && enabled { GOLD } else { LINE });
        self.center(a, name, 18., fg);
        if enabled {
            self.targets.push((a, action))
        }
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
                self.border(area.inset(-3.), 3., c)
            }
        }
    }
    pub fn spawn(&self, commands: &mut Commands, art: &Art, offset: Vec2) -> Entity {
        commands
            .spawn((
                Area(offset.x, offset.y, 1920., 1080.).node(),
                BackgroundColor(color(0x0d0c14)),
            ))
            .with_children(|root| {
                for (a, item) in &self.items {
                    match item {
                        Item::Fill(c) => {
                            root.spawn((a.node(), BackgroundColor(color(*c))));
                        }
                        Item::Portrait(id) => {
                            root.spawn((a.node(), ImageNode::new(art.images[id].clone())));
                        }
                        Item::Text(s, size, c, center, title) => {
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
                                TextFont {
                                    font: if *title {
                                        art.title.clone()
                                    } else {
                                        art.body.clone()
                                    },
                                    font_size: *size,
                                    weight: FontWeight::BOLD,
                                    ..default()
                                },
                                TextColor(color(*c)),
                                TextLayout::new_with_justify(align),
                                LineHeight::RelativeToFont(1.16),
                            ));
                        }
                    }
                }
            })
            .id()
    }
}

#[derive(Clone, Copy)]
pub struct ChainCardFace {
    pub card: Card,
    pub active: bool,
    pub offer: bool,
}
impl ChainCardFace {
    pub fn draw(self, scene: &mut Scene, area: Area) {
        let Area(x, y, w, _) = area;
        let c = self.card;
        let accent = ink(c.id);
        let head = if self.active { INK } else { accent };
        scene.fill(area, INK);
        scene.border(area, 2., accent);
        if self.active {
            scene.border(area.inset(-4.), 4., GOLD);
            scene.fill(Area(x + 2., y + 2., 194., 42.), GOLD);
        }
        for px in [x - 1., x + 193.] {
            for py in [y - 1., y + 273.] {
                scene.fill(Area(px, py, 6., 6.), TEXT)
            }
        }
        scene.center(
            Area(x + 2., y + 2., 36., 42.),
            c.value.to_string(),
            28.,
            head,
        );
        scene.title(
            Area(x + 36., y + 2., 126., 42.),
            c.id.def().name,
            if c.id.def().name.len() > 9 { 21. } else { 26. },
            if self.active { INK } else { TEXT },
        );
        if !self.offer {
            scene.center(
                Area(x + 160., y + 2., 36., 42.),
                c.dir.arrow(),
                31.,
                if self.active { INK } else { TEXT },
            );
        }
        scene
            .items
            .push((Area(x + 2., y + 44., 194., 124.), Item::Portrait(c.id)));
        scene.fill(Area(x + 2., y + 167., 194., 1.), accent);
        let tier = ["", "I", "II", "III", "IV"][c.id.def().tier as usize];
        let tab = Area(x + 78., y + 157., 42., 21.);
        scene.fill(tab, INK);
        scene.border(tab, 1., accent);
        scene.center(tab, tier, 14., TEXT);
        if let Some(donor) = c.donor {
            let mark = Area(x + 8., y + 50., 76., 24.);
            scene.fill(mark, GOLD);
            scene.center(mark, "FUSED", 15., INK);
            scene.text(
                Area(x + 10., y + 179., w - 20., 46.),
                rule(c.id, c.value),
                16.,
                accent,
            );
            scene.fill(Area(x + 10., y + 226., w - 20., 1.), LINE);
            scene.text(
                Area(x + 10., y + 227., w - 20., 47.),
                rule(donor, c.value),
                16.,
                TEXT,
            );
        } else {
            scene.text(
                Area(x + 10., y + 179., w - 20., 89.),
                if c.id == Id::Bolt {
                    format!("Spend ½ Mana, round up. Deal {} + spent.", c.value)
                } else {
                    rule(c.id, c.value)
                },
                17.,
                TEXT,
            );
        }
    }
}
fn rule(id: Id, v: u32) -> String {
    match id {
        Id::Bolt => format!("½ Mana (round up)\nDeal {v} + spent."),
        Id::Barrier => format!("Spend 3 Mana.\nGain {} Shield.", v * 2),
        Id::Scout => format!("First: Deal {v}.\nGain 1 Mana."),
        Id::Teacher => "Sell: +1 above.".into(),
        Id::Weaver => format!("Aura: +{v} Charge\nper Mana spent."),
        Id::Fork => "Also go straight.".into(),
        _ => id
            .def()
            .rule
            .replace("Value", "value")
            .replace('V', &v.to_string()),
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
    let c = if entry { 0x776044 } else { 0x393548 };
    s.fill(a, if entry { 0x1e1a1e } else { 0x14131e });
    for i in 0..10 {
        for dy in [0., h - 2.] {
            s.fill(Area(x + i as f32 * 20., y + dy, 11., 2.), c)
        }
    }
    for i in 0..14 {
        for dx in [0., w - 2.] {
            s.fill(Area(x + dx, y + i as f32 * 20., 2., 11.), c)
        }
    }
    s.center(a, label, 19., if entry { GOLD } else { 0x878195 });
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

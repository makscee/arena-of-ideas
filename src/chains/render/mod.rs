//! Native, fixed-stage drawing primitives shared by the shop and battle.
//! Hit testing and keyboard order come from the same scene as the pixels.
use super::{app::Action, model::*};
use bevy::{prelude::*, text::LineHeight};
use std::collections::HashMap;
mod face;
pub use face::ChainCardFace;
#[cfg(test)]
mod tests;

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
        "Cobalt" => 0x78bcff,
        "Crimson" => 0xff7769,
        "Solar" => GOLD,
        "Emerald" => 0x73edb0,
        _ => 0xe5a1ff,
    }
}

#[derive(Resource)]
pub struct Art {
    title: Handle<Font>,
    body: Handle<Font>,
    value: Handle<Font>,
    rule: Handle<Font>,
    images: HashMap<Id, Handle<Image>>,
}
pub fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.insert_resource(Art {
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
    Text(String, f32, u32, bool, Type),
    Rule(Id, u32),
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
            .push((a, Item::Text(s.into(), size, c, false, Type::Ui)))
    }
    pub fn center(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, Type::Ui)))
    }
    pub fn title(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, Type::Title)))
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
                            let mut image = ImageNode::new(art.images[id].clone());
                            if a.3 < 124. {
                                let crop = (124. - a.3) * 0.5;
                                image.rect = Some(Rect::new(0., crop, 194., 124. - crop));
                            }
                            root.spawn((a.node(), image));
                        }
                        Item::Rule(id, value) => {
                            let font = art.font(Type::Rule, face::RULE_SIZE);
                            root.spawn(Node {
                                align_items: AlignItems::Center,
                                ..a.node()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    Text::default(),
                                    Label,
                                    font.clone(),
                                    Type::Rule.leading(),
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
                                            Type::Rule.leading(),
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
            })
            .id()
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

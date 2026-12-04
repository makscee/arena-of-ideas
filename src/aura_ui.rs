//! Aura and strike overlays over the tabletop, in the 1920×1080 design space:
//! lane-aura tabs under each stack (two shown, then a `+N auras` cap), the `+N more` chip
//! over a deep stack, aura pop-outs in the middle band with a brass tether to their tab,
//! Team Flank banners that lift and expand, and the strike lance with its flash and chip.
//! Everything reads [`Board`]'s table and effect lists; nothing here changes the fight.

use bevy::prelude::*;

use crate::{
    battle::{AuraScope, Side},
    board::{
        AuraPop, Board, BoardAction, BoardCard, LANCE_SECS, PEEK, PEEK_PREP, POP_SECS,
        SHOWN_BURIED, row_y,
    },
    card_ui::CardFonts,
    hud::Stage,
    layout::{LANE_H, LANE_W, LANES, MID_Y, PREP_LANE_SCALE, YOU_PREP_Y, lane_x},
    presets::{AuraVisual, aura_visual},
    replay::{AuraView, charge_label, side_idx},
    rich_text,
};

const PARCHMENT: Color = Color::srgb(0.93, 0.89, 0.80);
const BRASS: Color = Color::srgb(0.80, 0.67, 0.42);
const BRASS_DIM: Color = Color::srgba(0.80, 0.67, 0.42, 0.45);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.62);
const FAINT: Color = Color::srgba(0.86, 0.80, 0.69, 0.32);
const EMBER: Color = Color::srgb(0.93, 0.48, 0.20);
const INK: Color = Color::srgba(0.075, 0.058, 0.045, 0.99);
const DARK_TEXT: Color = Color::srgb(0.13, 0.09, 0.04);

/// Tabs shown under a stack before the `+N auras` cap; banners per Team Flank.
const SHOWN_TABS: usize = 2;
const SHOWN_BANNERS: usize = 3;
const LANCES: usize = 4;

const TAB_H: f32 = 24.0;
const POP_W: f32 = 214.0;
/// Pop-out tops in the middle band: under the enemy row, over yours.
const POP_TOP: [f32; 2] = [498.0, 438.0];
const POP_H: f32 = 92.0;

/// The tab rows hang under each card: [You, Enemy].
fn tab_top(side: Side, shown_buried: usize) -> f32 {
    row_y(side) + LANE_H * 0.5 + PEEK * shown_buried as f32 + 4.0
}

fn accent(def: Option<AuraVisual>) -> Color {
    def.map_or(BRASS, |d| {
        let a = d.color.accent_linear();
        Color::linear_rgb(a.x, a.y, a.z)
    })
}

fn plain(markup: &str) -> String {
    rich_text::parse(markup).into_iter().map(|r| r.text).collect()
}

/// A tab under a lane: hovering it pops its aura out.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct AuraTab {
    pub side: Side,
    pub lane: usize,
    pub slot: usize,
}

/// The `+N auras` cap chip under a lane: hovering it pops out a summary of hidden auras.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct AuraCap {
    pub side: Side,
    pub lane: usize,
}

/// The `+N more` cap chip over a deep stack: clicking it fans the stack.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct StackMoreChip {
    pub side: Side,
    pub lane: usize,
}

/// A Team Flank banner: hovering it expands it.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct TeamBanner {
    pub side: Side,
    pub slot: usize,
}

struct Label {
    node: Entity,
    text: Entity,
}

struct PopUi {
    root: Entity,
    title: Entity,
    badge: Label,
    charges_row: Entity,
    before: Entity,
    arrow: Entity,
    after: Entity,
    reminder: Entity,
    tether: [Entity; 3],
}

struct LaneUi {
    tabs_row: Entity,
    tabs: [(Entity, Entity, Entity); SHOWN_TABS],
    cap: Label,
    buried: [Label; SHOWN_BURIED],
    more: Label,
    pop: PopUi,
}

struct BannerUi {
    node: Entity,
    glyph: Entity,
    title: Entity,
    charges: Entity,
    body: Entity,
}

struct LanceUi {
    bar: Entity,
    ring: Entity,
    chip: Label,
}

#[derive(Resource)]
pub struct AuraRefs {
    lanes: [[LaneUi; LANES]; 2],
    flank: [(Entity, [BannerUi; SHOWN_BANNERS]); 2],
    lances: [LanceUi; LANCES],
    fan_caption: Label,
}

fn abs(left: f32, top: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        ..default()
    }
}

fn text(s: impl Into<String>, font: TextFont, color: Color) -> impl Bundle {
    (Text::new(s), font, TextColor(color))
}

fn chip(stage: &mut ChildSpawnerCommands, fonts: &CardFonts, size: f32) -> Label {
    let mut t = Entity::PLACEHOLDER;
    let node = stage
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..abs(0.0, 0.0)
            },
            BackgroundColor(INK),
            BorderColor::all(BRASS),
            Visibility::Hidden,
        ))
        .with_children(|c| {
            t = c.spawn(text("", fonts.font(&fonts.serif_bold, size), BRASS)).id();
        })
        .id();
    Label { node, text: t }
}

fn bar(stage: &mut ChildSpawnerCommands) -> Entity {
    stage
        .spawn((abs(0.0, 0.0), BackgroundColor(BRASS), Visibility::Hidden))
        .id()
}

pub fn setup_aura_ui(mut commands: Commands, fonts: Res<CardFonts>, stage: Single<Entity, With<Stage>>) {
    let fonts = fonts.clone();
    let mut lanes: Vec<LaneUi> = Vec::new();
    let mut flank = Vec::new();
    let mut lances = Vec::new();
    let mut fan_caption = None;

    commands.entity(*stage).with_children(|stage| {
        for side in [Side::You, Side::Enemy] {
            for lane in 0..LANES {
                let left = lane_x(lane) - LANE_W * 0.5;
                // Tabs and the cap share one wrapped row tucked strictly within `LANE_W`.
                let mut tabs = [(Entity::PLACEHOLDER, Entity::PLACEHOLDER, Entity::PLACEHOLDER); SHOWN_TABS];
                let mut cap = None;
                let tabs_row = stage
                    .spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        align_items: AlignItems::FlexStart,
                        column_gap: Val::Px(3.0),
                        row_gap: Val::Px(3.0),
                        width: Val::Px(LANE_W),
                        padding: UiRect::horizontal(Val::Px(2.0)),
                        ..abs(left, tab_top(side, 0))
                    })
                    .with_children(|row| {
                        for (slot, tab) in tabs.iter_mut().enumerate() {
                            let (mut glyph, mut label) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
                            let node = row
                                .spawn((
                                    Node {
                                        display: Display::None,
                                        align_items: AlignItems::Center,
                                        height: Val::Px(TAB_H),
                                        column_gap: Val::Px(3.0),
                                        padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
                                        border: UiRect::new(
                                            Val::Px(1.5),
                                            Val::Px(1.5),
                                            Val::Px(0.0),
                                            Val::Px(2.0),
                                        ),
                                        border_radius: BorderRadius::bottom(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(INK),
                                    BorderColor::all(BRASS),
                                    Interaction::None,
                                    AuraTab { side, lane, slot },
                                    Visibility::Hidden,
                                ))
                                .with_children(|t| {
                                    glyph = t.spawn(text("◈", fonts.font(&fonts.symbols, 10.0), BRASS)).id();
                                    label = t
                                        .spawn(text("", fonts.font(&fonts.serif_bold, 11.0), PARCHMENT))
                                        .id();
                                })
                                .id();
                            *tab = (node, glyph, label);
                        }
                        let mut t = Entity::PLACEHOLDER;
                        let node = row
                            .spawn((
                                Node {
                                    display: Display::None,
                                    align_items: AlignItems::Center,
                                    height: Val::Px(TAB_H),
                                    padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::bottom(Val::Px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.06, 0.045, 0.035, 0.88)),
                                BorderColor::all(BRASS_DIM),
                                Interaction::None,
                                AuraCap { side, lane },
                                Visibility::Hidden,
                            ))
                            .with_children(|c| {
                                t = c.spawn(text("", fonts.font(&fonts.serif_bold, 10.5), BRASS)).id();
                            })
                            .id();
                        cap = Some(Label { node, text: t });
                    })
                    .id();

                let buried: [Label; SHOWN_BURIED] =
                    std::array::from_fn(|_| chip(stage, &fonts, 11.5));
                let more = chip(stage, &fonts, 11.5);
                stage.commands_mut().entity(more.node).insert((
                    Button,
                    StackMoreChip { side, lane },
                ));
                let tether = [bar(stage), bar(stage), bar(stage)];

                // The pop-out: name and BLOCKED badge, `before → after` charges, reminder.
                let (mut title, mut charges_row, mut before, mut arrow, mut after, mut reminder) = (
                    Entity::PLACEHOLDER,
                    Entity::PLACEHOLDER,
                    Entity::PLACEHOLDER,
                    Entity::PLACEHOLDER,
                    Entity::PLACEHOLDER,
                    Entity::PLACEHOLDER,
                );
                let mut badge = None;
                let root = stage
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            width: Val::Px(POP_W),
                            min_height: Val::Px(POP_H),
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..abs(lane_x(lane) - POP_W * 0.5, POP_TOP[side_idx(side)])
                        },
                        BackgroundColor(INK),
                        BorderColor::all(BRASS),
                        BoxShadow::new(
                            Color::srgba(0.0, 0.0, 0.0, 0.6),
                            Val::Px(0.0),
                            Val::Px(6.0),
                            Val::Px(0.0),
                            Val::Px(16.0),
                        ),
                        UiTransform::IDENTITY,
                        Visibility::Hidden,
                    ))
                    .with_children(|p| {
                        p.spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            title = row.spawn(text("", fonts.font(&fonts.serif_bold, 15.0), BRASS)).id();
                            let mut bt = Entity::PLACEHOLDER;
                            let node = row
                                .spawn((
                                    Node {
                                        padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        ..default()
                                    },
                                    BackgroundColor(BRASS),
                                    Visibility::Hidden,
                                ))
                                .with_children(|b| {
                                    bt = b
                                        .spawn(text("", fonts.font(&fonts.serif_bold, 12.0), DARK_TEXT))
                                        .id();
                                })
                                .id();
                            badge = Some(Label { node, text: bt });
                        });
                        charges_row = p
                            .spawn(Node {
                                align_items: AlignItems::Baseline,
                                column_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|row| {
                                before = row.spawn(text("", fonts.font(&fonts.serif_regular, 26.0), PARCHMENT)).id();
                                arrow = row.spawn(text("→", fonts.font(&fonts.symbols, 16.0), MUTED)).id();
                                after = row.spawn(text("", fonts.font(&fonts.serif_regular, 26.0), PARCHMENT)).id();
                            })
                            .id();
                        reminder = p
                            .spawn((
                                text("", fonts.font(&fonts.serif_regular, 12.0), MUTED),
                                TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                            ))
                            .id();
                    })
                    .id();

                lanes.push(LaneUi {
                    tabs_row,
                    tabs,
                    cap: cap.unwrap(),
                    buried,
                    more,
                    pop: PopUi {
                        root,
                        title,
                        badge: badge.unwrap(),
                        charges_row,
                        before,
                        arrow,
                        after,
                        reminder,
                        tether,
                    },
                });
            }
        }

        // Team Flank: a column of collapsed banners per side, under its header.
        for side in [Side::You, Side::Enemy] {
            let top = row_y(side) - 157.0 + 36.0;
            let mut banners = Vec::new();
            let mut empty = Entity::PLACEHOLDER;
            stage
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    width: Val::Px(236.0),
                    ..abs(44.0, top)
                })
                .with_children(|col| {
                    empty = col
                        .spawn((
                            Node {
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                align_items: AlignItems::Center,
                                padding: UiRect::horizontal(Val::Px(14.0)),
                                height: Val::Px(38.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.28)),
                            BorderColor::all(Color::srgba(0.80, 0.67, 0.42, 0.22)),
                        ))
                        .with_child(text("No team auras", fonts.font(&fonts.serif_regular, 14.0), FAINT))
                        .id();
                    for slot in 0..SHOWN_BANNERS {
                        let (mut glyph, mut title, mut charges, mut body) = (
                            Entity::PLACEHOLDER,
                            Entity::PLACEHOLDER,
                            Entity::PLACEHOLDER,
                            Entity::PLACEHOLDER,
                        );
                        let node = col
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                                    border: UiRect::new(
                                        Val::Px(4.0),
                                        Val::Px(1.0),
                                        Val::Px(1.0),
                                        Val::Px(1.0),
                                    ),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    display: Display::None,
                                    ..default()
                                },
                                BackgroundColor(INK),
                                BorderColor::all(BRASS),
                                BoxShadow::new(
                                    Color::srgba(0.0, 0.0, 0.0, 0.0),
                                    Val::Px(0.0),
                                    Val::Px(5.0),
                                    Val::Px(0.0),
                                    Val::Px(14.0),
                                ),
                                UiTransform::IDENTITY,
                                Interaction::None,
                                TeamBanner { side, slot },
                            ))
                            .with_children(|b| {
                                b.spawn(Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(7.0),
                                    ..default()
                                })
                                .with_children(|row| {
                                    glyph = row.spawn(text("✦", fonts.font(&fonts.symbols, 13.0), BRASS)).id();
                                    title = row
                                        .spawn((
                                            Node {
                                                flex_grow: 1.0,
                                                ..default()
                                            },
                                            text("", fonts.font(&fonts.serif_bold, 15.0), PARCHMENT),
                                        ))
                                        .id();
                                    charges = row
                                        .spawn(text("", fonts.font(&fonts.serif_regular, 15.0), MUTED))
                                        .id();
                                });
                                body = b
                                    .spawn((
                                        Node {
                                            display: Display::None,
                                            ..default()
                                        },
                                        text("", fonts.font(&fonts.serif_regular, 13.0), MUTED),
                                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                    ))
                                    .id();
                            })
                            .id();
                        banners.push(BannerUi {
                            node,
                            glyph,
                            title,
                            charges,
                            body,
                        });
                    }
                });
            let banners: [BannerUi; SHOWN_BANNERS] = banners.try_into().ok().unwrap();
            flank.push((empty, banners));
        }

        for _ in 0..LANCES {
            let bar = stage
                .spawn((
                    Node {
                        border_radius: BorderRadius::all(Val::Px(3.0)),
                        ..abs(0.0, 0.0)
                    },
                    BackgroundColor(EMBER),
                    BoxShadow::new(EMBER.with_alpha(0.6), Val::Px(0.0), Val::Px(0.0), Val::Px(2.0), Val::Px(10.0)),
                    UiTransform::IDENTITY,
                    Visibility::Hidden,
                ))
                .id();
            let ring = stage
                .spawn((
                    Node {
                        width: Val::Px(84.0),
                        height: Val::Px(84.0),
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::all(Val::Percent(50.0)),
                        ..abs(0.0, 0.0)
                    },
                    BorderColor::all(BRASS),
                    UiTransform::IDENTITY,
                    Visibility::Hidden,
                ))
                .id();
            let chip = chip(stage, &fonts, 20.0);
            lances.push(LanceUi { bar, ring, chip });
        }

        let caption = chip(stage, &fonts, 13.0);
        fan_caption = Some(caption);
    });

    let mut lanes = lanes.into_iter();
    let you: [LaneUi; LANES] = std::array::from_fn(|_| lanes.next().unwrap());
    let enemy: [LaneUi; LANES] = std::array::from_fn(|_| lanes.next().unwrap());
    let mut flank = flank.into_iter();
    let flank = [flank.next().unwrap(), flank.next().unwrap()];
    let mut lances = lances.into_iter();
    commands.insert_resource(AuraRefs {
        lanes: [you, enemy],
        flank,
        lances: std::array::from_fn(|_| lances.next().unwrap()),
        fan_caption: fan_caption.unwrap(),
    });
}

/// What one lane pop-out shows right now: a single aura or the `+N auras` overflow summary.
enum Shown<'a> {
    One {
        view: &'a AuraView,
        pop: Option<&'a AuraPop>,
    },
    Overflow(&'a [AuraView]),
}

fn pop_for<'a>(board: &'a Board, scope: AuraScope, name: &str) -> Option<&'a AuraPop> {
    board.pops.iter().rev().find(|p| p.scope == scope && p.aura == name)
}

type NodeEdit = Box<dyn Fn(&mut Node) + Send + Sync>;

#[derive(Default)]
struct Writes {
    texts: Vec<(Entity, String)>,
    colors: Vec<(Entity, Color)>,
    vis: Vec<(Entity, bool)>,
    nodes: Vec<(Entity, NodeEdit)>,
    borders: Vec<(Entity, Color)>,
    bgs: Vec<(Entity, Color)>,
    tfs: Vec<(Entity, UiTransform)>,
}

impl Writes {
    fn text(&mut self, e: Entity, s: impl Into<String>) {
        self.texts.push((e, s.into()));
    }
    fn show(&mut self, e: Entity, on: bool) {
        self.vis.push((e, on));
    }
    fn place(&mut self, e: Entity, left: f32, top: f32) {
        self.nodes.push((
            e,
            Box::new(move |n: &mut Node| {
                n.left = Val::Px(left);
                n.top = Val::Px(top);
            }),
        ));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_aura_ui(
    board: Res<Board>,
    refs: Res<AuraRefs>,
    cards: Query<&BoardCard>,
    tabs: Query<(&Interaction, &AuraTab)>,
    caps: Query<(&Interaction, &AuraCap)>,
    more_chips: Query<(&Interaction, &StackMoreChip)>,
    banners_q: Query<(&Interaction, &TeamBanner)>,
    mut actions: MessageWriter<BoardAction>,
    mut texts: Query<&mut Text>,
    mut colors: Query<&mut TextColor>,
    mut vis: Query<&mut Visibility>,
    mut nodes: Query<&mut Node>,
    mut borders: Query<&mut BorderColor>,
    mut bgs: Query<&mut BackgroundColor>,
    mut tfs: Query<&mut UiTransform>,
) {
    let mut w = Writes::default();
    let fight = board.in_fight();
    let pure_prep = board.pure_prep();
    let modal = board.modal_open();
    let fanned = board.fanned.is_some();
    let hovered_tab = tabs
        .iter()
        .find(|(i, _)| **i != Interaction::None)
        .map(|(_, t)| *t);
    let hovered_cap = caps
        .iter()
        .find(|(i, _)| **i != Interaction::None)
        .map(|(_, c)| *c);
    let hovered_banner = banners_q
        .iter()
        .find(|(i, _)| **i != Interaction::None)
        .map(|(_, b)| *b);
    for (interaction, chip) in &more_chips {
        if *interaction == Interaction::Pressed && !modal {
            actions.write(BoardAction::Fan(chip.side, chip.lane));
        }
    }

    for side in [Side::You, Side::Enemy] {
        let s = side_idx(side);
        for lane in 0..LANES {
            let ui = &refs.lanes[s][lane];
            let scope = AuraScope::Lane { side, lane };
            let auras: &[AuraView] = if fight { &board.table.lane_auras[s][lane] } else { &[] };

            // Tabs and the cap (hidden while a stack fan is open so nothing cuts across it).
            for (slot, (node, glyph, label)) in ui.tabs.iter().enumerate() {
                let Some(a) = auras.get(slot).filter(|_| !fanned) else {
                    w.show(*node, false);
                    w.nodes.push((*node, Box::new(|n: &mut Node| n.display = Display::None)));
                    continue;
                };
                let def = aura_visual(&a.name);
                let ink = accent(def);
                let dim = if a.spent { 0.35 } else { 1.0 };
                w.show(*node, true);
                w.nodes.push((*node, Box::new(|n: &mut Node| n.display = Display::Flex)));
                w.text(
                    *label,
                    match a.charges {
                        Some(n) => format!("{} ×{n}", a.name.to_uppercase()),
                        None => a.name.to_uppercase(),
                    },
                );
                w.colors.push((*label, PARCHMENT.with_alpha(dim)));
                w.colors.push((*glyph, ink.with_alpha(dim)));
                let lit = pop_for(&board, scope, &a.name).is_some()
                    || hovered_tab.is_some_and(|t| t.side == side && t.lane == lane && t.slot == slot);
                w.borders.push((*node, ink.with_alpha(if lit { 1.0 } else { 0.7 * dim })));
                w.bgs.push((
                    *node,
                    if lit { Color::srgba(0.16, 0.12, 0.08, 0.99) } else { INK.with_alpha(0.99 * dim.max(0.6)) },
                ));
            }
            let extra = auras.len().saturating_sub(SHOWN_TABS);
            let show_cap = extra > 0 && !fanned;
            w.show(ui.cap.node, show_cap);
            w.nodes.push((
                ui.cap.node,
                Box::new(move |n: &mut Node| {
                    n.display = if show_cap { Display::Flex } else { Display::None }
                }),
            ));
            if show_cap {
                let cap_lit = hovered_cap.is_some_and(|c| c.side == side && c.lane == lane);
                w.text(ui.cap.text, format!("+{extra} auras"));
                w.borders.push((ui.cap.node, if cap_lit { BRASS } else { BRASS_DIM }));
                w.bgs.push((
                    ui.cap.node,
                    if cap_lit {
                        Color::srgba(0.16, 0.12, 0.08, 0.99)
                    } else {
                        Color::srgba(0.06, 0.045, 0.035, 0.94)
                    },
                ));
            }

            // Pop-out: explicit hover wins immediately, else the aura a beat just used.
            let from_hover = hovered_tab
                .filter(|t| t.side == side && t.lane == lane)
                .and_then(|t| auras.get(t.slot))
                .map(|v| Shown::One { view: v, pop: None })
                .or_else(|| {
                    hovered_cap
                        .filter(|c| c.side == side && c.lane == lane && auras.len() > SHOWN_TABS)
                        .map(|_| Shown::Overflow(&auras[SHOWN_TABS..]))
                });
            let from_beat = board
                .pops
                .iter()
                .rev()
                .find(|p| p.scope == scope)
                .and_then(|p| {
                    auras
                        .iter()
                        .find(|a| a.name == p.aura)
                        .map(|v| Shown::One { view: v, pop: Some(p) })
                });
            let shown = from_hover.or(from_beat);
            let pop = &ui.pop;
            let on = shown.is_some() && !fanned;

            // Buried (`below`) readable footer strips & `+N below` cap chip (both Prep & Battle).
            let depth = board.lane_stack_len(side, lane);
            let shown_buried = depth.saturating_sub(1).min(SHOWN_BURIED);
            let lane_scale = if pure_prep && side == Side::You {
                PREP_LANE_SCALE
            } else {
                1.0
            };
            let peek = if pure_prep && side == Side::You {
                PEEK_PREP
            } else {
                PEEK
            };
            let base_y = if pure_prep && side == Side::You {
                YOU_PREP_Y
            } else {
                row_y(side)
            };
            let card_bottom = base_y + LANE_H * lane_scale * 0.5;
            let strip_left = lane_x(lane) - LANE_W * lane_scale * 0.5 + 4.0;
            let show_stack_ui = !fanned && !modal && board.inspected.is_none() && (fight || (pure_prep && side == Side::You));

            for b_idx in 0..SHOWN_BURIED {
                let slot_depth = b_idx + 1;
                let label_text = if show_stack_ui && depth > slot_depth {
                    if fight {
                        let stack = board.table.stack(side, lane);
                        let uid = stack[stack.len() - 1 - slot_depth];
                        board.table.units.get(&uid).map(|u| {
                            format!("▼ {} · {}/{}", u.name, u.pwr, u.hp)
                        })
                    } else {
                        let stack = &board.you_lanes[lane];
                        let ent = stack[stack.len() - 1 - slot_depth];
                        cards.get(ent).ok().map(|c| {
                            let n = board.defs[c.def].name;
                            let star = if c.awoken { "★" } else { "" };
                            format!("▼ {star}{n} · {}/{}", c.pwr, c.hp)
                        })
                    }
                } else {
                    None
                };
                let strip = &ui.buried[b_idx];
                w.show(strip.node, label_text.is_some());
                if let Some(txt) = label_text {
                    w.text(strip.text, txt);
                    w.colors.push((strip.text, PARCHMENT));
                    w.borders.push((strip.node, BRASS_DIM));
                    w.bgs.push((strip.node, Color::srgba(0.08, 0.06, 0.045, 0.94)));
                    let strip_top = card_bottom + peek * (b_idx as f32) + 1.0;
                    w.place(strip.node, strip_left, strip_top);
                }
            }

            let hidden = depth.saturating_sub(1 + SHOWN_BURIED);
            let show_more = hidden > 0 && show_stack_ui;
            w.show(ui.more.node, show_more);
            if show_more {
                w.text(ui.more.text, format!("+{hidden} below · fan"));
                let top = card_bottom + peek * SHOWN_BURIED as f32 + 2.0;
                w.place(ui.more.node, strip_left, top);
                let more_lit = more_chips
                    .iter()
                    .any(|(i, c)| c.side == side && c.lane == lane && *i != Interaction::None);
                w.bgs.push((
                    ui.more.node,
                    if more_lit {
                        Color::srgba(0.18, 0.13, 0.08, 0.99)
                    } else {
                        INK
                    },
                ));
            }

            // Place lane aura tabs cleanly below any peeking buried cards.
            let tabs_y = tab_top(side, shown_buried) + if hidden > 0 { 22.0 } else { 0.0 };
            w.place(ui.tabs_row, lane_x(lane) - LANE_W * 0.5, tabs_y);

            w.show(pop.root, on);
            for t in &pop.tether {
                w.show(*t, on);
            }
            let Some(shown) = shown.filter(|_| on) else {
                w.show(pop.badge.node, false);
                continue;
            };
            let pop_top = POP_TOP[s];
            w.place(pop.root, lane_x(lane) - POP_W * 0.5, pop_top);
            let (scale, alpha) = match shown {
                Shown::One { view, pop: beat_pop } => {
                    w.nodes.push((pop.charges_row, Box::new(|n: &mut Node| n.display = Display::Flex)));
                    let def = aura_visual(&view.name);
                    let ink = accent(def);
                    w.borders.push((pop.root, ink));
                    w.text(pop.title, format!("◈ {}", view.name.to_uppercase()));
                    w.colors.push((pop.title, ink));
                    let blocked = beat_pop.and_then(|p| p.blocked);
                    w.show(pop.badge.node, blocked.is_some());
                    if let Some(b) = blocked {
                        w.text(pop.badge.text, format!("BLOCKED {b}"));
                    }
                    let (before, after, spent) = match beat_pop {
                        Some(p) => (p.before.or(p.after), p.after, p.spent),
                        None => (view.charges, view.charges, view.spent),
                    };
                    let changed = before != after;
                    w.text(pop.before, charge_label(before));
                    w.show(pop.arrow, changed);
                    w.show(pop.after, changed);
                    w.text(pop.after, charge_label(after));
                    w.colors.push((pop.before, if changed { MUTED } else { PARCHMENT }));
                    w.colors.push((pop.after, if spent { FAINT } else { PARCHMENT }));
                    w.text(
                        pop.reminder,
                        if spent {
                            "Spent · leaves the lane".to_string()
                        } else {
                            def.map_or(String::new(), |d| plain(d.text))
                        },
                    );
                    beat_pop.map_or((1.0, 1.0), |p| {
                        let age = POP_SECS + 0.6 - p.ttl;
                        let k = (age / 0.16).clamp(0.0, 1.0);
                        (0.86 + 0.14 * k, (p.ttl / 0.3).clamp(0.0, 1.0))
                    })
                }
                Shown::Overflow(rest) => {
                    w.nodes.push((pop.charges_row, Box::new(|n: &mut Node| n.display = Display::None)));
                    w.borders.push((pop.root, BRASS));
                    w.text(pop.title, format!("+{0} MORE AURAS", rest.len()));
                    w.colors.push((pop.title, BRASS));
                    w.show(pop.badge.node, false);
                    let lines: Vec<String> = rest
                        .iter()
                        .map(|a| {
                            let ch = a.charges.map_or(String::new(), |n| format!(" ×{n}"));
                            let note = aura_visual(&a.name)
                                .map(|d| plain(d.text))
                                .unwrap_or_default();
                            format!("• {}{ch} — {note}", a.name.to_uppercase())
                        })
                        .collect();
                    w.text(pop.reminder, lines.join("\n"));
                    (1.0, 1.0)
                }
            };
            w.tfs.push((
                pop.root,
                UiTransform {
                    scale: Vec2::splat(scale),
                    ..UiTransform::IDENTITY
                },
            ));
            w.bgs.push((pop.root, INK.with_alpha(0.99 * alpha)));

            // Brass tether down the lane's right gutter, from the pop-out to its tab.
            let x = lane_x(lane) + LANE_W * 0.5 + 10.0;
            let pop_y = pop_top + POP_H * 0.5;
            let tab_y = tabs_y + TAB_H * 0.5;
            let (y0, y1) = (pop_y.min(tab_y), pop_y.max(tab_y));
            let line = BRASS.with_alpha(alpha);
            let pop_right = lane_x(lane) + POP_W * 0.5;
            let [v, a, b] = pop.tether;
            set_bar(&mut w, v, x - 1.0, y0, 2.0, y1 - y0, line);
            set_bar(&mut w, a, pop_right, pop_y - 1.0, x - pop_right + 1.0, 2.0, line);
            let tab_right = lane_x(lane) + LANE_W * 0.5 - 6.0;
            set_bar(&mut w, b, tab_right, tab_y - 1.0, x - tab_right + 1.0, 2.0, line);
        }

        // Team Flank banners (hidden during Pure Mode Prep so the left panel sits cleanly).
        let (empty, banners) = &refs.flank[s];
        let auras: &[AuraView] = if fight { &board.table.team_auras[s] } else { &[] };
        w.nodes.push((
            *empty,
            Box::new({
                let on = auras.is_empty() && !pure_prep;
                move |n: &mut Node| n.display = if on { Display::Flex } else { Display::None }
            }),
        ));
        let scope = AuraScope::Team { side };
        for (slot, ui) in banners.iter().enumerate() {
            let Some(a) = auras.get(slot) else {
                w.nodes.push((ui.node, Box::new(|n: &mut Node| n.display = Display::None)));
                continue;
            };
            w.nodes.push((ui.node, Box::new(|n: &mut Node| n.display = Display::Flex)));
            let def = aura_visual(&a.name);
            let ink = accent(def);
            let pop = pop_for(&board, scope, &a.name);
            let hover = hovered_banner.is_some_and(|b| b.side == side && b.slot == slot);
            let open = pop.is_some() || hover;
            let dim = if a.spent { 0.4 } else { 1.0 };
            w.text(ui.title, a.name.to_uppercase());
            w.colors.push((ui.title, PARCHMENT.with_alpha(dim)));
            w.colors.push((ui.glyph, ink.with_alpha(dim)));
            let charges = match pop {
                Some(p) if p.before.is_some() && p.before != p.after => {
                    format!("{} → {}", charge_label(p.before), charge_label(p.after))
                }
                _ => charge_label(a.charges),
            };
            w.text(ui.charges, charges);
            w.borders.push((ui.node, ink.with_alpha(if open { 1.0 } else { 0.55 * dim })));
            let mut body = def.map_or(String::new(), |d| plain(d.text));
            if let Some(b) = pop.and_then(|p| p.blocked) {
                body = format!("BLOCKED {b} · {body}");
            }
            if a.spent {
                body = "Ended · leaves the flank".to_string();
            }
            w.text(ui.body, body);
            w.nodes.push((
                ui.body,
                Box::new(move |n: &mut Node| n.display = if open { Display::Flex } else { Display::None }),
            ));
            w.tfs.push((
                ui.node,
                UiTransform {
                    translation: Val2::px(if open { 10.0 } else { 0.0 }, 0.0),
                    ..UiTransform::IDENTITY
                },
            ));
            w.bgs.push((
                ui.node,
                if open { Color::srgba(0.16, 0.12, 0.08, 0.98) } else { INK },
            ));
        }
    }

    // Strike lances, the flash where they land, and the damage chip.
    for (i, ui) in refs.lances.iter().enumerate() {
        let Some(l) = board.lances.get(i).filter(|_| fight && !fanned) else {
            w.show(ui.bar, false);
            w.show(ui.ring, false);
            w.show(ui.chip.node, false);
            continue;
        };
        let k = (l.t / LANCE_SECS).clamp(0.0, 1.0);
        let dir = (l.to - l.from).normalize_or_zero();
        // From the attacker's facing edge to the target's.
        let reach = LANE_H * 0.5 - 6.0;
        let from = l.from + dir * reach;
        let to = l.to - dir * reach;
        let full = (to - from).length().max(1.0);
        let len = full * (k / 0.18).clamp(0.0, 1.0);
        let fade = 1.0 - ((k - 0.45) / 0.55).clamp(0.0, 1.0);
        let thick = 7.0 * (1.0 - 0.5 * k);
        let center = from + dir * len * 0.5;
        let ink = if l.blocked { BRASS } else { EMBER };
        w.show(ui.bar, true);
        w.nodes.push((
            ui.bar,
            Box::new(move |n: &mut Node| {
                n.left = Val::Px(center.x - len * 0.5);
                n.top = Val::Px(center.y - thick * 0.5);
                n.width = Val::Px(len);
                n.height = Val::Px(thick);
            }),
        ));
        w.bgs.push((ui.bar, ink.with_alpha(fade)));
        w.tfs.push((ui.bar, UiTransform::from_rotation(Rot2::radians(dir.y.atan2(dir.x)))));

        // Deflection: a brass ring bursts off a blocked strike; a hit gets a small ember one.
        let ring_k = ((k - 0.12) / 0.88).clamp(0.0, 1.0);
        let size = 84.0;
        w.show(ui.ring, k > 0.12);
        w.place(ui.ring, to.x - size * 0.5, to.y - size * 0.5);
        w.borders.push((ui.ring, ink.with_alpha(1.0 - ring_k)));
        w.tfs.push((
            ui.ring,
            UiTransform {
                scale: Vec2::splat(if l.blocked { 0.5 + 1.1 * ring_k } else { 0.35 + 0.6 * ring_k }),
                ..UiTransform::IDENTITY
            },
        ));

        w.show(ui.chip.node, k > 0.1);
        w.text(
            ui.chip.text,
            if l.face {
                format!("−{} HP", l.damage)
            } else {
                format!("−{}", l.damage)
            },
        );
        w.colors.push((ui.chip.text, ink.with_alpha(fade.max(0.2))));
        w.borders.push((ui.chip.node, ink.with_alpha(fade.max(0.2))));
        let rise = 22.0 * k;
        let side_off = if dir.y > 0.0 { -44.0 } else { 18.0 };
        w.place(ui.chip.node, to.x + 34.0, to.y + side_off - rise);
    }

    // The fan's caption.
    let caption = &refs.fan_caption;
    w.show(caption.node, board.fanned.is_some());
    if let Some((side, lane)) = board.fanned {
        let n = board.lane_stack_len(side, lane);
        let who = if side == Side::You { "YOUR" } else { "ENEMY" };
        w.text(
            caption.text,
            format!("{who} LANE {} · {n} UNITS · ABOVE (TOP) → BELOW · CLICK TO CLOSE", lane + 1),
        );
        w.place(caption.node, 960.0 - 250.0, MID_Y - 150.0);
    }

    // Apply only what changed, so change detection stays quiet.
    for (e, s) in w.texts {
        if let Ok(mut t) = texts.get_mut(e)
            && t.0 != s
        {
            t.0 = s;
        }
    }
    for (e, c) in w.colors {
        if let Ok(mut t) = colors.get_mut(e)
            && t.0 != c
        {
            t.0 = c;
        }
    }
    for (e, on) in w.vis {
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if let Ok(mut v) = vis.get_mut(e)
            && *v != want
        {
            *v = want;
        }
    }
    for (e, f) in w.nodes {
        if let Ok(mut n) = nodes.get_mut(e) {
            let mut next = n.clone();
            f(&mut next);
            if *n != next {
                *n = next;
            }
        }
    }
    for (e, c) in w.borders {
        let want = BorderColor::all(c);
        if let Ok(mut b) = borders.get_mut(e)
            && *b != want
        {
            *b = want;
        }
    }
    for (e, c) in w.bgs {
        if let Ok(mut b) = bgs.get_mut(e)
            && b.0 != c
        {
            b.0 = c;
        }
    }
    for (e, t) in w.tfs {
        if let Ok(mut cur) = tfs.get_mut(e)
            && *cur != t
        {
            *cur = t;
        }
    }
}

fn set_bar(w: &mut Writes, e: Entity, left: f32, top: f32, width: f32, height: f32, color: Color) {
    w.nodes.push((
        e,
        Box::new(move |n: &mut Node| {
            n.left = Val::Px(left);
            n.top = Val::Px(top);
            n.width = Val::Px(width.max(0.0));
            n.height = Val::Px(height.max(0.0));
        }),
    ));
    w.bgs.push((e, color));
}

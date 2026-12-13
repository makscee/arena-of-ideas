//! A journal of reached reveals. Use the recorded actor, even if a swap, trap or
//! destruction has since changed the contents of its slot.
use crate::{
    card_ui::{CardArtEngine, CardFonts},
    grid_cards::GridCatalog,
    grid_combat::{
        BattleFrame, BattleTrace, BeatOrigin, EventTarget, FrameKind, ResolvedEventKind as Event,
        Side,
    },
    grid_tabletop::{
        BRASS, BRASS_DIM, BRASS_HI, COBALT, CRIMSON_LIFE, DARK_INDIGO_SUB, EMERALD, GridButton,
        GridTableState, INK_HAIR, INK_MUTED, IVORY, IVORY_SOFT, PALE_TEXT, POISON_GREEN,
        SHIELD_BLUE, SOLAR, VIOLET, clear_children, color_for_grid_color, spawn_sym_text,
    },
    table::TableCamera,
};
use arena_of_ideas::battle_playback::{StatusEffectKind as Effect, exchange_event, side_name};
use bevy::{
    asset::RenderAssetUsages,
    post_process::dof::{DepthOfField, DepthOfFieldMode},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::FocusPolicy,
};
pub(crate) const LOG_ROWS_PER_PAGE: usize = 5;
const GILT: Color = Color::srgb_u8(244, 205, 118);
const FRAME: Color = Color::srgb_u8(142, 124, 86);

#[derive(Component)]
pub(crate) struct BattleLogModalRoot;
#[derive(Component)]
pub(crate) struct BattleLogBodyRoot;

#[derive(Debug)]
pub(crate) struct BattleLogRowData {
    pub frame_index: usize,
    pub folio_label: String,
    pub is_current: bool,
    pub you: SideLogCell,
    pub opponent: SideLogCell,
}

#[derive(Debug)]
pub(crate) struct SideLogCell {
    kind: FrameKind,
    card: Option<String>,
    title: String,
    is_golden: bool,
    repeat_badge: Option<&'static str>,
    summary: String,
    tint: Color,
    hp_after: i32,
    changes: Vec<(Icon, String)>,
}

pub(crate) fn build_battle_log_rows(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    current: usize,
    reached: usize,
    champion: bool,
) -> Vec<BattleLogRowData> {
    let mut previous = None;
    let mut rows = Vec::new();
    let seen = &trace.frames[..reached.saturating_add(1).min(trace.frames.len())];
    for f in seen {
        // Keep an unfinished reveal when rewinding. Stepping back onto a preview
        // selects that exact snapshot in place of its already-seen commit.
        if f.kind == FrameKind::Preview && f.index != current && f.index + 1 < seen.len() {
            continue;
        }
        let current_preview = f.kind == FrameKind::Commit
            && f.index == current.saturating_add(1)
            && seen
                .get(current)
                .is_some_and(|p| p.kind == FrameKind::Preview);
        if !current_preview {
            let cell = |side| build_side_cell(catalog, f, previous, side, champion);
            rows.push(BattleLogRowData {
                frame_index: f.index,
                is_current: f.index == current,
                folio_label: match f.kind {
                    FrameKind::Start => "Start".into(),
                    FrameKind::FinalPoison => "End".into(),
                    _ => f.pair_number.to_string(),
                },
                you: cell(Side::You),
                opponent: cell(Side::Enemy),
            });
        }
        if f.kind != FrameKind::Preview {
            previous = Some(f);
        }
    }
    rows.reverse();
    rows
}

fn build_side_cell(
    catalog: &GridCatalog,
    f: &BattleFrame,
    previous: Option<&BattleFrame>,
    side: Side,
    champion: bool,
) -> SideLogCell {
    let i = side.idx();
    let v = &f.vitals[i];
    let actor = f.actors[i].as_ref();
    let mut changes = Vec::new();
    if matches!(f.kind, FrameKind::Commit | FrameKind::FinalPoison)
        && let Some(prev) = previous
    {
        let old = &prev.vitals[i];
        if v.hp != old.hp {
            changes.push((Icon::Heart, format!("{:+}", v.hp - old.hp)));
        }
        for kind in Effect::ALL {
            let from = kind.read(old);
            let to = kind.read(v);
            if from.value != to.value {
                let delta = if kind == Effect::Reflect {
                    // Half and Full are modes, not numeric stacks.
                    if to.value == 0 {
                        format!("−{}", from.display_value())
                    } else {
                        format!("+{}", to.display_value())
                    }
                } else {
                    format!("{:+}", to.value - from.value)
                };
                changes.push((Icon::Status(kind), delta));
            }
        }
    }
    let title = match f.kind {
        FrameKind::Start => "All cards face down",
        FrameKind::FinalPoison => "Final Poison",
        _ => actor.map_or("No reveal", |a| {
            catalog.card(&a.card_id).map_or(&a.card_id, |d| &d.name)
        }),
    }
    .to_string();
    let repeat_badge = actor.and(match f.origin {
        BeatOrigin::Echo => Some("↻ Echo"),
        BeatOrigin::Rewind => Some("↻ Re-flip"),
        _ => None,
    });
    let mut tint = PALE_TEXT;
    let summary = match f.kind {
        FrameKind::Start => String::new(),
        FrameKind::Preview => "Pending".into(),
        FrameKind::FinalPoison => {
            tint = POISON_GREEN;
            f.events
                .iter()
                .find_map(|e| match e.kind {
                    Event::PoisonTicked { hp_lost, .. }
                        if e.target == EventTarget::Player(side) =>
                    {
                        Some(format!("Poison dealt {hp_lost} damage"))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| "No Poison damage".into())
        }
        FrameKind::Commit => {
            let mut events = f.events.iter().filter(|e| {
                e.source.side == side && actor.is_some_and(|a| e.source.uid == Some(a.uid))
            });
            let mut outcome = if let Some(first) = events.next() {
                tint = match first.kind {
                    Event::DamageDealt { .. } => CRIMSON_LIFE,
                    Event::ShieldGained { .. }
                    | Event::ShieldStolen { .. }
                    | Event::ShieldSpent { .. }
                    | Event::ShieldStripped { .. }
                    | Event::WardGranted { .. } => SHIELD_BLUE,
                    Event::PoisonApplied { .. }
                    | Event::PoisonTicked { .. }
                    | Event::PoisonCleansed { .. } => POISON_GREEN,
                    Event::Healed { .. } => EMERALD,
                    Event::EchoArmed | Event::EchoQueued { .. } | Event::RewindQueued { .. } => {
                        VIOLET
                    }
                    _ => BRASS_HI,
                };
                let mut line = exchange_event(catalog, first, champion);
                let mut more = 0;
                for e in events {
                    let part = exchange_event(catalog, e, champion);
                    if more == 0 && line.chars().count() + part.chars().count() < 60 {
                        line.push_str(" · ");
                        line.push_str(&part);
                    } else {
                        more += 1;
                    }
                }
                if line.chars().count() > 64 {
                    line = line.chars().take(61).collect();
                    line.push('…');
                }
                if more > 0 {
                    line.push_str(&format!("  +{more} more"));
                }
                line
            } else if actor.is_some() {
                "No effect".into()
            } else {
                String::new()
            };
            // Poison is attributed to the other player, without a card UID.
            // Explain the HP loss on the side that actually took the tick.
            if let Some(loss) = f.events.iter().find_map(|e| match e.kind {
                Event::PoisonTicked { hp_lost, .. } if e.target == EventTarget::Player(side) => {
                    Some(hp_lost)
                }
                _ => None,
            }) && outcome.chars().count() < 48
            {
                if !outcome.is_empty() {
                    outcome.push_str(" · ");
                }
                outcome.push_str(&format!("Poison −{loss} HP"));
            }
            outcome
        }
    };
    SideLogCell {
        kind: f.kind,
        card: actor.map(|a| a.card_id.clone()),
        title,
        is_golden: actor.is_some_and(|a| a.golden),
        repeat_badge,
        summary,
        tint,
        hp_after: v.hp,
        changes,
    }
}

// Small monochrome masks, downsampled by the UI. No emoji/font dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Heart,
    Status(Effect),
}
impl Icon {
    pub(crate) fn color(self) -> Color {
        match self {
            Self::Heart => CRIMSON_LIFE,
            Self::Status(e) => match e {
                Effect::Shield => SHIELD_BLUE,
                Effect::Regeneration => EMERALD,
                Effect::Mana => COBALT,
                Effect::Reflect => BRASS_HI,
                Effect::Poison => POISON_GREEN,
                Effect::Weakness => VIOLET,
            },
        }
    }
    // Normalized coordinates, reflected about the vertical axis.
    fn contains(self, x: f32, y: f32) -> bool {
        let x = x.abs();
        match self {
            Self::Heart => {
                (x - 0.44).powi(2) + (y + 0.32).powi(2) < 0.51 * 0.51
                    || (y >= -0.15 && x < 0.92 - y)
            }
            Self::Status(Effect::Shield) => {
                y > -0.95 + 0.32 * x
                    && x < 0.81
                    && y < 0.94 - 0.6 * x - 0.87 * x.powi(4)
                    && !(x < 0.08 && y.abs() < 0.57)
            }
            Self::Status(Effect::Regeneration) => x.max(y.abs()) < 0.86 && x.min(y.abs()) < 0.29,
            Self::Status(Effect::Mana) => {
                x * x + (y - 0.25).powi(2) < 0.43 || (y < 0. && x < (y + 1.) * 0.63)
            }
            Self::Status(Effect::Weakness) => [0.01, 0.76]
                .iter()
                .any(|offset| (y + 0.61 * x - offset).abs() < 0.21 && x < 0.84),
            Self::Status(Effect::Reflect) => (x + y.abs() - 0.67).abs() < 0.22,
            Self::Status(Effect::Poison) => {
                let skull = x * x + (y + 0.14).powi(2) < 0.66 || (x < 0.48 && y > 0. && y < 0.9);
                let eye = (x - 0.34).powi(2) + y * y < 0.045;
                let teeth = y > 0.58 && (x - 0.18).abs() < 0.07;
                let nose = x < 0.09 && (0.25..0.45).contains(&y);
                skull && !(eye || teeth || nose)
            }
        }
    }
}

pub(crate) struct BattleIcons(Vec<(Icon, Handle<Image>)>);

impl FromWorld for BattleIcons {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(
            std::iter::once(Icon::Heart)
                .chain(Effect::ALL.map(Icon::Status))
                .map(|icon| (icon, images.add(icon.mask())))
                .collect(),
        )
    }
}

impl Icon {
    fn mask(self) -> Image {
        let mut pixels = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64 {
            for x in 0..64 {
                let inside = self.contains((x as f32 - 31.5) / 32., (y as f32 - 31.5) / 32.);
                pixels.extend_from_slice(&[255, 255, 255, if inside { 255 } else { 0 }]);
            }
        }
        Image::new(
            Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    pub(crate) fn spawn(self, p: &mut ChildSpawnerCommands, icons: &BattleIcons, color: Color) {
        let (_, image) = icons
            .0
            .iter()
            .find(|(k, _)| *k == self)
            .expect("registered battle icon");
        p.spawn((
            Node {
                width: px(23),
                height: px(23),
                ..default()
            },
            ImageNode::new(image.clone()).with_color(color),
            Pickable::IGNORE,
        ));
    }
}

pub(crate) fn focus_log(
    mut commands: Commands,
    state: Res<GridTableState>,
    forge: Res<crate::forge_ui::ForgeStudio>,
    camera: Single<(Entity, Has<DepthOfField>), With<TableCamera>>,
) {
    let (entity, blurred) = *camera;
    if state.full_log_open && !forge.open && !blurred {
        commands.entity(entity).insert(DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: 0.5,
            aperture_f_stops: 0.5,
            max_circle_of_confusion_diameter: 6.,
            ..default()
        });
    } else if (!state.full_log_open || forge.open) && blurred {
        commands.entity(entity).remove::<DepthOfField>();
    }
}

fn centered(w: Val, h: f32) -> Node {
    Node {
        width: w,
        height: px(h),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}
pub(crate) fn spawn_battle_log_modal(root: &mut ChildSpawnerCommands) {
    root.spawn((
        Button,
        GridButton::ToggleFullLog,
        FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..centered(percent(100), 1080.)
        },
        BackgroundColor(Color::srgba(0.005, 0.009, 0.04, 0.86)),
        GlobalZIndex(35),
        BattleLogModalRoot,
    ))
    .with_children(|scrim| {
        scrim
            .spawn((
                Node {
                    width: px(1588),
                    padding: UiRect::all(px(5)),
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BorderColor::all(FRAME),
                BackgroundColor(Color::srgb_u8(8, 8, 17)),
                FocusPolicy::Block,
            ))
            .with_children(|outer| {
                outer.spawn((
                    Node {
                        width: percent(100),
                        padding: UiRect::horizontal(px(28)),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::all(px(1.5)),
                        ..default()
                    },
                    BorderColor::all(FRAME),
                    BackgroundGradient::from(RadialGradient::new(
                        UiPosition::TOP,
                        RadialGradientShape::FarthestCorner,
                        vec![
                            ColorStop::new(Color::srgb_u8(29, 32, 55), percent(0)),
                            ColorStop::new(Color::srgb_u8(11, 13, 27), percent(54)),
                            ColorStop::new(Color::srgb_u8(8, 10, 20), percent(100)),
                        ],
                    )),
                    BattleLogBodyRoot,
                ));
            });
    });
}

fn ornament(parent: &mut ChildSpawnerCommands, mirror: bool) {
    parent
        .spawn((
            Node {
                margin: UiRect::horizontal(px(20)),
                ..centered(px(112), 48.)
            },
            UiTransform::from_scale(Vec2::new(if mirror { -1. } else { 1. }, 1.)),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(110),
                    height: px(2),
                    ..default()
                },
                BackgroundColor(BRASS),
            ));
            for n in 0..4 {
                for sign in [-1., 1.] {
                    let size = 7. + n as f32 * 2.;
                    p.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(18. + n as f32 * 20.),
                            top: px(24. + sign * size * 0.66 - size * 0.24),
                            width: px(size * 1.6),
                            height: px(size * 0.48),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        UiTransform::from_rotation(Rot2::degrees(34. * sign)),
                        BackgroundColor(BRASS),
                    ));
                }
            }
        });
}

// PT Serif ships upright. Opposing rotations around a stretch produce a small
// horizontal shear while keeping the baseline level.
fn italic(p: &mut ChildSpawnerCommands, fonts: &CardFonts, label: &str, size: f32, color: Color) {
    p.spawn((
        Node::default(),
        UiTransform {
            rotation: Rot2::degrees(-42.5),
            scale: Vec2::new(1.091, 0.917),
            ..default()
        },
    ))
    .with_children(|n| {
        n.spawn((
            Text::new(label),
            fonts.font(&fonts.serif_regular, size),
            TextColor(color),
            UiTransform::from_rotation(Rot2::degrees(47.5)),
        ));
    });
}

pub(crate) struct LogArt<'a> {
    pub engine: &'a mut CardArtEngine,
    pub images: &'a mut Assets<Image>,
    pub icons: &'a BattleIcons,
}
pub(crate) fn sync_battle_log_modal(
    commands: &mut Commands,
    state: &GridTableState,
    fonts: &CardFonts,
    modal_node: &mut Node,
    body: (Entity, Option<&Children>),
    mut art: LogArt,
) {
    let Some(trace) = state.battle.as_ref().filter(|_| state.full_log_open) else {
        modal_node.display = Display::None;
        return;
    };
    modal_node.display = Display::Flex;
    clear_children(commands, body.1);
    let catalog = &state.run.catalog;
    let rows = build_battle_log_rows(
        catalog,
        trace,
        state.frame_idx,
        state.reached_frame_idx,
        state.is_champion_battle,
    );
    let max = rows.len().saturating_sub(LOG_ROWS_PER_PAGE);
    let offset = state.log_scroll_offset.min(max);
    commands.entity(body.0).with_children(|book| {
        book.spawn(centered(percent(100), 96.))
            .with_children(|top| {
                ornament(top, false);
                top.spawn((
                    Text::new("Battle Log"),
                    fonts.font(&fonts.blackletter, 58.),
                    TextColor(Color::srgb_u8(245, 222, 178)),
                ));
                ornament(top, true);
                top.spawn((
                    Button,
                    GridButton::ToggleFullLog,
                    FocusPolicy::Block,
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(0),
                        ..centered(px(54), 54.)
                    },
                ))
                .with_children(|b| spawn_sym_text(b, "×", fonts, 39., IVORY, false, false));
            });
        book.spawn((
            Node {
                border: UiRect::vertical(px(1.5)),
                ..centered(percent(100), 62.)
            },
            BorderColor::all(BRASS_DIM),
            BackgroundColor(Color::srgba(0.56, 0.57, 0.72, 0.045)),
        ))
        .with_children(|header| {
            for (title, w, size, col) in [
                ("You", 696, 32., IVORY),
                ("Reveal", 124, 22., BRASS),
                (
                    side_name(Side::Enemy, state.is_champion_battle),
                    696,
                    32.,
                    IVORY,
                ),
            ] {
                header
                    .spawn(centered(px(w), 60.))
                    .with_children(|p| spawn_sym_text(p, title, fonts, size, col, false, false));
            }
        });
        if let Some((idx, page)) = state.log_detail
            && idx <= state.reached_frame_idx
            && let Some(f) = trace.frames.get(idx)
        {
            let limit = 7;
            let button = |p: &mut ChildSpawnerCommands, tag: GridButton, s: &str| {
                p.spawn((
                    Button,
                    tag,
                    BackgroundColor(DARK_INDIGO_SUB),
                    centered(px(250), 55.),
                ))
                .with_children(|b| spawn_sym_text(b, s, fonts, 23., BRASS_HI, true, false));
            };
            for e in f.events.iter().skip(page * limit).take(limit) {
                book.spawn(centered(percent(100), 96.))
                    .with_children(|line| {
                        let name = e
                            .source
                            .card_id
                            .as_deref()
                            .and_then(|id| catalog.card(id))
                            .map_or("", |d| d.name.as_str());
                        let source = format!(
                            "{}  {}",
                            side_name(e.source.side, state.is_champion_battle),
                            name
                        );
                        line.spawn(centered(px(440), 90.)).with_children(|n| {
                            spawn_sym_text(n, &source, fonts, 24., BRASS_HI, true, true)
                        });
                        line.spawn(centered(px(960), 90.)).with_children(|n| {
                            spawn_sym_text(
                                n,
                                &exchange_event(catalog, e, state.is_champion_battle),
                                fonts,
                                23.,
                                IVORY,
                                false,
                                true,
                            )
                        });
                    });
            }
            book.spawn(centered(percent(100), 80.)).with_children(|r| {
                button(r, GridButton::LogDetail(None), "Back to log");
                if page > 0 {
                    button(r, GridButton::LogDetail(Some((idx, page - 1))), "Previous");
                }
                if (page + 1) * limit < f.events.len() {
                    button(r, GridButton::LogDetail(Some((idx, page + 1))), "More");
                }
                button(
                    r,
                    GridButton::JumpToBeat(idx),
                    &format!("View reveal {}", f.pair_number),
                );
            });
            return;
        }
        for row in rows.iter().skip(offset).take(LOG_ROWS_PER_PAGE) {
            let active = row.is_current;
            let h = if row.frame_index == 0 { 88. } else { 146. };
            book.spawn((
                Button,
                FocusPolicy::Block,
                if trace.frames[row.frame_index].events.is_empty() {
                    GridButton::JumpToBeat(row.frame_index)
                } else {
                    GridButton::LogDetail(Some((row.frame_index, 0)))
                },
                Node {
                    border: UiRect::bottom(px(1.5)),
                    ..centered(percent(100), h)
                },
                BorderColor::all(INK_HAIR),
                BackgroundColor(if active {
                    Color::srgba(0.78, 0.55, 0.26, 0.072)
                } else {
                    Color::NONE
                }),
            ))
            .with_children(|r| {
                cell(r, fonts, catalog, &row.you, &mut art);
                r.spawn((
                    Button,
                    GridButton::JumpToBeat(row.frame_index),
                    FocusPolicy::Block,
                    centered(px(124), h),
                ))
                .with_children(|folio| {
                    folio.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(1.5),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(BRASS_DIM),
                    ));
                    folio
                        .spawn((
                            Node {
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::MAX,
                                ..centered(px(if row.frame_index == 0 { 76 } else { 52 }), 52.)
                            },
                            BackgroundColor(if active {
                                Color::srgb_u8(49, 39, 29)
                            } else {
                                DARK_INDIGO_SUB
                            }),
                            BorderColor::all(if active { BRASS_HI } else { FRAME }),
                        ))
                        .with_children(|p| {
                            spawn_sym_text(
                                p,
                                &row.folio_label,
                                fonts,
                                if row.frame_index == 0 { 20. } else { 24. },
                                if active { BRASS_HI } else { IVORY },
                                false,
                                false,
                            )
                        });
                });
                cell(r, fonts, catalog, &row.opponent, &mut art);
            });
        }
        book.spawn((
            Node {
                column_gap: px(30),
                border: UiRect::top(px(1.5)),
                ..centered(percent(100), 74.)
            },
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|foot| {
            let arrow =
                |p: &mut ChildSpawnerCommands, action: GridButton, s: &str, enabled: bool| {
                    p.spawn((Button, FocusPolicy::Block, action, centered(px(62), 52.)))
                        .with_children(|b| {
                            spawn_sym_text(
                                b,
                                s,
                                fonts,
                                29.,
                                if enabled { BRASS_HI } else { INK_HAIR },
                                true,
                                false,
                            )
                        });
                };
            arrow(foot, GridButton::LogPageNewer, "↑", offset > 0);
            italic(
                foot,
                fonts,
                "Select a row for details or its number to jump.",
                22.,
                PALE_TEXT,
            );
            arrow(foot, GridButton::LogPageOlder, "↓", offset < max);
        });
    });
}

fn cell(
    p: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    catalog: &GridCatalog,
    c: &SideLogCell,
    art: &mut LogArt,
) {
    let def = c.card.as_deref().and_then(|id| catalog.card(id));
    let start = c.kind == FrameKind::Start;
    p.spawn(Node {
        width: px(696),
        padding: UiRect::horizontal(px(14)),
        align_items: AlignItems::Center,
        column_gap: px(18),
        ..default()
    })
    .with_children(|side| {
        if !start && def.is_some() {
            let edge = def.map_or(INK_HAIR, |d| color_for_grid_color(d.color));
            side.spawn((
                Node {
                    border: UiRect::all(px(2)),
                    padding: UiRect::all(px(if c.is_golden { 3 } else { 0 })),
                    border_radius: BorderRadius::all(px(6)),
                    overflow: Overflow::clip(),
                    ..centered(px(104), 104.)
                },
                BackgroundColor(Color::srgb_u8(6, 8, 17)),
                BorderColor::all(if c.is_golden { GILT } else { edge }),
            ))
            .with_children(|frame| {
                if let Some(def) = def {
                    let portrait = art.engine.portrait_thumbnail(art.images, def);
                    frame.spawn((
                        Node {
                            width: percent(100),
                            height: percent(100),
                            border: UiRect::all(px(if c.is_golden { 2 } else { 0 })),
                            ..default()
                        },
                        BorderColor::all(edge),
                        ImageNode::new(portrait),
                    ));
                } else {
                    spawn_sym_text(frame, "✧", fonts, 39., INK_MUTED, false, false);
                }
            });
        }
        side.spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            flex_basis: px(0),
            min_width: px(0),
            align_items: AlignItems::FlexStart,
            row_gap: px(4),
            ..default()
        })
        .with_children(|rec| {
            rec.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(12),
                ..default()
            })
            .with_children(|who| {
                if c.kind == FrameKind::Commit && c.card.is_none() {
                    italic(who, fonts, "—", 25., INK_MUTED);
                } else if c.card.is_none() {
                    spawn_sym_text(who, &c.title, fonts, 24., PALE_TEXT, false, false);
                } else {
                    who.spawn((
                        Text::new(&c.title),
                        fonts.font(
                            &fonts.blackletter,
                            if c.title.chars().count() > 18 {
                                27.
                            } else {
                                33.
                            },
                        ),
                        TextColor(if c.is_golden { GILT } else { IVORY_SOFT }),
                    ));
                }
                if let Some(tag) = c.repeat_badge {
                    spawn_sym_text(who, tag, fonts, 18., SOLAR, true, false);
                }
            });
            if !c.summary.is_empty() {
                let size = if c.summary.chars().count() > 40 {
                    17.
                } else {
                    20.
                };
                spawn_sym_text(rec, &c.summary, fonts, size, c.tint, false, true);
            }
            if !c.changes.is_empty() {
                rec.spawn(Node {
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|chips| {
                    spawn_sym_text(chips, "Net", fonts, 17., PALE_TEXT, false, false);
                    for &(icon, ref delta) in &c.changes {
                        let col = if icon == Icon::Heart && delta.starts_with('+') {
                            EMERALD
                        } else {
                            icon.color()
                        };
                        chips
                            .spawn((
                                Node {
                                    padding: UiRect::horizontal(px(6)),
                                    column_gap: px(4),
                                    border_radius: BorderRadius::all(px(5)),
                                    ..centered(Val::Auto, 31.)
                                },
                                BackgroundColor(col.with_alpha(0.1)),
                            ))
                            .with_children(|chip| {
                                icon.spawn(chip, art.icons, col);
                                spawn_sym_text(chip, delta, fonts, 21., col, true, false);
                            });
                    }
                });
            }
        });
        side.spawn(Node {
            column_gap: px(6),
            align_self: AlignSelf::FlexStart,
            ..centered(px(74), 40.)
        })
        .with_children(|hp| {
            Icon::Heart.spawn(hp, art.icons, CRIMSON_LIFE);
            spawn_sym_text(hp, &c.hp_after.to_string(), fonts, 26., IVORY, true, false);
        });
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_combat::{GridBoardInput, GridSlotInput, simulate};

    #[test]
    fn battle_log_is_newest_first_and_never_leaks_future_frames() {
        let catalog = GridCatalog::starter();
        let mut you: GridBoardInput = Default::default();
        let mut enemy: GridBoardInput = Default::default();
        you[0] = Some(GridSlotInput::base("pyromancer"));
        you[1] = Some(GridSlotInput::base("sun_idol"));
        enemy[0] = Some(GridSlotInput::base("venom_vial"));
        enemy[1] = Some(GridSlotInput::base("vampire"));

        let trace = simulate(&catalog, &you, &enemy);
        assert!(trace.frames.len() >= 4);

        let reached = 2;
        let rows = build_battle_log_rows(&catalog, &trace, reached, reached, false);
        assert!(!rows.is_empty());
        // Strict bound: no row exceeds reached_frame
        assert!(rows.iter().all(|r| r.frame_index <= reached));
        // Newest-first ordering
        for w in rows.windows(2) {
            assert!(w[0].frame_index > w[1].frame_index);
        }
        // Start row is last
        assert_eq!(rows.last().unwrap().folio_label, "Start");
    }

    #[test]
    fn preview_has_no_future_summary_portrait_or_delta_even_after_rewind() {
        let catalog = GridCatalog::starter();
        let mut you: GridBoardInput = Default::default();
        you[0] = Some(GridSlotInput::golden("pyromancer"));
        let mut enemy: GridBoardInput = Default::default();
        enemy[0] = Some(GridSlotInput::base("sun_idol"));
        enemy[1] = Some(GridSlotInput::base("witch"));
        let mut trace = simulate(&catalog, &you, &enemy);
        let before = build_battle_log_rows(&catalog, &trace, 0, 1, false);
        assert_eq!(before.len(), 2);
        let pending = &before[0];
        assert!(pending.you.is_golden);
        assert_eq!(pending.opponent.card.as_deref(), Some("sun_idol"));
        assert!(pending.you.changes.is_empty() && pending.opponent.changes.is_empty());
        assert_eq!(pending.you.summary, "Pending");
        assert!(before[1].is_current && before[1].opponent.card.is_none());
        trace.frames[2].vitals[1].hp = -999;
        trace.frames[2].events.clear();
        let again = build_battle_log_rows(&catalog, &trace, 1, 1, false);
        assert_eq!(again[0].opponent.hp_after, pending.opponent.hp_after);
        assert_eq!(again[0].you.summary, pending.you.summary);
        assert!(again[0].is_current);
    }

    #[test]
    fn one_sided_repeats_keep_vacancy_and_actual_changes_through_final_poison() {
        let catalog = GridCatalog::starter();
        let mut board: GridBoardInput = Default::default();
        board[0] = Some(GridSlotInput::base("venom_vial"));
        let mut trace = simulate(&catalog, &board, &Default::default());
        for (origin, tag) in [
            (BeatOrigin::Rewind, "↻ Re-flip"),
            (BeatOrigin::Echo, "↻ Echo"),
        ] {
            trace.frames[1].origin = origin;
            let rows = build_battle_log_rows(&catalog, &trace, 1, 1, false);
            assert_eq!(rows[0].you.repeat_badge, Some(tag));
            assert_eq!(rows[0].opponent.title, "No reveal");
            assert!(rows[0].opponent.card.is_none() && rows[0].opponent.repeat_badge.is_none());
            assert!(
                rows[0]
                    .opponent
                    .changes
                    .iter()
                    .any(|(k, _)| *k == Icon::Status(Effect::Poison))
            );
            assert!(rows[0].you.summary.contains("Poison"));
        }
        let last = trace.frames.len() - 1;
        let rows = build_battle_log_rows(&catalog, &trace, last, last, false);
        assert_eq!(rows[0].opponent.title, "Final Poison");
        assert!(rows[0].opponent.summary.contains("damage"));
        assert_eq!(rows[0].you.summary, "No Poison damage");
        assert!(rows[0].you.changes.is_empty());
        assert!(
            rows[0]
                .opponent
                .changes
                .iter()
                .any(|(k, s)| *k == Icon::Heart && s.starts_with('-'))
        );
    }
}

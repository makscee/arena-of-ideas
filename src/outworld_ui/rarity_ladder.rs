//! View 4 — Rarity & True Craft Ladder showcase & `--rarity-ladder-shot <path>` capture
//! (`makscee/games#37`, matching View 4 of `arena-outworld-mockups.html`).

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::LineBreak,
};

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    layout::{DESIGN_H, DESIGN_W},
    outworld::{CardInstance, CardMark, Rarity},
    outworld_ui::{
        BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, CARD_HAND_H, CARD_HAND_W, MUTED_TEXT,
        OBSIDIAN, OutworldCardTextureCache, OutworldSession, PARCHMENT_TEXT, WALNUT_BG,
        rarity_color,
    },
};

/// Spawns a Bevy UI text node that automatically routes Unicode symbols (`★`, `◆`, `◇`, `◈`, `✦`)
/// through `fonts.symbols` (DejaVuSans-Bold) so PT Serif never produces tofu boxes.
fn spawn_ui_text(
    parent: &mut ChildSpawnerCommands,
    s: &str,
    fonts: &CardFonts,
    face: &Handle<Font>,
    size: f32,
    color: Color,
) {
    let is_sym = |c: char| matches!(c, '★' | '☆' | '◆' | '◇' | '◈' | '✦');
    if !s.chars().any(is_sym) {
        parent.spawn((
            Text::new(s.to_string()),
            fonts.font(face, size),
            TextColor(color),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ));
        return;
    }
    let mut segs: Vec<(String, bool)> = Vec::new();
    let mut cur = String::new();
    let mut cur_sym = false;
    for ch in s.chars() {
        let sym = is_sym(ch);
        if !cur.is_empty() && sym != cur_sym {
            segs.push((std::mem::take(&mut cur), cur_sym));
        }
        cur.push(ch);
        cur_sym = sym;
    }
    if !cur.is_empty() {
        segs.push((cur, cur_sym));
    }
    let mut cmd = parent.spawn((
        Text::default(),
        TextLayout::new_with_linebreak(LineBreak::NoWrap),
    ));
    cmd.with_children(|t| {
        for (txt, sym) in segs {
            let f = if sym {
                fonts.font(&fonts.symbols, size * 0.88)
            } else {
                fonts.font(face, size)
            };
            t.spawn((TextSpan::new(txt), f, TextColor(color)));
        }
    });
}

#[derive(Resource, Debug, Clone)]
pub struct RarityLadderShotConfig {
    pub output_path: PathBuf,
}

#[derive(Resource)]
pub struct RarityLadderRunner {
    output_path: PathBuf,
    wait_frames: u32,
    captured: bool,
    exit_countdown: u32,
}

impl RarityLadderRunner {
    pub fn new(output_path: PathBuf) -> Self {
        Self {
            output_path,
            wait_frames: 16,
            captured: false,
            exit_countdown: 18,
        }
    }
}

struct ShowcaseEntry {
    card: CardInstance,
    heading: &'static str,
    stats_line: &'static str,
    finish_line: &'static str,
}

#[allow(clippy::too_many_arguments)]
fn entry(
    id: u64,
    card_id: &str,
    rarity: Rarity,
    is_true: bool,
    mark: Option<CardMark>,
    print_seed: u64,
    heading: &'static str,
    stats_line: &'static str,
    finish_line: &'static str,
) -> ShowcaseEntry {
    ShowcaseEntry {
        card: CardInstance {
            id,
            card_id: card_id.to_string(),
            rarity,
            mark,
            fights_survived: if is_true { 3 } else { 0 },
            is_true,
            print_seed,
            battle_token: None,
        },
        heading,
        stats_line,
        finish_line,
    }
}

/// Builds the full-screen `1920×1080` Rarity & True Craft Ladder view:
/// - Row 1 (`0.84×`): Knight across Common / Rare / Epic / Legendary + `★ Knight` True
/// - Row 2 (`0.84×`): Zero-collision Cobalt Rare, Violet Epic, Crimson Legendary, Print Mark seals & Fusion
/// - Row 3 (`0.55×`): Hand-scale check across all 5 Print Marks (`FRUGAL`, `LEECH`, `STURDY`, `VOLATILE`, `HONED`) + Tiers `I–IV`
pub fn build_rarity_ladder_view(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let row1 = [
        entry(
            1,
            "Knight",
            Rarity::Common,
            false,
            None,
            101,
            "◆ COMMON ◆",
            "1 / 2 · base",
            "weathered matte · dusty dither",
        ),
        entry(
            2,
            "Knight",
            Rarity::Rare,
            false,
            None,
            202,
            "◆ RARE ◆",
            "+1 HP · 1 / 3",
            "crisp dither · silver rim light",
        ),
        entry(
            3,
            "Knight",
            Rarity::Epic,
            false,
            None,
            303,
            "◆ EPIC ◆",
            "+1 / +1 · 2 / 3",
            "fine stipple · velvet violet bloom",
        ),
        entry(
            4,
            "Knight",
            Rarity::Legendary,
            false,
            None,
            404,
            "◆ LEGENDARY ◆",
            "+1 / +1 · SHIELD ×3",
            "clipped god-rays · gold-leaf sheen",
        ),
        entry(
            5,
            "Knight",
            Rarity::Rare,
            true,
            None,
            505,
            "★ TRUE",
            "Rare · 2 / 5 · 1★ cost",
            "revealed after 3 survivals",
        ),
    ];

    let row2 = [
        entry(
            6,
            "Mimic",
            Rarity::Rare,
            false,
            None,
            606,
            "◆ RARE · COBALT ◆",
            "Cobalt · blue pips",
            "+1 HP · 2 / 4",
        ),
        entry(
            7,
            "Necromancer",
            Rarity::Epic,
            false,
            None,
            707,
            "◆ EPIC · VIOLET ◆",
            "Violet · purple pips",
            "+1 / +1 · 3 / 4",
        ),
        entry(
            8,
            "Dual Wielder",
            Rarity::Legendary,
            false,
            None,
            808,
            "◆ LEGENDARY · CRIMSON ◆",
            "Crimson · orange pips",
            "+1 / +1 · Strikes 3 times.",
        ),
        entry(
            9,
            "Vampire",
            Rarity::Rare,
            false,
            Some(CardMark::Leech),
            909,
            "◆ RARE · LEECH ◆",
            "Violet · LEECH seal",
            "+1 Expedition HP on kill",
        ),
        entry(
            10,
            "Lich",
            Rarity::Legendary,
            false,
            Some(CardMark::Frugal),
            1010,
            "◆ FUSION · FRUGAL ◆",
            "Tier III · 5 / 8 · 3/3 Skeleton",
            "Legendary + FRUGAL seal",
        ),
    ];

    let row3_hand = [
        (
            CardInstance {
                id: 11,
                card_id: "Beastmaster".into(),
                rarity: Rarity::Common,
                mark: Some(CardMark::Frugal),
                fights_survived: 0,
                is_true: false,
                print_seed: 1101,
                battle_token: None,
            },
            "II · FRUGAL",
        ),
        (
            CardInstance {
                id: 12,
                card_id: "Vampire".into(),
                rarity: Rarity::Rare,
                mark: Some(CardMark::Leech),
                fights_survived: 0,
                is_true: false,
                print_seed: 1202,
                battle_token: None,
            },
            "III · LEECH",
        ),
        (
            CardInstance {
                id: 13,
                card_id: "Knight".into(),
                rarity: Rarity::Epic,
                mark: Some(CardMark::Sturdy),
                fights_survived: 0,
                is_true: false,
                print_seed: 1303,
                battle_token: None,
            },
            "I · STURDY",
        ),
        (
            CardInstance {
                id: 14,
                card_id: "Archer".into(),
                rarity: Rarity::Rare,
                mark: Some(CardMark::Volatile),
                fights_survived: 0,
                is_true: false,
                print_seed: 1404,
                battle_token: None,
            },
            "I · VOLATILE",
        ),
        (
            CardInstance {
                id: 15,
                card_id: "Dual Wielder".into(),
                rarity: Rarity::Legendary,
                mark: Some(CardMark::Honed),
                fights_survived: 0,
                is_true: false,
                print_seed: 1505,
                battle_token: None,
            },
            "I · HONED",
        ),
        (
            CardInstance {
                id: 16,
                card_id: "Soulwarden".into(),
                rarity: Rarity::Legendary,
                mark: None,
                fights_survived: 0,
                is_true: false,
                print_seed: 1606,
                battle_token: None,
            },
            "IV · FUSION",
        ),
        (
            CardInstance {
                id: 17,
                card_id: "Necromancer".into(),
                rarity: Rarity::Epic,
                mark: None,
                fights_survived: 3,
                is_true: true,
                print_seed: 1707,
                battle_token: None,
            },
            "II · ★ TRUE",
        ),
    ];

    parent
        .spawn((
            Node {
                width: Val::Px(DESIGN_W),
                height: Val::Px(DESIGN_H),
                padding: UiRect::axes(Val::Px(28.0), Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            BackgroundColor(WALNUT_BG),
        ))
        .with_children(|root| {
            // Header
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|hdr| {
                spawn_ui_text(
                    hdr,
                    "Rarity & True Craft Ladder",
                    fonts,
                    &fonts.serif_bold,
                    30.0,
                    PARCHMENT_TEXT,
                );
                spawn_ui_text(
                    hdr,
                    "0.84× board & 0.55× hand · outer frames stay card-color locked · rarity lives in ◆ I ◆ pips & Portrait Forge finish",
                    fonts,
                    &fonts.serif_regular,
                    15.0,
                    MUTED_TEXT,
                );
            });

            // Main 3-column body: Left notes · Center 2×5 0.84× grid · Right Print Marks legend
            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|mid| {
                // Left flank notes
                mid.spawn((
                    Node {
                        width: Val::Px(258.0),
                        padding: UiRect::all(Val::Px(16.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(OBSIDIAN),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|left| {
                    spawn_ui_text(left, "ONE IDEA · FOUR PRINTS", fonts, &fonts.serif_bold, 13.0, BRASS);
                    spawn_ui_text(left, "Same Knight, same Gold frame.", fonts, &fonts.serif_regular, 14.0, PARCHMENT_TEXT);
                    spawn_ui_text(left, "Only ◆ I ◆ pips, stats & portrait", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);
                    spawn_ui_text(left, "finish climb across tiers.", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);

                    left.spawn(Node {
                        height: Val::Px(14.0),
                        ..default()
                    });
                    spawn_ui_text(left, "ZERO COLLISION", fonts, &fonts.serif_bold, 13.0, BRASS);
                    spawn_ui_text(left, "Blue pips on Cobalt, purple on", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);
                    spawn_ui_text(left, "Violet, orange on Crimson & Gold", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);
                    spawn_ui_text(left, "stay crisp via dark keylines.", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);

                    left.spawn(Node {
                        height: Val::Px(14.0),
                        ..default()
                    });
                    spawn_ui_text(left, "STRICT APERTURE CLIP", fonts, &fonts.serif_bold, 13.0, BRASS);
                    spawn_ui_text(left, "Legendary god-rays & bloom stay", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);
                    spawn_ui_text(left, "100% inside the portrait aperture.", fonts, &fonts.serif_regular, 14.0, MUTED_TEXT);
                });

                // Center: Row 1 & Row 2 (each 5 cards at exact 0.84× = 188×264)
                mid.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(14.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|center| {
                    for row in [&row1[..], &row2[..]] {
                        center
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(34.0),
                                align_items: AlignItems::FlexStart,
                                ..default()
                            })
                            .with_children(|r| {
                                for item in row {
                                    r.spawn(Node {
                                        width: Val::Px(CARD_BOARD_W + 20.0),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: Val::Px(4.0),
                                        ..default()
                                    })
                                    .with_children(|col| {
                                        if let Some(tex) = cache.get_or_render_instance(
                                            art,
                                            images,
                                            &session.defs,
                                            &item.card,
                                        ) {
                                            col.spawn((
                                                ImageNode::new(tex),
                                                Node {
                                                    width: Val::Px(CARD_BOARD_W),
                                                    height: Val::Px(CARD_BOARD_H),
                                                    ..default()
                                                },
                                            ));
                                        }
                                        let hd_col = if item.card.is_true {
                                            BRASS
                                        } else {
                                            rarity_color(item.card.rarity)
                                        };
                                        spawn_ui_text(col, item.heading, fonts, &fonts.serif_bold, 13.0, hd_col);
                                        spawn_ui_text(col, item.stats_line, fonts, &fonts.serif_regular, 13.0, PARCHMENT_TEXT);
                                        spawn_ui_text(col, item.finish_line, fonts, &fonts.serif_regular, 11.5, MUTED_TEXT);
                                    });
                                }
                            });
                    }
                });

                // Right flank: Print Marks legend
                mid.spawn((
                    Node {
                        width: Val::Px(266.0),
                        padding: UiRect::all(Val::Px(16.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(OBSIDIAN),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|right| {
                    spawn_ui_text(right, "PRINT MARKS · SEAL STAMPS", fonts, &fonts.serif_bold, 13.0, BRASS);
                    for mark in CardMark::ALL {
                        right
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                ..default()
                            })
                            .with_children(|mk| {
                                spawn_ui_text(
                                    mk,
                                    mark.label(),
                                    fonts,
                                    &fonts.serif_bold,
                                    13.0,
                                    Color::srgb(0.92, 0.87, 0.76),
                                );
                                spawn_ui_text(
                                    mk,
                                    mark.description(),
                                    fonts,
                                    &fonts.serif_regular,
                                    12.0,
                                    MUTED_TEXT,
                                );
                            });
                    }
                    right.spawn(Node {
                        height: Val::Px(8.0),
                        ..default()
                    });
                    spawn_ui_text(
                        right,
                        "DROP ODDS · C / R / E / L",
                        fonts,
                        &fonts.serif_bold,
                        12.5,
                        BRASS,
                    );
                    for (label, rates) in [
                        ("Skirmish", "88% · 10.5% · 1.45% · 0.05%"),
                        ("Shadow", "66% · 26% · 7.7% · 0.3%"),
                        ("Elite", "35% · 46% · 18% · 1.0%"),
                        ("Champion", "10% · 35% · 52% · 3.0%"),
                    ] {
                        right
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(1.0),
                                ..default()
                            })
                            .with_children(|row| {
                                spawn_ui_text(
                                    row,
                                    label,
                                    fonts,
                                    &fonts.serif_bold,
                                    11.5,
                                    PARCHMENT_TEXT,
                                );
                                spawn_ui_text(
                                    row,
                                    rates,
                                    fonts,
                                    &fonts.serif_regular,
                                    11.0,
                                    MUTED_TEXT,
                                );
                            });
                    }
                });
            });

            // Bottom strip: 0.55× Hand scale legibility check (all 5 Print Marks + Tier I–IV + ★ TRUE)
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    border: UiRect::top(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(OBSIDIAN),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|hand_band| {
                spawn_ui_text(
                    hand_band,
                    "0.55× HAND SCALE LEGIBILITY CHECK · TIERS I–IV · ALL 5 PRINT MARKS · ★ TRUE",
                    fonts,
                    &fonts.serif_bold,
                    12.5,
                    BRASS,
                );
                hand_band
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(24.0),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    })
                    .with_children(|strip| {
                        for (card, cap) in &row3_hand {
                            strip
                                .spawn(Node {
                                    width: Val::Px(CARD_HAND_W),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    row_gap: Val::Px(4.0),
                                    ..default()
                                })
                                .with_children(|slot| {
                                    if let Some(tex) = cache.get_or_render_instance(
                                        art,
                                        images,
                                        &session.defs,
                                        card,
                                    ) {
                                        slot.spawn((
                                            ImageNode::new(tex),
                                            Node {
                                                width: Val::Px(CARD_HAND_W),
                                                height: Val::Px(CARD_HAND_H),
                                                ..default()
                                            },
                                        ));
                                    }
                                    spawn_ui_text(
                                        slot,
                                        cap,
                                        fonts,
                                        &fonts.serif_bold,
                                        11.5,
                                        if card.is_true {
                                            BRASS
                                        } else {
                                            rarity_color(card.rarity)
                                        },
                                    );
                                });
                        }
                    });
            });
        });
}

pub fn drive_rarity_ladder_shot(
    mut commands: Commands,
    mut runner: ResMut<RarityLadderRunner>,
    mut exit: MessageWriter<AppExit>,
) {
    if !runner.captured {
        if runner.wait_frames > 0 {
            runner.wait_frames -= 1;
            return;
        }
        if let Some(parent) = runner.output_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        let path = runner.output_path.clone();
        eprintln!("rarity_ladder_shot_ok: {}", path.display());
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
        runner.captured = true;
        return;
    }
    if runner.exit_countdown > 0 {
        runner.exit_countdown -= 1;
    } else {
        exit.write(AppExit::Success);
    }
}

//! Bottom-up Slay-the-Spire fogged map in the top half of the 3D walnut table (`src/tabletop/map_ui.rs`).
//!
//! - Shows only a **3-depth horizon** (`D+1` bright & selectable closest to your live 5-lane board,
//!   `D+2` dimmed, `D+3` softly fogged; everything beyond hidden).
//! - Hovering any visible node inspects its difficulty, archetype, enemy HP, and bonus reward in
//!   the quiet right-flank archival card — **zero enemy unit spoilers**.
//! - Clicking a reachable node selects & commits immediately.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::{
    card_ui::CardFonts,
    cards::CardColor,
    outworld::{
        ExpeditionState, ExtractionSummary, MAX_DEPTH, MapNode, NodeBonus, NodeId, NodeKind,
        WipeSummary, depth_tier_budget, encounter_enemy_hp,
    },
};

use super::{TabletopActionButton, TabletopButton};

#[derive(Component)]
pub struct MapNodeHoverTarget(pub NodeId);

const ROW_YS: [f32; 3] = [338.0, 234.0, 134.0]; // bottom-up: D+1 closest to player board -> D+3 in fog!

const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const BRASS: Color = Color::srgb(0.86, 0.72, 0.44);
const BRASS_HI: Color = Color::srgb(0.97, 0.85, 0.56);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.70);

fn color_accent(c: CardColor, alpha: f32) -> Color {
    let (r, g, b) = match c {
        CardColor::Solar => (0.90, 0.74, 0.34),
        CardColor::Crimson => (0.86, 0.30, 0.26),
        CardColor::Cobalt => (0.34, 0.58, 0.90),
        CardColor::Emerald => (0.32, 0.74, 0.46),
        CardColor::Violet => (0.68, 0.42, 0.86),
    };
    Color::srgba(r, g, b, alpha)
}

fn node_accent(kind: &NodeKind, alpha: f32) -> Color {
    match kind {
        NodeKind::Skirmish { color, .. } => color_accent(*color, alpha),
        NodeKind::Elite { color, .. } => color_accent(*color, alpha),
        NodeKind::Shadow { .. } => Color::srgba(0.64, 0.52, 0.84, alpha),
        NodeKind::Exit => Color::srgba(0.95, 0.80, 0.42, alpha),
        NodeKind::Champion { .. } => Color::srgba(0.96, 0.44, 0.28, alpha),
        NodeKind::Shrine { .. } => Color::srgba(0.42, 0.82, 0.54, alpha),
    }
}

fn row_xs(count: usize) -> Vec<f32> {
    match count {
        0 => vec![],
        1 => vec![960.0],
        2 => vec![745.0, 1175.0],
        3 => vec![620.0, 960.0, 1300.0],
        _ => {
            let left = 520.0;
            let right = 1400.0;
            (0..count)
                .map(|i| left + (right - left) * (i as f32 / (count - 1) as f32))
                .collect()
        }
    }
}

fn node_title(node: &MapNode) -> String {
    match &node.kind {
        NodeKind::Skirmish { .. } => {
            if node.bonus == NodeBonus::None {
                "Skirmish".into()
            } else {
                "Bonus Skirmish".into()
            }
        }
        NodeKind::Elite { .. } => "Elite".into(),
        NodeKind::Shadow { .. } => "Shadow ?".into(),
        NodeKind::Exit => "Exit Gate".into(),
        NodeKind::Champion { .. } => "Champion".into(),
        NodeKind::Shrine { .. } => "Shrine".into(),
    }
}

fn node_subline(node: &MapNode) -> String {
    match &node.kind {
        NodeKind::Skirmish { color, .. } => {
            let cname = capitalize(color.id());
            if let Some(tag) = node.bonus.short_tag() {
                format!("{cname} · {tag}")
            } else {
                format!("{cname} · Standard")
            }
        }
        NodeKind::Elite { color, .. } => {
            let cname = capitalize(color.id());
            if let Some(tag) = node.bonus.short_tag() {
                format!("{cname} · {tag}")
            } else {
                format!("{cname} · Hard")
            }
        }
        NodeKind::Shadow { .. } => {
            if let Some(tag) = node.bonus.short_tag() {
                format!("Hidden · {tag}")
            } else {
                "Hidden Opponent".into()
            }
        }
        NodeKind::Exit => "Bank & Extract".into(),
        NodeKind::Champion { .. } => "Final Boss · +25 Ink".into(),
        NodeKind::Shrine { heal_hp } => format!("+{heal_hp} HP"),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Spawns the bottom-up 3-depth fogged map + optional right-flank hover inspect card.
pub fn spawn_bottom_up_map(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    exp: &ExpeditionState,
    hovered_node: Option<NodeId>,
) {
    let next_depth: u8 = exp
        .current_map_node()
        .map(|n| (n.depth + 1).min(MAX_DEPTH))
        .unwrap_or(1);
    let reachable: HashSet<NodeId> = exp.reachable_nodes().into_iter().collect();

    // Compute exact centers for every node in the 3-depth horizon (`next_depth..=next_depth+2`)
    let mut positions: HashMap<NodeId, (Vec2, usize)> = HashMap::new();
    let mut horizon_rows: Vec<(usize, u8, Vec<&MapNode>)> = Vec::new();
    #[allow(clippy::needless_range_loop)]
    for offset in 0..3usize {
        let d = next_depth.saturating_add(offset as u8);
        if d > MAX_DEPTH {
            break;
        }
        let mut row = exp.map.nodes_at_depth(d);
        row.sort_by_key(|n| n.col);
        let xs = row_xs(row.len());
        for (i, n) in row.iter().enumerate() {
            positions.insert(n.id, (Vec2::new(xs[i], ROW_YS[offset]), offset));
        }
        horizon_rows.push((offset, d, row));
    }

    // 1. Subtle depth rail labels on the left flank (`D1`, `D2`, `D3`)
    for (offset, d, _) in &horizon_rows {
        let alpha = match *offset {
            0 => 0.85,
            1 => 0.48,
            _ => 0.24,
        };
        parent.spawn((
            Text::new(format!("DEPTH {d}")),
            fonts.font(&fonts.serif_bold, 13.0),
            TextColor(Color::srgba(0.86, 0.74, 0.46, alpha)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(332.0),
                top: Val::Px(ROW_YS[*offset] - 9.0),
                ..default()
            },
        ));
    }

    // 2. Connecting bottom-up route edges between visible depths
    for (offset, _, row) in &horizon_rows {
        for &from_node in row {
            let Some(&(p1, _)) = positions.get(&from_node.id) else {
                continue;
            };
            let from_active = *offset == 0 && reachable.contains(&from_node.id);
            for &to_id in &from_node.next {
                let Some(&(p2, _)) = positions.get(&to_id) else {
                    continue;
                };
                // Connect cleanly from parent's top edge to child's bottom edge (no bleed through node text!)
                let p1_rim = Vec2::new(p1.x, p1.y - if *offset == 0 { 31.0 } else { 26.0 });
                let p2_rim = Vec2::new(p2.x, p2.y + if *offset == 0 { 26.0 } else { 22.0 });
                let delta = p2_rim - p1_rim;
                let len = delta.length().max(1.0);
                let mid = (p1_rim + p2_rim) * 0.5;
                let angle = delta.y.atan2(delta.x);
                let is_hi = hovered_node == Some(from_node.id) || hovered_node == Some(to_id);
                let (alpha, thickness) = if is_hi {
                    (0.82, 3.0)
                } else if from_active {
                    (0.44, 2.2)
                } else if *offset == 0 {
                    (0.16, 1.8)
                } else {
                    (0.18, 1.8)
                };
                parent.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(mid.x - len * 0.5),
                        top: Val::Px(mid.y - thickness * 0.5),
                        width: Val::Px(len),
                        height: Val::Px(thickness),
                        ..default()
                    },
                    UiTransform::from_rotation(Rot2::radians(angle)),
                    BackgroundColor(Color::srgba(0.86, 0.72, 0.44, alpha)),
                ));
            }
        }
    }

    // 3. Map Node Medallions (bottom-up: offset 0 = bright selectable, 1 = dimmed, 2 = fogged)
    for (offset, _, row) in &horizon_rows {
        for &node in row {
            let Some(&(pos, _)) = positions.get(&node.id) else {
                continue;
            };
            let is_reachable = *offset == 0 && reachable.contains(&node.id);
            let is_hovered = hovered_node == Some(node.id);

            let (w, h, base_alpha): (f32, f32, f32) = match *offset {
                0 if is_reachable => (190.0, 62.0, 1.0),
                0 => (176.0, 56.0, 0.30),
                1 => (166.0, 52.0, 0.62),
                _ => (148.0, 44.0, 0.32),
            };
            let alpha = if is_hovered {
                (base_alpha + 0.25).min(1.0)
            } else {
                base_alpha
            };
            let accent = node_accent(&node.kind, alpha);
            let bg_alpha = if is_hovered {
                0.96
            } else if is_reachable {
                0.92
            } else {
                0.68 * alpha
            };
            let border_col = if is_hovered {
                BRASS_HI
            } else if is_reachable {
                accent
            } else {
                Color::srgba(0.75, 0.62, 0.38, 0.38 * alpha)
            };
            let border_w = if is_hovered || matches!(node.kind, NodeKind::Elite { .. } | NodeKind::Exit) && is_reachable {
                2.0
            } else {
                1.2
            };

            let title_sz = match *offset {
                0 => 17.0,
                1 => 15.0,
                _ => 13.5,
            };
            let sub_sz = match *offset {
                0 => 13.0,
                1 => 11.5,
                _ => 10.5,
            };

            let mut ec = parent.spawn((
                Button,
                MapNodeHoverTarget(node.id),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(pos.x - w * 0.5),
                    top: Val::Px(pos.y - h * 0.5),
                    width: Val::Px(w),
                    height: Val::Px(h),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    border: UiRect::all(Val::Px(border_w)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.08, 0.064, 0.048, bg_alpha)),
                BorderColor::all(border_col),
            ));
            if is_reachable {
                ec.insert(TabletopActionButton(TabletopButton::SelectMapNode(node.id)));
            }
            ec.with_children(|btn| {
                // Crisp left color-stripe bar inside the medallion
                btn.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(6.0),
                        bottom: Val::Px(6.0),
                        width: Val::Px(4.0),
                        border_radius: BorderRadius::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(accent),
                ));
                btn.spawn((
                    Text::new(node_title(node)),
                    fonts.font(&fonts.serif_bold, title_sz),
                    TextColor(Color::srgba(0.95, 0.91, 0.83, alpha)),
                ));
                btn.spawn((
                    Text::new(node_subline(node)),
                    fonts.font(&fonts.serif_regular, sub_sz),
                    TextColor(Color::srgba(0.86, 0.78, 0.62, alpha * 0.88)),
                ));
            });
        }
    }

    // 4. Right-flank Hover Inspect Card (zero enemy unit spoilers!)
    if let Some(nid) = hovered_node
        && let Some(node) = exp.map.node(nid)
    {
        let is_reachable = reachable.contains(&nid);
        spawn_node_inspect_card(parent, fonts, node, is_reachable);
    } else {
        // Subtle quiet horizon cue on right flank when nothing is hovered
        parent
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(1532.0),
                    top: Val::Px(170.0),
                    width: Val::Px(340.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.048, 0.038, 0.68)),
                BorderColor::all(Color::srgba(0.80, 0.65, 0.37, 0.25)),
            ))
            .with_children(|box_el| {
                box_el.spawn((
                    Text::new(format!("Depth {next_depth} Horizon")),
                    fonts.font(&fonts.serif_bold, 17.0),
                    TextColor(BRASS),
                ));
                box_el.spawn((
                    Text::new(
                        "Hover any node to inspect difficulty & bonus. Click a bright node to commit — enemy reveals only after you engage.",
                    ),
                    fonts.font(&fonts.serif_regular, 14.0),
                    TextColor(MUTED),
                ));
            });
    }
}

fn spawn_node_inspect_card(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    node: &MapNode,
    is_reachable: bool,
) {
    let accent = node_accent(&node.kind, 1.0);
    let budget = depth_tier_budget(node.depth);
    let (difficulty, archetype, enemy_hp_line) = match &node.kind {
        NodeKind::Skirmish { color, .. } => (
            format!("Standard  ·  ~{} Tier", budget.saturating_sub(1).max(2)),
            format!("{} Squad  (revealed on commit)", capitalize(color.id())),
            format!("Enemy HP  {}", encounter_enemy_hp(&node.kind)),
        ),
        NodeKind::Elite { color, .. } => (
            format!("Hard Elite  ·  {}–{} Tier", budget, budget + 1),
            format!("{} Leader  (+2 True ticks)", capitalize(color.id())),
            format!("Enemy HP  {}", encounter_enemy_hp(&node.kind)),
        ),
        NodeKind::Shadow { .. } => (
            format!("Hidden Shadow  ·  {} Tier", budget),
            "Face-down until Fight begins".into(),
            format!("Enemy HP  {}", encounter_enemy_hp(&node.kind)),
        ),
        NodeKind::Exit => (
            "Safe Extraction Gate".into(),
            "Banks Board, Hand & Ink".into(),
            "No combat — finishes this run cleanly".into(),
        ),
        NodeKind::Champion { .. } => (
            format!("Depth 10 Boss  ·  {} Tier", budget),
            "Outpost Champion".into(),
            format!("Enemy HP  {}", encounter_enemy_hp(&node.kind)),
        ),
        NodeKind::Shrine { heal_hp } => (
            "Sanctuary".into(),
            format!("Restores +{heal_hp} HP"),
            "No combat".into(),
        ),
    };

    let reward_line = if matches!(node.kind, NodeKind::Exit) {
        "Keep every surviving card & earned Ink".to_string()
    } else if let Some(tag) = node.bonus.short_tag() {
        format!("Bonus: {tag}  ·  {}", node.bonus.detail())
    } else {
        node.bonus.detail().to_string()
    };

    let footer_hint = if is_reachable {
        if matches!(node.kind, NodeKind::Exit) {
            "Click node to extract now"
        } else {
            "Click node to commit & reveal enemy"
        }
    } else {
        "Ahead in the fog — reach via connected path"
    };

    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(1524.0),
                top: Val::Px(124.0),
                width: Val::Px(356.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(9.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.075, 0.058, 0.044, 0.96)),
            BorderColor::all(accent),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(format!("DEPTH {}  ·  {}", node.depth, node_title(node).to_uppercase())),
                fonts.font(&fonts.serif_bold, 18.0),
                TextColor(BRASS_HI),
            ));
            card.spawn((
                Text::new(difficulty),
                fonts.font(&fonts.serif_bold, 15.0),
                TextColor(PARCHMENT),
            ));
            card.spawn((
                Text::new(archetype),
                fonts.font(&fonts.serif_regular, 14.5),
                TextColor(MUTED),
            ));
            card.spawn((
                Text::new(enemy_hp_line),
                fonts.font(&fonts.serif_regular, 14.5),
                TextColor(Color::srgb(0.92, 0.56, 0.46)),
            ));
            card.spawn((
                Node {
                    height: Val::Px(1.0),
                    width: Val::Percent(100.0),
                    margin: UiRect::vertical(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.82, 0.68, 0.40, 0.28)),
            ));
            card.spawn((
                Text::new(reward_line),
                fonts.font(&fonts.serif_bold, 14.0),
                TextColor(BRASS),
            ));
            card.spawn((
                Text::new(footer_hint),
                fonts.font(&fonts.serif_regular, 13.0),
                TextColor(if is_reachable { BRASS_HI } else { MUTED }),
            ));
        });
}

/// Spawns a clean archival summary card in the top half on Extraction / Champion Victory / Wipe.
pub fn spawn_run_summary_card(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    extraction: Option<&ExtractionSummary>,
    wipe: Option<&WipeSummary>,
) {
    let (headline, accent, lines) = if let Some(ext) = extraction {
        let title = if ext.champion_defeated {
            "CHAMPION DEFEATED!"
        } else {
            "EXTRACTED SAFELY"
        };
        (
            title.to_string(),
            BRASS_HI,
            vec![
                format!("Depth Reached:  {}  ·  Fights Won:  {}", ext.depth, ext.fights_won),
                format!("Cards Banked:  {}  ·  Ink Banked:  +{}", ext.cards_banked, ext.ink_banked),
                format!("HP Remaining:  {} / 20", ext.hp_remaining),
            ],
        )
    } else if let Some(w) = wipe {
        let rescued = w
            .safe_slot_rescued
            .as_ref()
            .map(|c| format!("Safe Slot Rescued:  {}", c.card_id))
            .unwrap_or_else(|| "Safe Slot was empty or deployed".into());
        (
            format!("WIPED AT DEPTH {}", w.depth),
            Color::srgb(0.90, 0.34, 0.28),
            vec![
                format!("Fell to:  {}", w.encounter_name),
                format!("Cards Lost:  {}", w.cards_lost),
                rescued,
            ],
        )
    } else {
        (
            "RUN COMPLETE".into(),
            BRASS_HI,
            vec!["Ready for a fresh expedition.".into()],
        )
    };

    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(640.0),
                top: Val::Px(132.0),
                width: Val::Px(640.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(26.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.075, 0.058, 0.044, 0.96)),
            BorderColor::all(accent),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new(headline),
                fonts.font(&fonts.serif_bold, 28.0),
                TextColor(accent),
            ));
            for line in lines {
                panel.spawn((
                    Text::new(line),
                    fonts.font(&fonts.serif_regular, 17.0),
                    TextColor(PARCHMENT),
                ));
            }
        });
}

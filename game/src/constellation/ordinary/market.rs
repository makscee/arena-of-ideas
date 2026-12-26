use super::*;
use crate::{battle::UnitSlotInfo, captions, graph, rules::display_name, shop};
use arena::shop_interaction::{HoverState, display_order, nearest_slot};
use arena_core::{
    chains::ChainEconomy,
    constellation::{SourceId, run::Shop},
    tier_one::Slot,
};
use egui::{Pos2, Sense, Stroke, StrokeKind};

type Portrait = (SourceId, Pos2, f32, f32);

/// An offer for a donor upgrades the existing host, even in reserve.
pub(super) struct Preview {
    pub(super) unit: Unit,
    recipient: String,
    offer_line: String,
    pub(super) change: String,
    ability: String,
}
pub(super) fn preview(shop: &Shop, i: usize) -> Preview {
    let offer = shop.offers[i].as_ref().unwrap();
    let hero = &offer.unit.body.hero;
    let purchase = shop.purchase(i).unwrap();
    let mut unit = purchase
        .target
        .map_or(&offer.unit, |j| &shop.team[j])
        .clone();
    let donor = unit.donor(hero).unwrap();
    let count = donor.copies;
    let node = unit
        .graph
        .nodes
        .iter()
        .find(|n| n.id == donor.node)
        .unwrap();
    let ability = node.key.clone();
    let amount = node.amount;
    let change = if purchase.target.is_some() {
        unit.stack(hero).expect("purchasable exact copy");
        format!(
            "{} {amount} → {}{}",
            display_name(&ability),
            amount + 1,
            if purchase.unlocks_fusion {
                " · Fuse"
            } else {
                ""
            }
        )
    } else {
        card::name(&ability, amount)
    };
    let recipient = if let Some(j) = purchase.target {
        format!("{} · {hero} ×{count} → ×{}", position(shop, j), count + 1)
    } else if shop.active().len() == arena_core::duel::CAPACITY {
        "New reserve".into()
    } else {
        "New front".into()
    };
    let offer_line = if purchase.target.is_none() {
        recipient.clone()
    } else if &unit.body.hero == hero {
        format!("{hero} ×{count} → ×{}", count + 1)
    } else {
        format!("×{count} → ×{} on {}", count + 1, unit.body.hero)
    };
    Preview {
        unit,
        recipient,
        offer_line,
        change,
        ability,
    }
}
fn position(shop: &Shop, i: usize) -> String {
    if i >= shop.active().len() {
        format!("Reserve {}", i + 1 - shop.active().len())
    } else if i == 0 {
        "Front".into()
    } else {
        format!("Field {}", i + 1)
    }
}

pub(super) fn desktop(r: Rect) -> bool {
    r.width() >= 800. && r.height() >= 490.
}

fn columns(width: f32) -> usize {
    ((width + 6.) / 124.).floor().clamp(2., COLUMNS as f32) as usize
}

fn team_progress(unit: &Unit) -> String {
    if unit.donors.len() == 1 {
        let n = unit.donors[0].copies;
        let node = &unit.graph.nodes[1];
        if unit.triple_ready() {
            return format!("×{n} · Fusion ready");
        }
        return format!("{n}/3 · {}", card::name(&node.key, node.amount));
    }
    let counts = unit
        .donors
        .iter()
        .map(|d| d.copies.to_string())
        .collect::<Vec<_>>()
        .join(" · ");
    let label = if unit.triple_ready() {
        "Fusion ready"
    } else {
        "Copies"
    };
    format!("{label} {counts}")
}

fn trigger_target(unit: &Unit) -> String {
    let root = &unit.graph.nodes[0];
    let name = display_name(&root.key);
    if unit.graph.nodes.len() != 2 {
        return name.into();
    }
    let (_, dir) = unit.graph.nodes[1].parent.unwrap();
    let target = captions::recipient(&root.key, dir, captions::root_recipient(&root.key));
    format!("{name} → {target}")
}

fn tile_button(
    ui: &mut Ui,
    p: &mut Probe,
    r: Rect,
    id: &str,
    text: &str,
    ink: Color32,
    enabled: bool,
) -> bool {
    let response = enabled.then(|| theme::hit(ui, p, id, r, Sense::click()));
    let hovered = response
        .as_ref()
        .is_some_and(|v| v.hovered() || v.has_focus());
    theme::panel(
        ui,
        r,
        if hovered {
            t::hover_bg()
        } else {
            t::battle_btn_bg()
        },
        if hovered { ink } else { t::rule_line() },
        t::corner(),
    );
    p.push_panel(r);
    label(
        ui,
        p,
        r.shrink(3.),
        text,
        if enabled { ink } else { t::disabled() },
        13.,
    );
    p.pop_panel();
    response.is_some_and(|v| v.clicked())
}

fn legal_partners(shop: &Shop, first: usize) -> Vec<usize> {
    (0..shop.team.len())
        .filter(|&j| shop.draft(first, j).is_ok())
        .collect()
}

// The strip starts from the pinned unit, or the first ready unit on the board.
// Draft legality includes consumed triples and abilities repeated across parents.
fn partners(
    ui: &mut Ui,
    p: &mut Probe,
    r: Rect,
    shop: &Shop,
    first: usize,
    legal: &[usize],
) -> Option<(usize, usize)> {
    let mut picked = None;
    let mut slots = r.shrink2(vec2(0., 4.));
    slots.min.x += 115.;
    slots.max.x = slots.right().min(slots.left() + 175. * legal.len() as f32);
    let mut title = r;
    title.max.x = slots.left() - 4.;
    label(
        ui,
        p,
        title,
        format!("{} +", shop.team[first].body.hero),
        t::choice(),
        14.,
    );
    for (n, &j) in legal.iter().enumerate() {
        let name = &shop.team[j].body.hero;
        let button = column(slots, n, legal.len());
        if tile_button(
            ui,
            p,
            button,
            &format!("partner-{first}-{j}"),
            &format!("Fuse with {name}"),
            t::choice(),
            true,
        ) {
            picked = Some((first, j));
        }
    }
    picked
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut Ui,
    p: &mut Probe,
    h: &mut Host,
    assets: &mut theme::AssetCache,
    portraits: &mut Vec<Portrait>,
    credits: &mut bool,
    r: Rect,
) {
    let wide = desktop(r);
    let short = r.height() < 490.;
    let mut rows = r;
    let mut rail = r;
    if wide {
        rail.min.x = r.right() - (r.width() * 0.31).clamp(298., 360.);
        rows.max.x = rail.left() - 12.;
    } else {
        rail.max.y = r.top() + 88.;
        rows.min.y = rail.bottom() + 4.;
    }
    let shop = h.run.shop();
    let over = h.run.phase() == Phase::Over;
    let summit = shop.floor == h.run.height();
    let lives = match h.run.lives() {
        1 => "1 life".to_owned(),
        n => format!("{n} lives"),
    };
    let info = format!("Shop {:02}  {} gold  {lives}", shop.floor, shop.gold);
    let mut action = None;
    let picking = h.partner_for.is_some();
    let menu = |i: usize| {
        if wide {
            match i {
                0 => band(rail, 0., 26.),
                1 => band(rail, 26., 20.),
                3 if picking => band(rail, 48., 32.).split_left_right_at_fraction(0.72).0,
                3..=6 => column(band(rail, 48., 32.), i - 3, 4),
                7..=8 => column(band(rail, 84., 28.), i - 7, 3),
                _ => column(band(rail, 84., 28.), 2, 3),
            }
        } else if i == 0 {
            let mut a = band(rail, 0., 40.);
            a.max.x -= 116.;
            a
        } else if i < 3 {
            let mut a = band(rail, 0., 40.);
            a.min.x = a.right() - 104.;
            column(a, i - 1, 2)
        } else {
            column(band(rail, 44., 40.), i - 3, 4)
        }
    };
    if wide {
        label(
            ui,
            p,
            menu(0),
            format!(
                "Shop {:02}/{} · {} gold · {lives}",
                shop.floor,
                h.run.height(),
                shop.gold
            ),
            t::choice(),
            16.,
        );
        label(
            ui,
            p,
            menu(1),
            format!("Streak {} · Regen {}", h.run.streak(), h.run.recoveries()),
            t::quiet(),
            12.,
        );
    } else {
        label(ui, p, menu(0), info, t::choice(), 13.);
    }
    if button(
        ui,
        p,
        menu(if wide { 7 } else { 1 }),
        "reset",
        "Reset",
        true,
    ) {
        h.reset = true;
    }
    if button(
        ui,
        p,
        menu(if wide { 8 } else { 2 }),
        "credits",
        if wide { "Credits" } else { "Info" },
        true,
    ) {
        *credits = true;
    }
    if let Some(first) = h.partner_for {
        label(
            ui,
            p,
            if wide {
                menu(3)
            } else {
                band(rail, 44., 40.).split_left_right_at_fraction(0.71).0
            },
            format!("{} + pick partner", shop.team[first].body.hero),
            t::choice(),
            14.,
        );
        if button(ui, p, menu(6), "cancel", "Cancel", true) {
            h.partner_for = None;
        }
    } else {
        if button(
            ui,
            p,
            menu(3),
            "reroll",
            &if wide {
                format!("Reroll {}g", ChainEconomy::default().reroll_cost)
            } else {
                format!("Roll −{}", ChainEconomy::default().reroll_cost)
            },
            !over && shop.can_reroll(),
        ) {
            action = Some(Action::Shop(Edit::Reroll));
        }
        if button(ui, p, menu(4), "replay", "Replay", h.run.last().is_some()) {
            h.viewing = true;
        }
        if button(
            ui,
            p,
            menu(5),
            "boss",
            "Boss",
            h.run.can_challenge() && !shop.team.is_empty(),
        ) {
            action = Some(Action::Fight(Fight::Boss));
        }
        let (name, fight) = if over {
            // Replay IDs count committed actions across runs on this tower.
            let id = h.run.last().unwrap().report().replay.id.0;
            (
                "New run",
                Action::NewRun(h.seed.wrapping_add(u64::from(id))),
            )
        } else if summit {
            ("Crown", Action::Fight(Fight::Champion))
        } else {
            ("Climb", Action::Fight(Fight::Climb))
        };
        if theme::button(
            ui,
            p,
            menu(6),
            "fight",
            name,
            t::choice(),
            over || !shop.team.is_empty(),
            true,
        ) {
            action = Some(fight);
        }
    }
    if wide {
        label(ui, p, menu(2), format!("Seed {}", h.seed), t::quiet(), 12.);
    }
    if short && h.partner_for.is_none() {
        let tabs = band(rows, 0., t::touch_size());
        for (i, name) in ["Offers", "Team"].iter().enumerate() {
            if button(
                ui,
                p,
                column(tabs, i, 2),
                if i == 0 { "offers-tab" } else { "team-tab" },
                name,
                h.team_tab != (i == 1),
            ) {
                h.team_tab = i == 1;
            }
        }
        rows.min.y += t::touch_size() + 4.;
    }
    let mut selected = None;
    let mut hovered = None;
    let mut fusion_pair = None;
    let mut ghost = None;
    let pointer = ui.input(|k| k.pointer.interact_pos());
    if !wide || h.partner_for.is_some() || over || pointer.is_none() {
        h.drag = None;
    }
    for row in 0..2 {
        let team = row == 1;
        if !wide && h.partner_for.is_some() && !team
            || h.partner_for.is_none() && short && h.team_tab != team
        {
            continue;
        }
        let area = if short || (!wide && h.partner_for.is_some()) {
            rows
        } else {
            let height = (rows.height() - 8.) * 0.5;
            band(rows, row as f32 * (height + 8.), height)
        };
        let len = if team {
            shop.team.len()
        } else {
            shop.offers.len()
        };
        let count = columns(area.width());
        let count = if team { count.min(5) } else { count.min(len) };
        let page = &mut h.pages[row];
        let last = len.saturating_sub(1) / count;
        *page = (*page).min(last);
        let head = band(area, 0., 40.);
        let prefix = if team { "team" } else { "offer" };
        let mut title = head;
        if last > 0 {
            title.max.x -= 96.;
            let mut buttons = head;
            buttons.min.x = buttons.right() - 88.;
            let dragging_over = |n| {
                team && h.drag.is_some()
                    && pointer.is_some_and(|pt| column(buttons, n, 2).contains(pt))
            };
            if button(
                ui,
                p,
                column(buttons, 0, 2),
                &format!("{prefix}-more"),
                "←",
                *page < last,
            ) || (dragging_over(0) && *page < last)
            {
                *page += 1;
            }
            if button(
                ui,
                p,
                column(buttons, 1, 2),
                &format!("{prefix}-prev"),
                "→",
                *page > 0,
            ) || (dragging_over(1) && *page > 0)
            {
                *page -= 1;
            }
        }
        let start = *page * count;
        let caption = if team {
            format!(
                "Team · {} field · {} reserve",
                shop.active().len(),
                shop.reserve().len()
            )
        } else {
            format!("Offers · {}–{} of {len}", start + 1, len.min(start + count))
        };
        if team
            && wide
            && !over
            && h.partner_for.is_none()
            && let Some(first) = match h.subject {
                Some(Subject::Team(i)) => Some(i),
                _ => shop.team.iter().position(Unit::triple_ready),
            }
            && let legal = legal_partners(shop, first)
            && !legal.is_empty()
        {
            fusion_pair = partners(ui, p, title, shop, first, &legal);
        } else {
            label(ui, p, title, caption, t::paper(), 15.);
        }
        let body = band(area, 42., area.height() - 42.);
        if len == 0 {
            theme::dashed(ui, body, t::rule_line());
            label(
                ui,
                p,
                body,
                if wide {
                    "Buy a hero to start · Front →"
                } else {
                    "Inspect an offer to recruit your front."
                },
                t::quiet(),
                13.,
            );
        }
        let cell = |j| column(body, count - 1 - j, count);
        let visible = count.min(len.saturating_sub(start));
        let drag = if team && let (Some(from), Some(pt)) = (h.drag, pointer) {
            let slots: Vec<_> = (0..visible).map(|j| (start + j, cell(j))).collect();
            nearest_slot(&slots, pt, len).map(|to| (from, to))
        } else {
            None
        };
        let order = display_order(len, drag);
        for j in 0..visible {
            let i = order[start + j];
            let mut r = cell(j);
            if let Some((from, to)) = drag
                && i == from
            {
                theme::dashed(ui, r, t::choice());
                label(
                    ui,
                    p,
                    band(r, 4., 20.),
                    position(shop, to),
                    t::choice(),
                    14.,
                );
                ghost = Some((i, row * COLUMNS + j));
                continue;
            }
            let buttons = if wide && !team {
                let b = band(r, r.height() - 32., 32.);
                r.max.y -= 36.;
                Some(b)
            } else {
                None
            };
            let unit = if team {
                &shop.team[i]
            } else if let Some(o) = &shop.offers[i] {
                &o.unit
            } else {
                theme::dashed(ui, r, t::rule_line());
                label(ui, p, r, "Sold", t::quiet(), 14.);
                continue;
            };
            let source = team && h.partner_for == Some(i);
            let allowed = h
                .partner_for
                .is_none_or(|a| team && shop.draft(a, i).is_ok());
            let id = format!("{prefix}-{i}");
            let resp = if allowed {
                theme::hit(ui, p, &id, r, Sense::click_and_drag())
            } else {
                ui.interact(r, ui.id().with(&id), Sense::hover())
            };
            let subject = if team {
                Subject::Team(i)
            } else {
                Subject::Offer(i)
            };
            let frozen = !team && shop.offers[i].as_ref().unwrap().frozen;
            if resp.hovered() && wide && allowed && h.partner_for.is_none() {
                hovered = Some(subject);
            }
            let ice = Color32::from_rgb(0xA7, 0xD8, 0xFF);
            // Shader portraits are behind egui. Tint the frame without hiding them.
            if wide && frozen {
                ui.painter()
                    .rect_filled(r, t::corner(), theme::with_alpha(ice, 0.12));
            }
            let ink = if wide && frozen {
                ice
            } else if source {
                t::paper()
            } else if allowed
                && (h.partner_for.is_some() || resp.hovered() || h.subject == Some(subject))
            {
                t::choice()
            } else {
                t::rule_line()
            };
            ui.painter().rect_stroke(
                r,
                t::corner(),
                Stroke::new(if frozen && wide { 2. } else { 1. }, ink),
                StrokeKind::Inside,
            );
            theme::focus_ring(ui, r, t::corner(), &resp);
            if let Some(b) = buttons {
                let a = shop.purchase(i).unwrap();
                let verb = if a.target.is_some() { "Stack" } else { "Buy" };
                if tile_button(
                    ui,
                    p,
                    column(b, 0, 2),
                    &format!("buy-{i}"),
                    &format!("{verb} {}g", a.price),
                    t::choice(),
                    allowed && !over && a.price <= shop.gold,
                ) {
                    action = Some(Action::Shop(Edit::Buy(i)));
                }
                if tile_button(
                    ui,
                    p,
                    column(b, 1, 2),
                    &format!("freeze-{i}"),
                    if frozen { "Unfreeze" } else { "Freeze" },
                    if frozen { ice } else { t::paper() },
                    allowed && !over,
                ) {
                    action = Some(Action::Shop(Edit::Freeze(i)));
                }
            }
            let index = row * COLUMNS + j;
            let e = entry(&unit.body.hero);
            h.cells[index] = e;
            p.push_panel(r);
            let compact = !wide && r.height() < 156.;
            let content = r.shrink(4.);
            let accent = theme::key_ink(e.ability);
            label(ui, p, band(content, 0., 20.), e.hero, accent, 16.);
            let (line, price, highlight) = if team {
                let desc = if source {
                    "Selected".to_owned()
                } else if !allowed {
                    "Unavailable".to_owned()
                } else if h.partner_for.is_some() {
                    "Can fuse".to_owned()
                } else if wide {
                    team_progress(unit)
                } else if unit.triple_ready() {
                    "Fusion ready".to_string()
                } else if unit.donors.len() > 1 {
                    format!("{} donors", unit.donors.len())
                } else {
                    format!(
                        "×{} · {}",
                        unit.donors[0].copies,
                        card::name(e.ability, unit.graph.nodes[1].amount)
                    )
                };
                (
                    desc,
                    position(shop, start + j),
                    start + j >= shop.active().len(),
                )
            } else {
                let projected = preview(shop, i);
                let caption = if wide {
                    projected.offer_line
                } else {
                    let a = shop.purchase(i).unwrap();
                    let tag = if frozen {
                        "Held"
                    } else if a.target.is_some() {
                        "Stack"
                    } else {
                        "Buy"
                    };
                    format!("{tag} · {} gold", a.price)
                };
                (projected.change, caption, false)
            };
            let lower = content.height() - 38.;
            let radius = if wide {
                ((lower - if r.height() >= 220. { 106. } else { 88. }) * 0.5).clamp(14., 38.)
            } else {
                ((lower - 24.) * 0.22).clamp(14., 38.)
            }
            .min(content.width() * 0.27);
            let header = if r.height() >= 220. {
                label(
                    ui,
                    p,
                    band(content, 20., 16.),
                    format!(
                        "{} · {}",
                        e.house(),
                        ["I", "II", "III", "IV"][e.tier as usize - 1]
                    ),
                    t::quiet(),
                    12.,
                );
                40.
            } else {
                22.
            };
            let at = pos2(content.center().x, content.top() + header + radius);
            portraits.push((
                SourceId(index as u32),
                at,
                radius,
                if allowed || source {
                    1.
                } else {
                    t::preview_alpha()
                },
            ));
            // The body always uses the host shader. Only the frame blends donor Houses.
            let stroke = (radius * 0.055).max(1.5);
            if unit.donors.len() > 1 {
                let colors = unit
                    .donors
                    .iter()
                    .map(|d| theme::rgb(entry(&d.hero).tint()))
                    .collect::<Vec<_>>();
                let step = std::f32::consts::TAU / 64.;
                for i in 0..64 {
                    let a = i as f32 * step;
                    let color = arena::unit_visual::parent_gradient(
                        &colors,
                        0.5 + 0.5 * (a + step * 0.5).cos(),
                    );
                    let at_angle = |theta| at + egui::Vec2::angled(theta) * radius;
                    ui.painter().line_segment(
                        [at_angle(a), at_angle(a + step)],
                        Stroke::new(stroke, color),
                    );
                }
            } else {
                ui.painter()
                    .circle_stroke(at, radius, Stroke::new(stroke, theme::rgb(e.tint())));
            }
            shop::stats(
                ui,
                UnitSlotInfo {
                    slot: Slot(0, index),
                    source_id: unit.graph.owner,
                    hero_name: e.hero,
                },
                at,
                radius,
            );
            let top = at.y + radius + 7.;
            let footer = content.top() + lower;
            let name_h = if wide || footer - top > 65. || compact {
                18.
            } else {
                0.
            };
            if name_h > 0. {
                label(
                    ui,
                    p,
                    band(content, lower - name_h, name_h),
                    if wide {
                        trigger_target(unit)
                    } else {
                        display_name(&unit.graph.nodes[0].key).to_owned()
                    },
                    t::quiet(),
                    12.,
                );
            }
            let well = Rect::from_min_max(
                pos2(content.left(), top),
                pos2(content.right(), footer - name_h),
            );
            if !compact && well.height() >= if wide { 24. } else { 40. } {
                let mut spec = GraphSpec::compact(&unit.graph);
                spec.max_compact_scale = 1.4;
                let layout = graph::layout_graph(well, &spec);
                if layout.radius * 2. >= graph::min_circle_px() {
                    graph::paint_graph_with_layout(ui, p, assets, well, &spec, layout);
                } else {
                    label(ui, p, well, "View graph", t::quiet(), 12.);
                }
            }
            label(
                ui,
                p,
                band(content, lower, 18.),
                line,
                if wide
                    && (unit.triple_ready() || (!team && shop.purchase(i).unwrap().unlocks_fusion))
                {
                    t::choice()
                } else {
                    t::paper()
                },
                13.,
            );
            label(
                ui,
                p,
                band(content, lower + 18., 20.),
                if over && !team {
                    "Run over".to_owned()
                } else {
                    price
                },
                if over && !team {
                    t::quiet()
                } else if highlight {
                    t::tree_red()
                } else {
                    t::choice()
                },
                14.,
            );
            p.pop_panel();
            if source {
                continue;
            }
            if !allowed {
                ui.painter().rect_filled(
                    r.shrink(1.),
                    t::corner(),
                    theme::with_alpha(t::bg(), 0.55),
                );
                continue;
            }
            if resp.drag_started() {
                h.swipe = 0.;
                h.touch_drag = ui.input(|k| k.any_touches());
            }
            if resp.clicked() {
                selected = Some(subject);
            }
            if team
                && wide
                && !over
                && h.partner_for.is_none()
                && !h.touch_drag
                && resp.drag_started()
            {
                h.drag = Some(i);
            }
            if let Some(delta) = resp.total_drag_delta() {
                h.swipe = delta.x;
            }
            if resp.drag_stopped() && h.drag.is_none() && h.swipe.abs() > 30. {
                *page = if h.swipe > 0. {
                    (*page + 1).min(last)
                } else {
                    page.saturating_sub(1)
                };
            }
        }
        if let Some((from, to)) = drag
            && !ui.input(|k| k.pointer.primary_down())
        {
            if from != to && ui.input(|k| k.pointer.primary_released()) {
                action = Some(Action::Shop(Edit::Reorder { from, to }));
            }
            h.drag = None;
        }
    }
    if let (Some((i, slot)), Some(pt)) = (ghost, pointer) {
        let u = &shop.team[i];
        let e = entry(&u.body.hero);
        h.cells[slot] = e;
        let r = Rect::from_center_size(r.shrink(54.).clamp(pt), vec2(108., 108.));
        ui.painter().rect_stroke(
            r,
            t::corner(),
            Stroke::new(1., t::choice()),
            StrokeKind::Inside,
        );
        let at = r.center() - vec2(0., 10.);
        portraits.push((SourceId(slot as u32), at, 34., 1.));
        ui.painter()
            .circle_stroke(at, 34., Stroke::new(2., theme::rgb(e.tint())));
        shop::stats(
            ui,
            UnitSlotInfo {
                slot: Slot(0, slot),
                source_id: u.graph.owner,
                hero_name: e.hero,
            },
            at,
            34.,
        );
        label(
            ui,
            p,
            band(r, 82., 20.),
            e.hero,
            theme::key_ink(e.ability),
            14.,
        );
    }
    if let Some(Subject::Team(right)) = selected
        && let Some(left) = h.partner_for.take()
    {
        fusion_pair = Some((left, right));
    }
    if let Some((left, right)) = fusion_pair {
        h.pair = Some((left, right));
        h.workspace = Some(fusion::Workspace::new(shop.draft(left, right).unwrap()));
        h.subject = None;
        h.hover = None;
    } else if let Some(a) = action {
        h.apply(a);
        return;
    } else if let Some(subject) = selected {
        h.inspect(subject);
    }
    if wide && h.workspace.is_none() && h.partner_for.is_none() && h.drag.is_none() {
        let peek = hovered.filter(|&target| {
            HoverState::elapsed(&mut h.hover, target, ui.input(|k| k.time)) >= 0.34
        });
        if hovered.is_none() {
            h.hover = None;
        }
        let detail = Rect::from_min_max(pos2(rail.left(), rail.top() + 120.), rail.max);
        if let Some(subject) = peek.or(h.subject) {
            inspect(ui, p, h, assets, detail, subject, Some(rows.width()));
        } else {
            label(
                ui,
                p,
                band(detail, 4., 24.),
                "Hover to compare · Click to inspect",
                t::quiet(),
                13.,
            );
            label(
                ui,
                p,
                band(detail, 30., 24.),
                "Drag to reorder · Front units strike together",
                t::quiet(),
                12.,
            );
            if !h.run.shop().team.is_empty() && !over {
                label(
                    ui,
                    p,
                    band(detail, 56., 24.),
                    "3 copies unlock fusion · Either unit can be ready",
                    t::quiet(),
                    12.,
                );
            }
        }
    } else {
        h.hover = None;
    }
}

pub(super) fn inspect(
    ui: &mut Ui,
    p: &mut Probe,
    h: &mut Host,
    assets: &mut theme::AssetCache,
    area: Rect,
    subject: Subject,
    board_width: Option<f32>,
) {
    let shop = h.run.shop();
    let wide = board_width.is_some();
    // A hover may temporarily cover a pinned card. Never switch its selected donor
    // or expose purchase/sell controls that would change target en route to the rail.
    let pinned = h.subject == Some(subject);
    let mut temporary = card::Inspection::default();
    let inspection = if pinned {
        &mut h.inspection
    } else {
        &mut temporary
    };
    let r = Rect::from_center_size(area.center(), vec2(area.width().min(760.), area.height()));
    let landscape = r.height() < 360. && r.width() >= 510.;
    let mut bounds = r;
    let row = if landscape {
        bounds.max.x -= 164.;
        Rect::from_min_max(pos2(bounds.right() + 8., r.top()), r.max)
    } else {
        bounds.max.y -= 76.;
        band(r, r.height() - 40., 40.)
    };
    let control = |i: usize, n: usize| {
        if landscape {
            band(row, row.height() - (n - i) as f32 * 46., 40.)
        } else {
            column(row, i, n)
        }
    };
    let mut edit = None;
    let mut pair = None;
    let projected;
    let (unit, subtitle, summary) = match subject {
        Subject::Offer(i) => {
            let a = shop.purchase(i).unwrap();
            let o = shop.offers[i].as_ref().unwrap();
            projected = preview(shop, i);
            if wide && a.unlocks_fusion {
                let mut after = shop.clone();
                let target = a.target.unwrap();
                after.team[target] = projected.unit.clone();
                let partners = legal_partners(&after, target)
                    .into_iter()
                    .map(|j| after.team[j].body.hero.as_str())
                    .collect::<Vec<_>>();
                let hint = if partners.is_empty() {
                    "No legal partner yet".into()
                } else {
                    format!("Can fuse with {}", partners.join(", "))
                };
                bounds.max.y -= 22.;
                label(
                    ui,
                    p,
                    band(r, r.height() - 98., 24.),
                    hint,
                    t::choice(),
                    13.,
                );
            }
            let remaining = if a.price <= shop.gold {
                format!("{} gold left", shop.gold - a.price)
            } else {
                format!("Need {} gold", a.price - shop.gold)
            };
            if pinned {
                let buy = if a.target.is_some() { "Stack" } else { "Buy" };
                if button(
                    ui,
                    p,
                    control(0, 2),
                    "freeze",
                    if o.frozen { "Unfreeze" } else { "Freeze" },
                    h.run.phase() == Phase::Shop,
                ) {
                    edit = Some(Edit::Freeze(i));
                }
                if theme::button(
                    ui,
                    p,
                    control(1, 2),
                    "buy",
                    &if wide {
                        format!("{buy} {}g", a.price)
                    } else {
                        format!("{buy} · {}", a.price)
                    },
                    t::choice(),
                    a.price <= shop.gold && h.run.phase() == Phase::Shop,
                    true,
                ) {
                    edit = Some(Edit::Buy(i));
                }
            }
            inspection
                .key
                .get_or_insert_with(|| projected.ability.clone());
            (
                &projected.unit,
                format!(
                    "{} · {}",
                    projected.recipient,
                    entry(&projected.unit.body.hero).house()
                ),
                format!("{} · {remaining}", projected.change),
            )
        }
        Subject::Team(i) => {
            let u = &shop.team[i];
            if pinned {
                let live = h.run.phase() == Phase::Shop;
                // Start on the current team page when it has a legal partner.
                // Only choose a page on entry, so the player can still browse.
                let page_size = columns(board_width.unwrap_or(area.width())).min(5);
                let len = shop.team.len();
                let start = (h.pages[1] * page_size).min(len);
                let partner = (start..len)
                    .chain(0..start)
                    .find(|&j| shop.draft(i, j).is_ok());
                if button(
                    ui,
                    p,
                    control(0, 4),
                    "back",
                    "← Back",
                    live && i + 1 < shop.team.len(),
                ) {
                    edit = Some(Edit::Reorder { from: i, to: i + 1 });
                }
                if button(ui, p, control(1, 4), "front", "Front →", live && i > 0) {
                    edit = Some(Edit::Reorder { from: i, to: i - 1 });
                }
                if button(
                    ui,
                    p,
                    control(2, 4),
                    "fuse",
                    "Fuse",
                    live && partner.is_some(),
                ) && let Some(j) = partner
                {
                    pair = Some((i, j / page_size));
                }
                if button(
                    ui,
                    p,
                    control(3, 4),
                    "sell",
                    &format!("Sell +{}", ChainEconomy::default().sell_refund),
                    live && shop.can_sell(i),
                ) {
                    edit = Some(Edit::Sell(i));
                }
            }
            let e = entry(&u.body.hero);
            let donor = u
                .donors
                .iter()
                .find(|d| {
                    u.graph
                        .nodes
                        .iter()
                        .any(|n| n.id == d.node && Some(&n.key) == inspection.key.as_ref())
                })
                .unwrap_or_else(|| {
                    u.donors
                        .iter()
                        .find(|d| d.node == u.graph.nodes[1].id)
                        .unwrap()
                });
            let level = u.graph.nodes.iter().find(|n| n.id == donor.node).unwrap();
            (
                u,
                format!("{} · {} · Tier {}", position(shop, i), e.house(), e.tier),
                format!(
                    "{} ×{} · Next copy · {} → {}{}",
                    donor.hero,
                    donor.copies,
                    card::name(&level.key, level.amount),
                    level.amount + 1,
                    if donor.copies == 2 { " · Fuse" } else { "" }
                ),
            )
        }
    };
    let e = entry(&unit.body.hero);
    if !pinned {
        label(
            ui,
            p,
            row,
            "Click the card to keep it open",
            t::quiet(),
            13.,
        );
    }
    if landscape {
        theme::paint_wrapped(
            ui,
            p,
            row.min + vec2(0., 8.),
            row.width(),
            summary,
            theme::font_bold(14.),
            t::choice(),
        );
    } else {
        label(
            ui,
            p,
            band(r, r.height() - 74., 26.),
            summary,
            t::choice(),
            14.,
        );
    }
    let card = card::Card {
        title: e.hero,
        ink: theme::key_ink(e.ability),
        stats: Some((unit.body.power, unit.body.health)),
        subtitle: &subtitle,
        graph: Some(GraphSpec::full(&unit.graph)),
        statuses: &[],
        current: None,
        ended: None,
        wide: wide || bounds.width() > 600.,
    };
    if matches!(
        card.paint(ui, p, assets, inspection, bounds),
        card::Action::Close
    ) {
        h.subject = None;
    }
    if let Some((i, page)) = pair {
        h.partner_for = Some(i);
        h.pages[1] = page;
        h.subject = None;
    }
    if let Some(edit) = edit {
        let moved = if let Edit::Reorder { to, .. } = edit {
            Some(to)
        } else {
            None
        };
        h.edit(edit);
        if let Some(i) = moved {
            h.inspect(Subject::Team(i));
        }
    }
}

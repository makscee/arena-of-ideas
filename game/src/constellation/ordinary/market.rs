use super::*;
use crate::{battle::UnitSlotInfo, graph, rules::display_name, shop};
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
    Preview {
        unit,
        recipient,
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

fn columns(width: f32) -> usize {
    ((width + 6.) / 124.).floor().clamp(2., COLUMNS as f32) as usize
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
    let wide = r.width() >= 800. && r.height() >= 460.;
    let short = r.height() < 490.;
    let mut rows = r;
    let mut rail = r;
    if wide {
        rail.min.x = r.right() - 170.;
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
    let menu = |i: usize| {
        if wide {
            band(rail, i as f32 * 48., 40.)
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
            format!("Shop {:02} / {}", shop.floor, h.run.height()),
            t::paper(),
            19.,
        );
        label(
            ui,
            p,
            menu(1),
            format!("{} gold · {lives}", shop.gold),
            t::choice(),
            15.,
        );
        label(
            ui,
            p,
            menu(2),
            format!("Streak {} · Regen {}", h.run.streak(), h.run.recoveries()),
            t::quiet(),
            13.,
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
            &format!("Roll −{}", ChainEconomy::default().reroll_cost),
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
        label(
            ui,
            p,
            band(rail, 430., 18.),
            format!("Seed {}", h.seed),
            t::quiet(),
            12.,
        );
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
    for row in 0..2 {
        let team = row == 1;
        if h.partner_for.is_some() && !team
            || h.partner_for.is_none() && short && h.team_tab != team
        {
            continue;
        }
        let area = if short || h.partner_for.is_some() {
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
            if button(
                ui,
                p,
                column(buttons, 0, 2),
                &format!("{prefix}-more"),
                "←",
                *page < last,
            ) {
                *page += 1;
            }
            if button(
                ui,
                p,
                column(buttons, 1, 2),
                &format!("{prefix}-prev"),
                "→",
                *page > 0,
            ) {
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
        label(ui, p, title, caption, t::paper(), 15.);
        let body = band(area, 42., area.height() - 42.);
        if len == 0 {
            theme::dashed(ui, body, t::rule_line());
            label(
                ui,
                p,
                body,
                "Inspect an offer to recruit your front.",
                t::quiet(),
                13.,
            );
        }
        let cell = |j| column(body, count - 1 - j, count);
        for j in 0..count.min(len.saturating_sub(start)) {
            let i = start + j;
            let r = cell(j);
            let unit = if team {
                &shop.team[i]
            } else if let Some(o) = &shop.offers[i] {
                &o.unit
            } else {
                theme::dashed(ui, r, t::rule_line());
                label(ui, p, r, "Sold", t::quiet(), 14.);
                continue;
            };
            let source = h.partner_for == Some(i);
            let allowed = h.partner_for.is_none_or(|a| shop.draft(a, i).is_ok());
            let id = format!("{prefix}-{i}");
            let resp = if allowed {
                theme::hit(ui, p, &id, r, Sense::click_and_drag())
            } else {
                ui.interact(r, ui.id().with(&id), Sense::hover())
            };
            let ink = if source {
                t::paper()
            } else if allowed && (h.partner_for.is_some() || resp.hovered()) {
                t::choice()
            } else {
                t::rule_line()
            };
            ui.painter()
                .rect_stroke(r, t::corner(), Stroke::new(1., ink), StrokeKind::Inside);
            theme::focus_ring(ui, r, t::corner(), &resp);
            let index = row * COLUMNS + j;
            let e = entry(&unit.body.hero);
            h.cells[index] = e;
            p.push_panel(r);
            let compact = r.height() < 156.;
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
                (desc, position(shop, i), i >= shop.active().len())
            } else {
                let a = shop.purchase(i).unwrap();
                let tag = if shop.offers[i].as_ref().unwrap().frozen {
                    "Held"
                } else if a.target.is_some() {
                    "Stack"
                } else {
                    "Buy"
                };
                (
                    preview(shop, i).change,
                    format!("{tag} · {} gold", a.price),
                    false,
                )
            };
            let lower = content.height() - 38.;
            let radius = ((lower - 24.) * 0.22)
                .clamp(14., 38.)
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
            let name_h = if footer - top > 65. || compact {
                18.
            } else {
                0.
            };
            if name_h > 0. {
                label(
                    ui,
                    p,
                    band(content, lower - name_h, name_h),
                    display_name(&unit.graph.nodes[0].key),
                    t::quiet(),
                    12.,
                );
            }
            let well = Rect::from_min_max(
                pos2(content.left(), top),
                pos2(content.right(), footer - name_h),
            );
            if !compact && well.height() >= 40. {
                let mut spec = GraphSpec::compact(&unit.graph);
                spec.max_compact_scale = 1.4;
                let layout = graph::layout_graph(well, &spec);
                if layout.radius * 2. >= graph::min_circle_px() {
                    graph::paint_graph_with_layout(ui, p, assets, well, &spec, layout);
                } else {
                    label(ui, p, well, "View graph", t::quiet(), 12.);
                }
            }
            label(ui, p, band(content, lower, 18.), line, t::paper(), 13.);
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
                selected = Some(if team {
                    Subject::Team(i)
                } else {
                    Subject::Offer(i)
                });
            }
            if team
                && !over
                && h.partner_for.is_none()
                && resp.dragged()
                && !h.touch_drag
                && let Some(pt) = resp.interact_pointer_pos()
                && let Some(to) = (0..count.min(len - start)).find(|&k| cell(k).contains(pt))
            {
                let dest = cell(to);
                ui.painter().rect_stroke(
                    dest,
                    t::corner(),
                    Stroke::new(2., t::choice()),
                    StrokeKind::Inside,
                );
            }
            if let Some(delta) = resp.total_drag_delta() {
                h.swipe = delta.x;
            }
            if resp.drag_stopped() {
                if team && !over && h.partner_for.is_none() && !h.touch_drag {
                    if let Some(pt) = resp.interact_pointer_pos()
                        && let Some(to) =
                            (0..count.min(len - start)).find(|&k| cell(k).contains(pt))
                        && start + to != i
                    {
                        action = Some(Action::Shop(Edit::Reorder {
                            from: i,
                            to: start + to,
                        }));
                    }
                } else if h.swipe.abs() > 30. {
                    *page = if h.swipe > 0. {
                        (*page + 1).min(last)
                    } else {
                        page.saturating_sub(1)
                    };
                }
            }
        }
    }
    if let Some(Subject::Team(right)) = selected
        && let Some(left) = h.partner_for.take()
    {
        h.pair = Some((left, right));
        h.workspace = Some(fusion::Workspace::new(shop.draft(left, right).unwrap()));
    } else if let Some(subject) = selected {
        h.inspect(subject);
    }
    if let Some(a) = action {
        h.apply(a);
    }
}

pub(super) fn inspect(
    ui: &mut Ui,
    p: &mut Probe,
    h: &mut Host,
    assets: &mut theme::AssetCache,
    area: Rect,
    subject: Subject,
) {
    let shop = h.run.shop();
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
            let remaining = if a.price <= shop.gold {
                format!("{} gold left", shop.gold - a.price)
            } else {
                format!("Need {} gold", a.price - shop.gold)
            };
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
                &format!("{buy} · {}", a.price),
                t::choice(),
                a.price <= shop.gold && h.run.phase() == Phase::Shop,
                true,
            ) {
                edit = Some(Edit::Buy(i));
            }
            h.inspection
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
            let live = h.run.phase() == Phase::Shop;
            // Start on the current team page when it has a legal partner.
            // Only choose a page on entry, so the player can still browse.
            let page_size = columns(area.width()).min(5);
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
            let e = entry(&u.body.hero);
            let donor = u
                .donors
                .iter()
                .find(|d| {
                    u.graph
                        .nodes
                        .iter()
                        .any(|n| n.id == d.node && Some(&n.key) == h.inspection.key.as_ref())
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
        wide: bounds.width() > 600.,
    };
    if matches!(
        card.paint(ui, p, assets, &mut h.inspection, bounds),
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

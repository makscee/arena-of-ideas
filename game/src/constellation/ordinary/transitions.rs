//! Small Run controls while the general editor and animated replay land separately.
//! Both handoffs use the real draft / immutable report. Neither predicts a result.
use super::*;
use crate::{captions, rules::display_name};
use arena_core::constellation::graph::{Completion, outputs};

pub(super) fn fusion(
    ui: &mut Ui,
    p: &mut Probe,
    h: &mut Host,
    assets: &mut theme::AssetCache,
    r: Rect,
) {
    let d = h.draft.as_mut().unwrap();
    let landscape = r.height() < 390. && r.width() >= 510.;
    let mut bounds = r;
    let mut tools = r;
    if landscape {
        bounds.max.x -= 196.;
        tools.min.x = bounds.right() + 8.;
    } else {
        bounds.min.y += 46.;
        bounds.max.y -= 94.;
    }
    let top = |i: usize| {
        if landscape {
            band(tools, 44. * i as f32, 40.)
        } else {
            column(band(tools, 0., 40.), i, 3)
        }
    };
    if button(ui, p, top(0), "cancel", "Cancel", true) {
        h.finish_fusion(None);
        return;
    }
    if button(ui, p, top(1), "switch", "Switch", true) {
        d.switch();
        h.inspection = Default::default();
        h.piece = 0;
    }
    if button(ui, p, top(2), "clear", "Clear", true) {
        d.clear();
        h.piece = 0;
    }
    let g = d.graph();
    let inventory = d.inventory();
    let body = d.body();
    let state = d.completion();
    let mut place = None;
    let card = card::Card {
        title: &body.hero,
        ink: theme::key_ink(entry(&body.hero).ability),
        stats: Some((body.power, body.health)),
        subtitle: "Keep body, trigger and donor levels",
        graph: Some(GraphSpec::full(g)),
        statuses: &[],
        current: None,
        ended: None,
        wide: r.width() > 600.,
    };
    if matches!(
        card.paint(ui, p, assets, &mut h.inspection, bounds),
        card::Action::Close
    ) {
        h.finish_fusion(None);
        return;
    }
    let row = band(tools, tools.height() - 40., 40.);
    let hint = band(tools, tools.height() - 86., 40.);
    if let Some(item) = inventory.get(h.piece) {
        let mut options = vec![];
        for node in &g.nodes {
            for port in outputs(&node.key).unwrap_or_default() {
                if d.preview(item.id, node.id, port.direction).is_ok() {
                    options.push((node, port.direction));
                }
            }
        }
        let name = card::name(&item.key, item.amount);
        if inventory.len() > 1 {
            if button(
                ui,
                p,
                hint,
                "piece",
                &format!("{} / {} · {name} →", h.piece + 1, inventory.len()),
                true,
            ) {
                h.piece = (h.piece + 1) % inventory.len();
            }
        } else {
            label(ui, p, hint, format!("Place {name}"), t::choice(), 14.);
        }
        if options.is_empty() {
            label(
                ui,
                p,
                row,
                if inventory.len() > 1 {
                    "Tap above to change piece"
                } else {
                    "No slot. Switch or clear."
                },
                t::paper(),
                13.,
            );
        } else {
            let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(row));
            egui::ScrollArea::horizontal()
                .id_salt(("ports", item.id))
                .show(&mut sub, |ui| {
                    let (strip, _) = ui.allocate_exact_size(
                        vec2(row.width().max(options.len() as f32 * 146.), 40.),
                        egui::Sense::hover(),
                    );
                    for (i, (node, dir)) in options.iter().enumerate() {
                        let arrow = crate::rules::dir_arrow(*dir);
                        let (_, who) = captions::words(&node.key, *dir);
                        let rect = column(strip, i, options.len());
                        let id = format!("place-{}-{dir:?}", node.key);
                        let resp = theme::hit(ui, p, &id, rect, egui::Sense::click());
                        theme::panel(ui, rect, t::bg(), t::rule_line(), t::corner());
                        theme::focus_ring(ui, rect, t::corner(), &resp);
                        label(
                            ui,
                            p,
                            band(rect, 1., 19.),
                            format!("{} {arrow}", display_name(&node.key)),
                            t::paper(),
                            13.,
                        );
                        label(ui, p, band(rect, 20., 18.), who, t::quiet(), 12.);
                        if resp.clicked() {
                            place = Some((item.id, node.id, *dir));
                        }
                    }
                });
        }
    } else if state == Completion::Complete {
        label(ui, p, hint, "All abilities placed", t::paper(), 14.);
        if button(ui, p, row, "confirm", "Fuse", true) {
            let graph = g.clone();
            h.finish_fusion(Some(graph));
            return;
        }
    }
    if let Some((id, parent, dir)) = place {
        d.place(id, parent, dir).unwrap();
        h.piece = 0;
    }
}

pub(super) fn battle(ui: &mut Ui, p: &mut Probe, h: &mut Host, r: Rect) {
    let rec = h.run.last().unwrap();
    let i = h.run.beat();
    let n = rec.report().frames.len();
    let (beat, frame) = rec.at(i).unwrap();
    let verdict = match rec.report().winner {
        Some(0) => "Victory",
        Some(_) => "Defeat",
        None => "Draw",
    };
    label(
        ui,
        p,
        band(r, 0., 40.),
        format!("{verdict} · Turn {} · Beat {} / {n}", frame.turn, i + 1),
        t::choice(),
        17.,
    );
    let mut body = r;
    body.min.y += 44.;
    body.max.y -= 54.;
    for (side, team) in rec.teams().iter().enumerate() {
        let col = column(body, side, 2);
        label(
            ui,
            p,
            band(col, 0., 32.),
            if side == 0 { "Your team" } else { "Opponent" },
            t::quiet(),
            14.,
        );
        for (j, u) in team.iter().enumerate() {
            let hp = beat
                .hp
                .iter()
                .find(|(id, _)| *id == u.graph.owner)
                .map_or(0, |(_, n)| *n);
            label(
                ui,
                p,
                band(col, 34. + 30. * j as f32, 28.),
                format!("{} · {hp} HP", u.body.hero),
                theme::key_ink(entry(&u.body.hero).ability),
                14.,
            );
        }
    }
    let row = band(r, r.height() - 40., 40.);
    if button(ui, p, column(row, 0, 4), "rewind", "Replay", true) {
        h.seek(0);
    }
    if button(ui, p, column(row, 1, 4), "prev", "←", i > 0) {
        h.seek(i - 1);
    }
    if button(ui, p, column(row, 2, 4), "next", "→", i + 1 < n) {
        h.seek(i + 1);
    }
    if button(
        ui,
        p,
        column(row, 3, 4),
        "exit",
        if h.run.phase() == Phase::Battle {
            "Settle"
        } else {
            "Back"
        },
        true,
    ) {
        h.exit_battle();
    }
}

//! Only the displayed wave is read. Never flatten a whole replay for the HUD.
use super::*;
use arena_core::constellation::Event;
use bevy_egui::egui::{self, RichText};

// A trigger and its effects share a wave. Only explain a missing target
// when the cause and the preceding settlement identify it unambiguously.
fn activation(f: &Fixture, i: usize, e: &Event) -> String {
    use arena_core::constellation::Direction;
    if f.beats()[i].waves[0]
        .iter()
        .any(|child| child.cause == Some(e.id) && child.source == e.source)
    {
        return String::new();
    }
    let unknown = "Triggered · no follow-up recorded";
    let graph = f.graph(e.source);
    let Some(previous) = i.checked_sub(1).map(|j| &f.beats()[j]) else {
        return unknown.into();
    };
    let Some(hit) = previous
        .waves
        .iter()
        .flatten()
        .find(|hit| Some(hit.id) == e.cause)
    else {
        return unknown.into();
    };
    let root = &graph.nodes[0];
    if root.key == "wound"
        && e.node == Some(root.id)
        && let Some(attacker) = f.report.details[&hit.id].actor
        && previous.hp.contains(&(attacker, 0))
        && graph
            .nodes
            .iter()
            .any(|n| n.parent == Some((root.id, Direction::Left)) && n.key == "shot")
    {
        return format!("No Missile · attacker #{} fell", attacker.0);
    }
    unknown.into()
}

pub(super) fn change(f: &Fixture, i: usize, e: &Event) -> String {
    let d = &f.report.details[&e.id];
    let absorbed: u32 = e.consumed.iter().map(|c| u32::from(c.absorbed)).sum();
    match d.kind {
        Kind::Strike | Kind::Hit | Kind::Plague | Kind::Fatigue | Kind::Sacrifice => {
            let damage = u32::from(e.hp_delta.unsigned_abs()) + absorbed;
            let block = if absorbed > 0 {
                format!(" · {absorbed} blocked")
            } else {
                String::new()
            };
            let excess = e.hp_delta.unsigned_abs().saturating_sub(d.hp_lost);
            let mut line = format!("{damage} damage{block} · {} HP lost", d.hp_lost);
            if excess > 0 {
                line += &format!(" · {excess} overkill");
            }
            line
        }
        Kind::Steal if e.hp_delta <= 0 => format!("Stole {} HP", d.hp_lost),
        Kind::Heal | Kind::Revive | Kind::Steal => format!("+{} HP", e.hp_delta),
        Kind::Death => d.actor.map_or_else(
            || "No killer".into(),
            |u| format!("Killed by {}", f.unit(u).hero_name),
        ),
        Kind::Activate => activation(f, i, e),
        Kind::Prevent => "Silence stopped trigger".into(),
        Kind::Displaced => "Changed position".into(),
        _ => String::new(),
    }
}

pub(super) fn summary(f: &Fixture, i: usize, id: SourceId) -> String {
    let events = &f.beats()[i].waves[0];
    let hits = events
        .iter()
        .filter(|e| {
            e.target == id && (e.hp_delta != 0 || e.consumed.iter().any(|c| c.absorbed > 0))
        })
        .map(|e| {
            let actor = f.report.details[&e.id].actor.unwrap_or(e.source);
            let name = f.unit(actor).hero_name;
            if e.hp_delta == 0 {
                format!("{name} blocked")
            } else {
                format!("{name} {:+}", e.hp_delta)
            }
        })
        .collect::<Vec<_>>();
    if hits.len() > 1 {
        let line = hits.join("  →  ");
        return if line.chars().count() <= 28 {
            line
        } else {
            format!("{} changes · see Log", hits.len())
        };
    }
    events
        .iter()
        .filter(|e| e.target == id)
        .map(|e| change(f, i, e))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
        .replace("damage", "hit")
}

pub(super) fn paint(
    ui: &mut Ui,
    s: &mut Session,
    p: &mut Probe,
    screen: Rect,
    m: &BattleMoment,
) -> Rect {
    // Hide the controls under the modal and absorb clicks outside it.
    ui.painter().rect_filled(screen, 0., Color32::BLACK);
    ui.interact(screen, ui.id().with("log-backdrop"), Sense::click());
    let rect = Rect::from_center_size(screen.center(), screen.size().min(vec2(490., 580.)))
        .shrink(tokens::hud_gap());
    theme::panel(
        ui,
        rect,
        tokens::inspect_card_bg(),
        tokens::inspect_card_border(),
        tokens::inspect_card_radius(),
    );
    ui.interact(rect, ui.id().with("event-log"), Sense::click());
    let inner = rect.shrink(10.);
    let close = Rect::from_min_size(inner.right_top() - vec2(40., 0.), Vec2::splat(40.));
    if hud_button(
        ui,
        p,
        close,
        "close-inspect",
        "×",
        tokens::battle_ink(),
        true,
    ) {
        close_inspect(s);
    }
    let i = m.beat_index;
    let landed = s.battle.landed(i, m.time);
    let frame = &s.f.report.frames[i];
    let title = format!(
        "Turn {}   ·   {}{}",
        frame.turn,
        s.battle.actions[i].label,
        if landed { "" } else { " · pending" }
    );
    theme::paint_text(
        ui,
        p,
        inner.left_top() + vec2(0., 20.),
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(15.),
        tokens::battle_mint(),
    );
    let list = Rect::from_min_max(inner.min + vec2(0., 44.), inner.max - vec2(0., 22.));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    let mut inspect = None;
    let events = &s.f.beats()[i].waves[0];
    let result = egui::ScrollArea::vertical()
        .id_salt(("trace", s.f.report.replay.id, i))
        .show_rows(&mut child, 94., events.len(), |ui, range| {
            for j in range {
                let e = &events[j];
                let d = &s.f.report.details[&e.id];
                let key = e.node.map(|node| s.f.node(node).key.as_str());
                let name = |id: SourceId| {
                    let unit = s.f.unit(id);
                    let side = if unit.slot.0 == 0 { "Ally" } else { "Enemy" };
                    format!("{side} {} #{}", unit.hero_name, id.0)
                };
                let who = if matches!(d.kind, Kind::Fatigue) {
                    "Arena".into()
                } else {
                    name(e.source)
                };
                let kind = match d.kind {
                    Kind::Prevent => "Prevent".into(),
                    Kind::Death => "Death".into(),
                    Kind::Displaced => "Move".into(),
                    _ => key.map_or_else(
                        || format!("{:?}", d.kind),
                        |k| rules::display_name(k).to_string(),
                    ),
                };
                let ink = key.map_or(tokens::battle_ink(), theme::key_ink);
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 94.), Sense::hover());
                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(r));
                row.spacing_mut().item_spacing = vec2(4., 2.);
                row.label(
                    RichText::new(format!("{}   {kind}  →  {}", e.id.0, name(e.target)))
                        .color(ink)
                        .strong(),
                );
                if !landed {
                    row.label("In progress");
                    continue;
                }
                let mut origin = format!("From {who}");
                if let Some(actor) = d.actor.filter(|&v| {
                    v != e.source && matches!(d.kind, Kind::Hit | Kind::Steal | Kind::Strike)
                }) {
                    origin += &format!(" · by {}", name(actor));
                }
                // Resolve consumed marks before settlement, including
                // the last charge that disappeared on this hit.
                let mark = |id: StatusId| {
                    let root = s.battle.actions[i]
                        .spent
                        .iter()
                        .chain(s.battle.actions[i].live.iter())
                        .chain(
                            i.checked_sub(1)
                                .into_iter()
                                .flat_map(|j| s.battle.actions[j].spent.iter()),
                        )
                        .find(|st| st.id == id);
                    root.map_or_else(
                        || format!("mark #{}", id.0),
                        |st| format!("{} #{}", rules::display_name(&s.f.node(st.root).key), id.0),
                    )
                };
                if let Some(app) = d.application {
                    origin += &format!(" · {}", mark(app));
                }
                row.label(RichText::new(origin).color(tokens::battle_sub()));
                let text = change(&s.f, i, e);
                if !text.is_empty() {
                    row.label(RichText::new(text).color(tokens::battle_ink()));
                }
                let marks = e
                    .consumed
                    .iter()
                    .map(|c| format!("{} −{}", mark(c.status), c.charges))
                    .chain(d.granted.iter().map(|&id| format!("Granted {}", mark(id))))
                    .collect::<Vec<_>>();
                if !marks.is_empty() {
                    row.label(marks.join("  "));
                }
                if ui
                    .interact(r, ui.id().with(("event", e.id)), Sense::click())
                    .clicked()
                {
                    inspect = Some(InspectTarget::Unit(e.source));
                }
                ui.painter().hline(
                    r.x_range(),
                    r.bottom(),
                    Stroke::new(1., tokens::rule_line()),
                );
            }
        });
    if result.content_size.y > result.inner_rect.height() {
        let below = result.state.offset.y + result.inner_rect.height() < result.content_size.y - 1.;
        theme::paint_text(
            ui,
            p,
            inner.center_bottom(),
            Align2::CENTER_BOTTOM,
            if below { "Scroll ↓" } else { "Scroll ↑" },
            theme::font_bold(12.),
            tokens::battle_mint(),
        );
    }
    if let Some(target) = inspect {
        open_inspect(s, target, true);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_only_the_missed_missile() {
        let f = Fixture::scenario(true);
        let wave = &f.beats()[1].waves[0];
        let wizard = &wave[0];
        assert_eq!(wizard.source, SourceId(3));
        assert_eq!(change(&f, 1, wizard), "No Missile · Enemy Nurse #11 fell");
        let mut ambiguous = wizard.clone();
        ambiguous.cause = None;
        assert_eq!(
            change(&f, 1, &ambiguous),
            "Triggered · no follow-up recorded"
        );
        // Wizard #14 has an actual Missile, and #3 casts normally next wave.
        assert_eq!(change(&f, 1, &wave[1]), "");
        assert_eq!(change(&f, 2, &f.beats()[2].waves[0][2]), "");
    }
}

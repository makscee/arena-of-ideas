//! Place once per continuous cast, including the next wave's footprint. Rebuild
//! from the start of the turn so seeking backwards gives identical anchors.
use super::*;

impl Cast {
    pub(super) fn graph(&self, f: &Fixture, engine: &BattleEngine, index: usize) -> Graph {
        let full = f.graph(self.source);
        let Some(id) = self.application else {
            return full.clone();
        };
        let st = engine.actions[..index]
            .iter()
            .rev()
            .flat_map(|a| &a.live)
            .find(|st| st.id == id);
        let Some(st) = st else { return full.clone() };
        let mut branch = status_fragment_graph(full, st, false);
        // The bearer may retaliate with an independently granted Thorns in
        // the same wave. Retain its original connection on the Shield tree.
        for n in &full.nodes {
            if self.nodes.contains(&n.id) && !branch.nodes.iter().any(|b| b.id == n.id) {
                if n.parent
                    .is_some_and(|(id, _)| branch.nodes.iter().any(|b| b.id == id))
                {
                    branch.nodes.push(n.clone());
                } else {
                    return full.clone();
                }
            }
        }
        branch
    }
}

struct Panel {
    source: SourceId,
    actor: SourceId,
    area: Rect,
    origin: Pos2,
    step: Vec2,
    radius: f32,
    anchor: Pos2,
}

fn panels(s: &Session, index: usize, field: &Field, area: Rect, side: usize) -> (Vec<Panel>, bool) {
    let actions = &s.battle.actions;
    let start = actions[..=index].iter().rposition(|a| a.strike).unwrap();
    let cfg = &s.battle.settings;
    let mut placed: Vec<Panel> = Vec::new();
    let mut compact = false;
    for (i, action) in actions.iter().enumerate().take(index + 1).skip(start) {
        placed.retain(|p| {
            action
                .casts
                .iter()
                .any(|c| c.actor == p.actor && c.source == p.source)
        });
        let mut casts: Vec<_> = action.casts.iter().collect();
        // At contact a bearer may be about to fire beside the original
        // caster. Reserve both footprints before anchoring the bearer.
        if action.strike
            && let Some(next) = actions.get(i + 1)
        {
            for c in &next.casts {
                if action
                    .casts
                    .iter()
                    .any(|a| a.application.is_some() && a.source == c.actor && a.actor != c.actor)
                {
                    casts.push(c);
                }
            }
        }
        if field.stacked {
            casts.retain(|c| s.f.unit(c.actor).slot.0 == side);
        }
        if field.stacked || s.f.live_record {
            // A new actor may join the same row while its neighbours
            // continue. Reserve its slot before those neighbours settle.
            if let Some(next) = actions.get(i + 1)
                && !next.strike
                && !next.shift
                && casts
                    .iter()
                    .any(|c| next.casts.iter().any(|n| n.actor == c.actor))
            {
                for n in &next.casts {
                    if (!field.stacked || s.f.unit(n.actor).slot.0 == side)
                        && n.application.is_none()
                        && !casts
                            .iter()
                            .any(|c| c.actor == n.actor && c.source == n.source)
                    {
                        casts.push(n);
                    }
                }
            }
        }
        if s.battle.paged {
            let on_page = |id| {
                BattleEngine::in_page(s.battle.sample_unit(s.f.unit(id).slot, s.battle_time).rank)
            };
            casts.retain(|c| on_page(c.actor));
            placed.retain(|p| on_page(p.actor));
        }
        let fixed = placed.len();
        casts.sort_by_key(|c| {
            (
                c.application.is_some(),
                std::cmp::Reverse(s.f.graph(c.source).nodes.len()),
            )
        });
        let simultaneous = casts.len();
        for cast in casts {
            if placed
                .iter()
                .any(|p| p.actor == cast.actor && p.source == cast.source)
            {
                continue;
            }
            let mut graph = cast.graph(&s.f, &s.battle, i);
            let mut medium = simultaneous > 1 || field.stacked;
            for (j, a) in actions.iter().enumerate().skip(i + 1) {
                if a.strike {
                    break;
                }
                let Some(next) = a
                    .casts
                    .iter()
                    .find(|c| c.actor == cast.actor && c.source == cast.source)
                else {
                    break;
                };

                medium |= a.casts.len() > 1;
                let next = next.graph(&s.f, &s.battle, j);
                for n in next.nodes {
                    if !graph.nodes.iter().any(|v| v.id == n.id) {
                        graph.nodes.push(n);
                    }
                }
            }
            let coords = graph::compute_coords(&graph);
            let (lo, hi) = coords
                .values()
                .fold((Vec2::ZERO, Vec2::ZERO), |(lo, hi), &v| {
                    (lo.min(v), hi.max(v))
                });
            let span = hi - lo;
            let unit = s.f.unit(cast.actor);
            let rank = s.battle.sample_unit(unit.slot, action.launch).rank;
            let p = field.rank_pos(unit.slot.0, rank);
            let anchor = pos2(p.x, p.y - field.radius * 1.25);
            let radius = if medium {
                tokens::crowd_radius()
            } else {
                cfg.graph_radius
                    .min((area.height() / 10.).max(tokens::exchange_min_radius()))
            };
            let radius = if field.stacked {
                radius.min(
                    ((area.height() - tokens::crowd_gap() * span.y) / (span.y + 1.) * 0.5)
                        .max(graph::min_circle_px() * 0.5),
                )
            } else {
                radius
            };
            let side = if medium {
                radius + tokens::crowd_gap()
            } else {
                tokens::exchange_right_pad()
            };
            // Spend vertical space on the nodes first, then on captions.
            let min_pitch = radius * 2. + tokens::crowd_gap();
            let spare = (area.height() - radius * 2. - span.y * min_pitch).max(0.);
            let bottom = radius
                + tokens::exchange_name_pad().min(if field.stacked {
                    (spare - tokens::exchange_name_pad()).max(0.)
                } else {
                    spare * 0.5
                });
            let top = radius
                + (spare - (bottom - radius)).min(if medium {
                    tokens::exchange_name_pad()
                } else {
                    tokens::exchange_caption_pad()
                });
            let pitch = if field.stacked && simultaneous <= 2 {
                // In short stacked rows, leave room for active names beside
                // their circles when there is no vertical label space.
                if area.width() + 2. * tokens::lane_margin() >= tokens::wide_layout() {
                    tokens::crowd_pitch() * 2.
                } else {
                    tokens::crowd_pitch() * 1.5
                }
            } else if medium {
                tokens::crowd_pitch()
            } else {
                cfg.graph_pitch
                    .min((anchor.x - side).max(tokens::crowd_pitch() * 1.8))
            };
            let rise = if medium {
                tokens::crowd_pitch()
            } else {
                cfg.graph_rise
            };
            let step = vec2(
                pitch.min((area.width() - side * 2.) / span.x.max(1.)),
                rise.min((area.height() - top - bottom) / span.y.max(1.))
                    .max(min_pitch),
            );
            let size = span * step + vec2(side * 2., top + bottom);
            let rect = Rect::from_min_size(pos2(0., area.bottom() - size.y), size);
            let origin = rect.min + vec2(side, top) - lo * step;
            placed.push(Panel {
                area: rect,
                source: cast.source,
                actor: cast.actor,
                origin,
                step,
                radius,
                anchor,
            });
        }

        // The stems fan out below a single row in formation order. Reserve
        // room to the right for the later units before placing each new tree.
        // Continuing actors keep their exact positions, even across a change
        // between a trigger-only view and their full graph.
        let mut order: Vec<_> = (0..placed.len()).collect();
        order.sort_by(|&a, &b| placed[a].anchor.x.total_cmp(&placed[b].anchor.x));
        let width: f32 = placed.iter().map(|p| p.area.width()).sum();
        compact = action
            .casts
            .iter()
            .map(|c| c.actor)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            >= 4;
        if width > area.width() {
            // Reserve enough columns for nodes that open on the next beat.
            // Only tighten the pitch of new trees, never move an open one.
            let columns: f32 = placed[fixed..]
                .iter()
                .map(|p| (p.area.width() - 2. * (p.radius + tokens::crowd_gap())) / p.step.x)
                .sum();
            if columns > 0. {
                let trim = (width - area.width()) / columns;
                for p in &mut placed[fixed..] {
                    let side = p.radius + tokens::crowd_gap();
                    let ratio = (1. - trim / p.step.x).max(0.);
                    p.origin.x = side + (p.origin.x - side) * ratio;
                    p.area.max.x = side * 2. + (p.area.width() - side * 2.) * ratio;
                    p.step.x *= ratio;
                }
            }
        }
        let total: f32 = placed.iter().map(|p| p.area.width()).sum();
        let gap = ((area.width() - total) / (placed.len().saturating_sub(1).max(1) as f32)).clamp(
            0.,
            (tokens::exchange_label_gap() * 2. - tokens::crowd_gap()).max(0.),
        );
        let mut right = area.right();
        for &j in order.iter().rev() {
            let p = &mut placed[j];
            if j >= fixed {
                p.translate(right - p.area.width());
            }
            right = p.area.left() - gap;
        }
        let mut left = area.left();
        for (rank, j) in order.into_iter().enumerate() {
            let p = &mut placed[j];
            if j >= fixed {
                let x = (p.anchor.x - p.area.width() * 0.5)
                    .min(p.area.left())
                    .max(left);
                p.translate(x - p.area.left());
                // Leave air between neighbouring trigger diamonds when even
                // the compact row has used up the horizontal gutters.
                if compact && gap < tokens::crowd_gap() && rank % 2 == 1 {
                    let rise = (p.step.y * 0.75).min((p.area.top() - area.top()).max(0.));
                    p.area = p.area.translate(vec2(0., -rise));
                    p.origin.y -= rise;
                }
            }
            left = p.area.right() + gap;
        }
    }
    placed.retain(|p| {
        actions[index]
            .casts
            .iter()
            .any(|c| c.actor == p.actor && c.source == p.source)
    });
    (placed, compact)
}

impl Panel {
    fn translate(&mut self, dx: f32) {
        self.area = self.area.translate(vec2(dx, 0.));
        self.origin.x += dx;
    }
}

struct Stem {
    actor: SourceId,
    from: Pos2,
    to: Pos2,
}

impl Stem {
    fn crosses(&self, rect: Rect) -> bool {
        let d = self.to - self.from;
        Rect::from_two_pos(self.from, self.to).intersects(rect)
            && rect.intersects_ray(self.from, d.normalized())
            && rect.intersects_ray(self.to, -d.normalized())
    }
}

// A branch returning from the bearer to its source lights the new stem
// through the existing flight. Derive this from the clock so seeking agrees.
fn handoff(s: &Session, m: &BattleMoment, actor: SourceId) -> f32 {
    let actions = &s.battle.actions;
    let a = &actions[m.beat_index];
    if s.reduced_motion || a.strike || a.land <= a.launch || m.time < a.launch || m.time >= a.land {
        return 0.;
    }
    let previous = &actions[m.beat_index - 1].casts;
    let changed = a.casts.iter().any(|cast| {
        cast.actor == actor
            && previous
                .iter()
                .any(|old| old.source == cast.source && old.actor != actor)
            && !previous.iter().any(|old| old.actor == actor)
    });
    if changed {
        (1. - (m.time - a.launch) / (a.land - a.launch)).sqrt()
    } else {
        0.
    }
}

pub(super) fn paint_exchange(
    ui: &mut Ui,
    probe: &mut Probe,
    s: &mut Session,
    m: &BattleMoment,
    area: Rect,
    field: &Field,
    full_width: bool,
) -> Option<(SourceId, SourceId, String, bool)> {
    if m.active.is_empty() {
        return None;
    }
    let row_area = |side: usize| {
        let mut row = area;
        if field.stacked {
            row.max.y = field.fronts[side].y - field.radius * 1.7;
            if side == 1 {
                row.min.y = field.center.y + tokens::lane_margin();
            }
        }
        row.shrink2(vec2(tokens::lane_margin(), 0.))
    };
    let (mut placed, compact) = panels(s, m.beat_index, field, row_area(0), 0);
    if field.stacked {
        placed.extend(panels(s, m.beat_index, field, row_area(1), 1).0);
    }
    let action = &s.battle.actions[m.beat_index];
    let cfg = &s.battle.settings;
    let mut response = None;
    let mut obstacles = Vec::new();
    let mut titles = Vec::new();
    let mut words = Vec::new();
    let mut stems = Vec::new();
    for mut p in placed {
        let u = s.f.unit(p.actor);
        p.anchor.x = field
            .rank_pos(u.slot.0, s.battle.sample_unit(u.slot, m.time).rank)
            .x;
        let cast = action
            .casts
            .iter()
            .find(|c| c.actor == p.actor && c.source == p.source)
            .unwrap();
        let mut g = cast.graph(&s.f, &s.battle, m.beat_index);
        let coords = graph::compute_coords(&g);
        if compact {
            graph::retain_firing(&mut g, &cast.nodes);
        }
        let mut spec = GraphSpec::full(&g);
        spec.active = &cast.nodes;
        let mut quiet = m.blocking.clone();
        if cast.application.is_some() {
            quiet.extend(cast.nodes.iter().filter(|&&id| s.f.node(id).key == "thorn"));
        }
        spec.quiet_edges = &quiet;
        spec.history = Some((&m.fired, Color32::from_hex(&cfg.waiting).unwrap()));
        spec.show_words = false;
        let mut layout = graph::layout_graph(p.area, &spec);
        layout.step = p.step;
        layout.radius = p.radius;
        layout.origin = p.origin;
        layout.min_grid = Vec2::ZERO;
        // A firing grandchild keeps its cell even when its parent is hidden.
        layout.centers = g
            .nodes
            .iter()
            .map(|n| (n.id, p.origin + coords[&n.id] * p.step))
            .collect();
        let start = probe.node_circles.len();
        let painted =
            graph::paint_graph_with_layout(ui, probe, &mut s.assets, p.area, &spec, layout);
        #[cfg(test)]
        probe.cast_heads.extend(&painted.arrowheads);
        obstacles.extend(painted.arrowheads.iter().map(|r| r.expand(tokens::thin())));
        let circles = &probe.node_circles[start..];
        probe.exchange.extend_from_slice(circles);
        let bottom = circles.iter().map(|(_, _, y, r)| y + r).fold(0., f32::max);
        let x = circles
            .iter()
            .filter(|(_, _, y, r)| *y + *r >= bottom - 0.1)
            .min_by(|a, b| {
                (a.1 - p.anchor.x)
                    .abs()
                    .total_cmp(&(b.1 - p.anchor.x).abs())
            })
            .unwrap()
            .1;
        let from = pos2(x, bottom + tokens::crowd_gap());
        stems.push(Stem {
            actor: p.actor,
            from,
            to: p.anchor,
        });
        #[cfg(test)]
        probe.cast_stems.push((p.actor.0, from, p.anchor));
        for (n, (_, x, y, r)) in g.nodes.iter().zip(circles) {
            if let Some((id, _)) = n.parent {
                let j = g.nodes.iter().position(|v| v.id == id).unwrap();
                obstacles.push(
                    Rect::from_two_pos(pos2(*x, *y), pos2(circles[j].1, circles[j].2))
                        .expand(tokens::thin()),
                );
            }
            let center = pos2(*x, *y);
            obstacles.push(Rect::from_center_size(
                center,
                Vec2::splat(2. * (r + tokens::node_clear())),
            ));
            let hit = Rect::from_center_size(
                center,
                Vec2::splat(tokens::touch_size().min(p.step.min_elem())),
            )
            .intersect(p.area);
            let resp = ui
                .interact(
                    hit,
                    ui.id().with(("cast", p.actor.0, n.id.0)),
                    Sense::click(),
                )
                .on_hover_cursor(bevy_egui::egui::CursorIcon::PointingHand);
            if resp.clicked() || resp.hovered() {
                response = Some((p.actor, p.source, n.key.clone(), resp.clicked()));
            }
            if !cast.nodes.contains(&n.id)
                || rules::entry_spec(&n.key).is_some_and(|e| e.is_trigger)
            {
                continue;
            }
            let color = theme::key_ink(&n.key);
            let text = crate::card::name(&n.key, n.amount);
            titles.push((p.actor, center, *r, color, text));
            if let Some((parent, dir)) = n.parent
                && !quiet.contains(&n.id)
            {
                let j = g.nodes.iter().position(|v| v.id == parent).unwrap();
                let (_, px, py, _) = circles[j];
                let mid = center.lerp(pos2(px, py), 0.5);
                let key = &g.nodes[j].key;
                let word = match key.as_str() {
                    "wound" => "ally hurt",
                    "hurt" => "hurt",
                    "falls" => "ally death",
                    "death" => "death",
                    _ => crate::captions::words(key, dir).0,
                };
                let above = (*x == px && py < *y && cast.application.is_some())
                    .then_some((pos2(px, py), circles[j].3));
                words.push((p.actor, mid, *x == px, above, theme::key_ink(key), word));
            }
        }
    }
    // Use the same clearance before and during hover. Keep captions inside
    // the free flank when the nodes themselves leave room for a compact card.
    let caption_right =
        area.right() - tokens::hud_gap() - compact_inspect_width() - tokens::lane_margin();
    let reserve_card = full_width
        && s.f.live_record
        && !field.stacked
        && area.width() >= tokens::wide_layout()
        && probe
            .exchange
            .iter()
            .all(|(_, x, _, r)| x + r * tokens::active_halo_scale() <= caption_right);
    // Reserve all names before considering optional arrow captions.
    let mut label = |actor: SourceId,
                     at: Pos2,
                     clearance: f32,
                     offsets: &[Vec2],
                     text: &str,
                     font: bevy_egui::egui::FontId,
                     color: Color32| {
        let size = ui
            .painter()
            .layout_no_wrap(text.into(), font.clone(), color)
            .size()
            .ceil();
        let mut bounds = row_area(s.f.unit(actor).slot.0);
        if reserve_card {
            bounds.max.x = caption_right;
        }
        let mut room = bounds.shrink2(size * 0.5);
        // Labels may use the small gutter between the graph and its stem.
        room.max.y += tokens::crowd_gap();
        if !room.is_positive() {
            return false;
        }
        for &offset in offsets {
            let center = at + offset * (size * 0.5 + Vec2::splat(clearance));
            let center = room.clamp(center);
            let rect = Rect::from_center_size(center, size);
            if rect.distance_to_pos(at) + 0.1 >= clearance
                && !obstacles.iter().any(|r| r.intersects(rect))
                && !stems.iter().any(|stem| {
                    stem.actor != actor && stem.crosses(rect.expand(tokens::crowd_gap()))
                })
            {
                // Cross-row projectiles pass behind these labels during flight.
                if field.stacked {
                    ui.painter()
                        .rect_filled(rect.expand(1.), 2., Color32::from_black_alpha(235));
                }
                let painted =
                    theme::paint_text(ui, probe, center, Align2::CENTER_CENTER, text, font, color);
                #[cfg(test)]
                probe.cast_labels.push((actor.0, painted));
                obstacles.push(painted.expand(1.));
                return true;
            }
        }
        false
    };
    for (actor, pos, r, color, name) in titles {
        label(
            actor,
            pos,
            r + 2. * tokens::caption_pair_gap(),
            &[
                Vec2::Y,
                -Vec2::Y,
                -Vec2::X,
                Vec2::X,
                vec2(-1., 1.),
                Vec2::splat(1.),
                vec2(1., -1.),
                Vec2::splat(-1.),
            ],
            &name,
            theme::font_bold(cfg.label_size),
            color,
        );
    }
    for (actor, mid, vertical, above, color, word) in words {
        // A bearer can have multiple adjacent reactions. Keep the condition
        // over its own status instead of over the neighbouring branch.
        let font = theme::font_regular(tokens::exchange_small_font());
        if let Some((parent, radius)) = above
            && label(
                actor,
                parent,
                radius + tokens::caption_pair_gap(),
                &[-Vec2::Y],
                word,
                font.clone(),
                color,
            )
        {
            continue;
        }
        let v = if vertical { -Vec2::X } else { -Vec2::Y };
        label(
            actor,
            mid,
            tokens::caption_pair_gap(),
            &[v, -v, v * 1.5, v * -1.5, v * 2., v * -2.],
            word,
            font,
            color,
        );
    }
    for Stem { actor, from, to } in stems {
        let flash = handoff(s, m, actor);
        let color = theme::with_alpha(theme::muted(), tokens::inactive_unit_alpha())
            .lerp_to_gamma(theme::text(), flash);
        let delta = to - from;
        for i in 0..(delta.length() / tokens::crowd_gap()) as usize {
            let at = from + delta.normalized() * i as f32 * tokens::crowd_gap();
            if !obstacles
                .iter()
                .any(|r| r.expand(tokens::crowd_gap()).contains(at))
            {
                ui.painter()
                    .circle_filled(at, tokens::thin() * (1. + 0.5 * flash), color);
            }
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
    use std::collections::BTreeMap;

    #[test]
    fn stems_clear_other_trees_and_continuing_nodes_stay_put() {
        for (w, h) in [
            (568., 320.),
            (720., 390.),
            (320., 568.),
            (375., 667.),
            (390., 720.),
            (960., 600.),
            (1280., 760.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let ctx = Context::default();
            let raw = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(raw.clone(), theme::ensure_fonts);
            for case in ["wound", "crowd"] {
                let mut s = Session::new(case, "");
                let mut last = BTreeMap::new();
                for beat in 0..s.f.beats().len() {
                    s.battle_time = s.battle.beat_focus_time(beat);
                    let mut probe = Probe::default();
                    let _ = ctx.run(raw.clone(), |ctx| {
                        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                            probe = Probe::default();
                            probe.push_panel(screen);
                            show_battle(ui, &mut s, &mut probe, screen);
                        });
                    });
                    let at = format!("{case} {w} beat {}", beat + 1);
                    assert_eq!(
                        probe.cast_stems.len(),
                        s.battle.actions[beat].casts.len(),
                        "{at}"
                    );
                    for (_, label) in &probe.cast_labels {
                        assert!(
                            probe.cast_heads.iter().all(|head| !head.intersects(*label)),
                            "{at} caption crosses arrowhead"
                        );
                    }
                    for (i, (k, x, y, r)) in probe.exchange.iter().enumerate() {
                        assert!(screen.contains(pos2(*x, *y)), "{at} {k} offscreen");
                        for (other, xx, yy, rr) in &probe.exchange[..i] {
                            assert!((x - xx).hypot(y - yy) >= r + rr, "{at} {k} covers {other}");
                        }
                        for (id, l, t, bottom_x, b) in &probe.control_rects {
                            let rect = Rect::from_min_max(pos2(*l, *t), pos2(*bottom_x, *b));
                            assert!(
                                rect.distance_to_pos(pos2(*x, *y)) >= *r,
                                "{at} {k} covers {id}"
                            );
                        }
                    }
                    let mut positions = BTreeMap::new();
                    let mut nodes = probe.exchange.iter();
                    for (&(actor, _, _), g) in probe.cast_stems.iter().zip(&probe.graphs) {
                        for (key, x, y, r) in nodes.by_ref().take(g.nodes) {
                            let center = pos2(*x, *y);
                            let id = (actor, key.clone());
                            if let Some(old) = last.get(&id) {
                                assert_eq!(old, &center, "{at} moved {id:?}");
                            }
                            positions.insert(id, center);
                            for &(other, from, to) in &probe.cast_stems {
                                if other == actor {
                                    continue;
                                }
                                let delta = to - from;
                                let along =
                                    ((center - from).dot(delta) / delta.length_sq()).clamp(0., 1.);
                                assert!(
                                    center.distance(from + delta * along) > r + tokens::crowd_gap(),
                                    "{at} line {other} crosses {actor} {key}"
                                );
                            }
                        }
                    }
                    assert!(nodes.next().is_none());
                    for &(actor, from, to) in &probe.cast_stems {
                        assert!(to.y > from.y, "{at} owner {actor}");
                        for &(other, rect) in &probe.cast_labels {
                            if actor == other {
                                continue;
                            }
                            // Test the whole segment, including the spaces between dots.
                            let r = rect.expand(tokens::thin() * 2.);
                            let start = ((r.top() - from.y) / (to.y - from.y)).max(0.);
                            let end = ((r.bottom() - from.y) / (to.y - from.y)).min(1.);
                            if start <= end {
                                let segment =
                                    Rect::from_two_pos(from.lerp(to, start), from.lerp(to, end));
                                assert!(
                                    !segment.intersects(r),
                                    "{at} line {actor} crosses label of {other}"
                                );
                            }
                        }
                    }
                    last = positions;
                }
            }
        }
    }

    #[test]
    fn only_a_change_of_owner_pulses_during_the_flight() {
        let mut s = Session::new("wound", "");
        let last = s.battle.actions.last().unwrap();
        let launch = last.launch;
        let land = last.land;
        let strength = |s: &Session, t| handoff(s, &s.battle.moment_at(t), s.f.build.owner);
        assert_eq!(strength(&s, s.battle.actions[1].launch), 0.);
        assert_eq!(strength(&s, launch), 1.);
        assert!((0.0..1.0).contains(&strength(&s, (launch + land) * 0.5)));
        assert_eq!(strength(&s, land), 0.);
        s.reduced_motion = true;
        assert_eq!(strength(&s, launch), 0.);
    }
}

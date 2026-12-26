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
            .find(|st| st.id == id)
            .expect("carrier application");
        let mut branch = status_fragment_graph(full, st, false);
        // The bearer may retaliate with an independently granted Thorns in
        // the same wave. Retain its original connection on the Shield tree.
        for n in &full.nodes {
            if self.nodes.contains(&n.id) && !branch.nodes.iter().any(|b| b.id == n.id) {
                branch.nodes.push(n.clone());
            }
        }
        branch
    }
}

struct Panel {
    actor: SourceId,
    area: Rect,
    origin: Pos2,
    step: Vec2,
    radius: f32,
    anchor: Pos2,
}

fn panels(s: &Session, index: usize, field: &Field, area: Rect) -> Vec<Panel> {
    let actions = &s.battle.actions;
    let start = actions[..=index].iter().rposition(|a| a.strike).unwrap();
    let cfg = &s.battle.settings;
    let mut placed: Vec<Panel> = Vec::new();
    let gap = tokens::crowd_gap();
    for (i, action) in actions.iter().enumerate().take(index + 1).skip(start) {
        placed.retain(|p| action.casts.iter().any(|c| c.actor == p.actor));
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
        casts.sort_by_key(|c| {
            (
                c.application.is_some(),
                std::cmp::Reverse(s.f.graph(c.source).nodes.len()),
            )
        });
        let simultaneous = casts.len();
        for cast in casts {
            if placed.iter().any(|p| p.actor == cast.actor) {
                continue;
            }
            let mut graph = cast.graph(&s.f, &s.battle, i);
            let mut medium = simultaneous > 1;
            for (j, a) in actions.iter().enumerate().skip(i + 1) {
                if a.strike {
                    break;
                }
                let Some(next) = a.casts.iter().find(|c| c.actor == cast.actor) else {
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
            let side = if medium {
                radius + tokens::exchange_label_gap()
            } else {
                tokens::exchange_right_pad()
            };
            let top = radius
                + if medium {
                    tokens::exchange_name_pad()
                } else {
                    tokens::exchange_caption_pad()
                };
            let bottom = radius + tokens::exchange_name_pad();
            let pitch = if medium {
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
                rise.min((area.height() - top - bottom) / span.y.max(1.)),
            );
            let size = span * step + vec2(side * 2., top + bottom);
            let x = anchor
                .x
                .clamp(area.left() + size.x / 2., area.right() - size.x / 2.);
            let mut xs = vec![
                x,
                area.center().x,
                area.left() + size.x / 2.,
                area.right() - size.x / 2.,
            ];
            let mut ys = vec![area.bottom(), area.top() + size.y];
            for r in &placed {
                // Short neighbours share a column when a second tier keeps
                // them nearer their launch points.
                xs.extend([
                    r.area.left() - gap - size.x / 2.,
                    r.area.right() + gap + size.x / 2.,
                ]);
                ys.extend([r.area.top() - gap, r.area.bottom() + gap + size.y]);
            }
            let mut best = None;
            for &y in &ys {
                for &cx in &xs {
                    let r = Rect::from_center_size(pos2(cx, y - size.y / 2.), size);
                    if !area.expand(0.1).contains_rect(r)
                        || placed.iter().any(|p| p.area.expand(gap / 2.).intersects(r))
                    {
                        continue;
                    }
                    let crossing = placed
                        .iter()
                        .any(|p| (cx - p.area.center().x) * (anchor.x - p.anchor.x) < 0.);
                    let cost = (cx - x).abs()
                        + (area.bottom() - y) * 0.45
                        + if crossing { area.width() } else { 0. };
                    if best.is_none_or(|(c, _)| cost < c) {
                        best = Some((cost, r));
                    }
                }
            }
            let rect = best.map_or_else(
                || Rect::from_center_size(pos2(x, area.center().y), size),
                |v| v.1,
            );
            let origin = rect.min + vec2(side, top) - lo * step;
            placed.push(Panel {
                area: rect,
                actor: cast.actor,
                origin,
                step,
                radius,
                anchor,
            });
        }
    }
    placed.retain(|p| actions[index].casts.iter().any(|c| c.actor == p.actor));
    placed
}

pub(super) fn paint_exchange(
    ui: &mut Ui,
    probe: &mut Probe,
    s: &mut Session,
    m: &BattleMoment,
    area: Rect,
    field: &Field,
) -> Option<(SourceId, String, bool)> {
    if m.active.is_empty() {
        return None;
    }
    let panels = panels(
        s,
        m.beat_index,
        field,
        area.shrink2(vec2(tokens::lane_margin(), 0.)),
    );
    let action = &s.battle.actions[m.beat_index];
    let cfg = &s.battle.settings;
    let mut response = None;
    let mut obstacles = Vec::new();
    let mut titles = Vec::new();
    let mut words = Vec::new();
    let mut stems = Vec::new();
    for p in panels {
        let cast = action.casts.iter().find(|c| c.actor == p.actor).unwrap();
        let mut g = cast.graph(&s.f, &s.battle, m.beat_index);
        if action.casts.len() >= 4 {
            let root = g.nodes[0].id;
            g.nodes
                .retain(|n| n.id == root || cast.nodes.contains(&n.id));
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
        spec.edge_captions = false;
        let mut layout = graph::layout_graph(p.area, &spec);
        layout.step = p.step;
        layout.radius = p.radius;
        layout.origin = p.origin;
        layout.min_grid = Vec2::ZERO;
        let start = probe.node_circles.len();
        graph::paint_graph_with_layout(ui, probe, &mut s.assets, p.area, &spec, layout);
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
        stems.push((pos2(x, bottom + tokens::crowd_gap()), p.anchor));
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
                response = Some((p.actor, n.key.clone(), resp.clicked()));
            }
            if !cast.nodes.contains(&n.id)
                || rules::entry_spec(&n.key).is_some_and(|e| e.is_trigger)
            {
                continue;
            }
            let color = theme::key_ink(&n.key);
            let text = crate::card::name(&n.key, n.amount);
            titles.push((center, *r, color, text));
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
                    _ => crate::captions::words(key, dir).0,
                };
                words.push((mid, *x == px, color, word));
            }
        }
    }
    // Reserve all names before considering optional arrow captions.
    let mut label = |at: Pos2,
                     offsets: &[Vec2],
                     text: &str,
                     font: bevy_egui::egui::FontId,
                     color: Color32| {
        let size = ui
            .painter()
            .layout_no_wrap(text.into(), font.clone(), color)
            .size()
            .ceil();
        for &offset in offsets {
            let center = at + offset * (size * 0.5 + Vec2::splat(tokens::caption_pair_gap()));
            let center = area
                .shrink2(size * 0.5 + vec2(tokens::lane_margin(), 0.))
                .clamp(center);
            let rect = Rect::from_center_size(center, size);
            if !obstacles.iter().any(|r| r.intersects(rect)) {
                obstacles.push(
                    theme::paint_text(ui, probe, center, Align2::CENTER_CENTER, text, font, color)
                        .expand(1.),
                );
                break;
            }
        }
    };
    for (pos, r, color, name) in titles {
        let d = 1. + r / (cfg.label_size * 0.5);
        let h = 1. + r / (name.len() as f32 * cfg.label_size * 0.3);
        label(
            pos,
            &[
                vec2(0., d),
                vec2(0., -d),
                vec2(-h, 0.),
                vec2(h, 0.),
                vec2(-h, d),
                vec2(h, d),
                vec2(h, -d),
                vec2(-h, -d),
            ],
            &name,
            theme::font_bold(cfg.label_size),
            color,
        );
    }
    for (mid, vertical, color, word) in words {
        let v = if vertical { Vec2::X } else { -Vec2::Y };
        label(
            mid,
            &[v, -v],
            word,
            theme::font_regular(tokens::exchange_small_font()),
            color,
        );
    }
    for (from, to) in stems {
        let delta = to - from;
        for i in 0..(delta.length() / tokens::crowd_gap()) as usize {
            let at = from + delta.normalized() * i as f32 * tokens::crowd_gap();
            if !obstacles
                .iter()
                .any(|r| r.expand(tokens::crowd_gap()).contains(at))
            {
                ui.painter().circle_filled(
                    at,
                    tokens::thin(),
                    theme::with_alpha(theme::muted(), tokens::inactive_unit_alpha()),
                );
            }
        }
    }
    response
}

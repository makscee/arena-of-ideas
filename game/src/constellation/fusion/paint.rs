use super::*;
use theme::with_alpha as fade;

fn icon(
    ui: &Ui,
    assets: &mut theme::AssetCache,
    p: &mut Probe,
    k: &str,
    at: Pos2,
    r: f32,
    alpha: f32,
) {
    tree::icon(
        ui,
        p,
        assets,
        k,
        at,
        r,
        graph::NodeStyle {
            compact: false,
            filled: false,
            live: false,
            spent: false,
            use_colour: true,
            color: theme::key_color(k),
            idle: t::tree_idle(),
            alpha,
            global_alpha: alpha,
        },
    );
}
fn animated(s: &Workspace, key: &str, to: Pos2, now: f64) -> Pos2 {
    if let Some((then, from)) = &s.editor.settle
        && let Some(start) = from.get(key)
    {
        let f = ((now - then) as f32 / t::settle_time()).clamp(0., 1.);
        return start.lerp(to, 1. - (1. - f).powi(3));
    }
    to
}
fn focus_path(nodes: &[PlacedNode], k: &str) -> Vec<String> {
    let Some(mut n) = nodes.iter().find(|n| n.key == k) else {
        return vec![];
    };
    let mut keys = nodes
        .iter()
        .filter(|v| v.parent.is_some_and(|(i, _)| i == n.index))
        .map(|n| n.key.clone())
        .collect::<Vec<_>>();
    keys.push(n.key.clone());
    while let Some((parent, _)) = n.parent {
        n = &nodes[parent];
        keys.push(n.key.clone());
    }
    keys
}
impl Board {
    pub(super) fn paint(
        &self,
        ui: &mut Ui,
        s: &mut Workspace,
        assets: &mut theme::AssetCache,
        p: &mut Probe,
        now: f64,
    ) {
        let grid = &self.grid;
        let page = &self.page;
        let gesture = s.drag.as_ref().filter(|d| d.active);
        let home = gesture.is_some_and(at_home);
        let drag = gesture.filter(|_| !home).cloned();
        let key = drag.as_ref().map(|d| d.key.as_str());
        let target = drag.as_ref().and_then(|d| self.snap(d));
        let proposal = key.zip(target.as_ref()).map(|(k, t)| self.change(k, t));
        let invalid = proposal.as_ref().and_then(|r| r.as_ref().err());
        let preview = proposal.as_ref().and_then(|r| r.as_ref().ok());
        let swap = matches!(target, Some(Target::Board(_))) && preview.is_some();
        let shelving = key.is_some_and(|k| self.d.contains_key(k)) && target.is_none();
        let rest = key.map_or_else(|| self.d.clone(), |k| self.detached(k));
        let shown = preview.unwrap_or(if invalid.is_some() { &self.d } else { &rest });
        let g = &s.graph(shown);
        let nodes = shown.placed_unchecked();
        let (open, mut blocked) = shown.open_and_blocked();
        blocked.retain(|b| {
            nodes[b.parent]
                .parent
                .is_none_or(|(i, _)| nodes[i].key != b.blocker_key)
        });
        let falling = if preview.is_some() {
            self.d.falling(shown)
        } else {
            Vec::new()
        };
        let base = &s.fusion;
        let impossible = base.completion() == Completion::Impossible;
        let preview_impossible = preview.is_some() && {
            let remaining = s
                .pieces
                .iter()
                .filter(|n| !shown.contains_key(&n.key))
                .cloned()
                .collect::<Vec<_>>();
            arena_core::constellation::graph::completion(g, &remaining)
                == Ok(Completion::Impossible)
        };
        let doomed = self
            .shelf
            .iter()
            .copied()
            .filter(|k| {
                impossible
                    && !self.d.open_and_blocked().0.iter().any(|o| {
                        base.preview(s.node(k).id, s.node(&o.parent_key).id, o.dir)
                            .is_ok()
                    })
            })
            .collect::<Vec<_>>();
        let hover = ui
            .input(|i| i.pointer.hover_pos())
            .and_then(|pos| self.hit(pos, None))
            .and_then(|t| match t {
                Target::Board(k) | Target::Item(k) => Some(k.as_str()),
                _ => None,
            });
        let picked = s.picked.clone();
        let selected = s.selected_node.clone();
        let mut focus = if drag.is_none() {
            picked.as_deref().or(selected.as_deref()).or(hover)
        } else {
            None
        };
        let replay = focus == Some(&self.d.trigger)
            && (self.shelf.is_empty() || !open.iter().any(|o| o.parent == 0));
        if replay {
            focus = None;
        }
        if key.is_some()
            || s.editor
                .playback
                .is_some_and(|(_, looping)| looping && !replay)
            || picked.is_some()
        {
            s.editor.playback = None;
        }
        if replay && s.editor.playback.is_none() {
            s.editor.playback = Some((now, true));
        }
        let mut active = vec![];
        let mut view = tree::View {
            blocked: &blocked,
            ..Default::default()
        };
        if let Some((time, looping)) = s.editor.playback {
            let branches;
            let groups = if s.guided {
                s.editor.preview.waves(g)
            } else {
                branches = crate::read::card_groups(g);
                &branches
            };
            let elapsed = ((now - time) / t::tree_replay() as f64) as f32;
            let index = (elapsed + 1. - t::tree_replay_first()).floor() as usize;
            if elapsed > groups.len() as f32 + 1.6 {
                s.editor.playback = looping.then_some((now, true));
            } else if elapsed >= 0. && index < groups.len() {
                active.extend(groups[index].iter().map(|&i| g.nodes[i].id));
                view.future.extend(
                    groups[index + 1..]
                        .iter()
                        .flatten()
                        .map(|&i| nodes[i].key.clone()),
                );
            }
            focus = None;
            ui.ctx().request_repaint();
        }
        let mut keep = focus.map(|k| focus_path(&nodes, k)).unwrap_or_default();
        if !keep.is_empty() && focus != Some(&shown.trigger) {
            keep.extend(
                blocked
                    .iter()
                    .filter(|b| Some(b.parent_key.as_str()) == focus)
                    .map(|b| b.blocker_key.clone()),
            );
            view.dim = nodes
                .iter()
                .filter(|n| !keep.contains(&n.key))
                .map(|n| n.key.clone())
                .collect();
        }
        let spots = rest.open_and_blocked().0;
        view.carry = key.or(picked.as_deref());
        if drag.is_none() && picked.is_some() {
            view.spots = &self.slots;
        }
        if drag.is_some() && target.is_none() {
            view.spots = &spots;
        }
        if invalid.is_some() && matches!(target, Some(Target::Port(_))) {
            view.spots = &spots;
        } else if let Some(Target::Port(o)) = &target {
            view.alternate = spots.iter().find(|q| q.x == o.x && q.y == o.y && *q != o);
            if view.alternate.is_some() {
                view.spots = &spots;
            }

            view.positions
                .insert(key.unwrap().into(), grid.slot(o, &spots).center());
        }
        if let Some(k) = view.carry {
            view.incompatible = view
                .spots
                .iter()
                .filter(|o| self.d.move_branch(k, &o.parent_key, o.dir).is_err())
                .cloned()
                .collect();
        }
        view.snapped = preview.is_some();
        view.focus = if view.snapped { key } else { focus };
        view.hide = invalid.and(key);
        if invalid.is_some()
            && let Some(Target::Board(other)) = &target
        {
            view.rejected = Some(other);
        }
        if s.editor
            .settle
            .as_ref()
            .is_some_and(|(then, _)| now - then >= t::settle_time() as f64)
            || drag.is_some()
        {
            s.editor.settle = None;
        }
        if s.editor.settle.is_some() {
            ui.ctx().request_repaint();
            for n in &nodes {
                view.positions
                    .insert(n.key.clone(), animated(s, &n.key, grid.at(n.x, n.y), now));
            }
        }
        let mut spec = graph::GraphSpec::full(g);
        spec.active = &active;
        let mut scene = tree::paint(ui, p, assets, &spec, grid, &view);
        if let Some(k) = key
            && self.d.contains_key(k)
            && !swap
            && (invalid.is_some() || shown != &self.d)
        {
            let at = self
                .targets
                .iter()
                .find(|(t, _)| matches!(t,Target::Board(v) if v==k))
                .unwrap()
                .1
                .center();
            tree::dotted(ui, at, grid.radius, fade(theme::key_color(k), 0.6), true);
        }
        let moving = self.d.falling(&rest);
        s.editor.left = s.pieces.len() - shown.edges.len();
        let mut note = if shelving {
            if moving.len() > 1 {
                format!("let go to shelve {}", moving.len())
            } else {
                "let go to shelve".into()
            }
        } else if !falling.is_empty() {
            format!(
                "Shelves {}",
                falling
                    .iter()
                    .map(|k| display_name(k))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            String::new()
        };
        if page.size == 2
            && let Some(Target::Board(other)) = &target
            && let Some(k) = key
            && swap
        {
            for (p, dir, child) in &self.d.edges {
                if !falling.contains(&child.as_str()) || *p == 0 {
                    continue;
                }
                let parent = &self.d.edges[*p - 1].2;
                let new_parent = if parent == other {
                    k
                } else if parent == k {
                    other
                } else {
                    continue;
                };
                if rules::port_spec(new_parent, *dir).is_none() {
                    note += &format!(
                        ": {} has no {}",
                        display_name(new_parent),
                        rules::dir_arrow(*dir)
                    );
                    break;
                }
            }
        }
        if let Some(reason) = invalid.or(s.message.as_ref()) {
            note = reason.clone();
        } else if note.is_empty() && (preview_impossible || (preview.is_none() && impossible)) {
            note = if s.fusion.inventory().iter().any(|n| n.key == "revive")
                && doomed.contains(&"revive")
            {
                "Revive needs a corpse".into()
            } else {
                "No room · move a branch".into()
            };
        }
        if note.is_empty() && s.editor.playback.is_some() && self.shelf.is_empty() {
            note = if s.guided {
                "Example order"
            } else {
                "Branches · timing depends on battle"
            }
            .into();
        }
        if drag.is_some() || !self.shelf.is_empty() || !note.is_empty() {
            let shelf = page.shelf;
            if shelving {
                ui.painter()
                    .rect_filled(shelf, 0., fade(t::gold(), t::tree_shelf_alpha()));
            }
            if nodes.iter().all(|n| {
                let radius = if n.parent.is_none() {
                    grid.diamond
                } else {
                    grid.radius
                };
                grid.at(n.x, n.y).y + radius < shelf.top()
            }) {
                ui.painter().line_segment(
                    [
                        shelf.left_top() + vec2(t::tree_gap(), 0.),
                        shelf.right_top() - vec2(t::tree_gap(), 0.),
                    ],
                    Stroke::new(t::thin(), if shelving { t::gold() } else { t::hover_bg() }),
                );
            }
            if page.size > 0 && !self.shelf.is_empty() {
                let bounds = theme::paint_text(
                    ui,
                    p,
                    shelf.min + vec2(10., 16.),
                    Align2::LEFT_CENTER,
                    "Shelf",
                    theme::font_bold(t::tree_shelf_title()),
                    t::tree_white(),
                );
                scene
                    .moments
                    .push(("shelf".into(), bounds.expand(t::tree_cross())));
            }
            if !note.is_empty() {
                let font = theme::font_bold(t::tree_when()[1]);
                let area = page.board.shrink(t::tree_cross());
                let x = if self.shelf.is_empty() { 10. } else { 64. };
                let dim = ui
                    .painter()
                    .layout(note.clone(), font.clone(), t::gold(), area.width())
                    .size();
                let bounds = if page.size > 0 && dim.x <= shelf.width() - x - 8. && dim.y <= 24. {
                    theme::paint_text(
                        ui,
                        p,
                        shelf.min + vec2(x, 16.),
                        Align2::LEFT_CENTER,
                        note,
                        font,
                        t::gold(),
                    )
                } else if page.size == 0
                    && self.shelf.len() + falling.len() <= 2
                    && dim.x <= shelf.width() - 150.
                    && dim.y <= 24.
                {
                    theme::paint_text(
                        ui,
                        p,
                        shelf.right_top() + vec2(-10., 30.),
                        Align2::RIGHT_CENTER,
                        note,
                        font,
                        t::gold(),
                    )
                } else {
                    // Keep a crowded tray clear. Long lists of displaced children
                    // can use more than one line in the free space on the board.
                    let row = scene.place(
                        area,
                        dim,
                        &[
                            area.center_bottom(),
                            area.right_bottom(),
                            area.left_bottom(),
                        ],
                    );
                    theme::paint_wrapped(ui, p, row.min, area.width(), note, font, t::gold())
                };
                scene.moments.push(("shelf".into(), bounds));
            }
        }
        let mut tray = self.shelf.clone();
        tray.extend(&falling);
        for (i, &k) in tray.iter().enumerate() {
            if key == Some(k) || shown.contains_key(k) {
                continue;
            }
            let at = animated(s, k, page.shelf_cell(i).center(), now);
            let r = t::tree_shelf_radius()[page.size];
            let a = if view.dim.is_empty() {
                1.
            } else {
                t::tree_dim()
            };
            icon(ui, assets, p, k, at, r, a);
            scene.at.insert(k.into(), at);
            if doomed.contains(&k) {
                tree::ring(ui, at, r, t::tree_red());
            } else if falling.contains(&k) || focus == Some(k) {
                tree::ring(
                    ui,
                    at,
                    r,
                    if falling.contains(&k) {
                        t::gold()
                    } else {
                        theme::key_color(k)
                    },
                );
            }
            let label = card::name(k, s.node(k).amount);
            let mut font = theme::font_bold(t::tree_shelf_font()[page.size]);
            let width = ui
                .painter()
                .layout_no_wrap(label.clone(), font.clone(), t::paper())
                .size()
                .x;
            let space = (page.shelf_cell(1).center().x - page.shelf_cell(0).center().x)
                .min(2. * (at.x - page.shelf.left()))
                .min(2. * (page.shelf.right() - at.x));
            font.size *= ((space - 3.) / width).clamp(0.65, 1.);
            let bounds = theme::paint_text(
                ui,
                p,
                at + vec2(0., r + t::tree_ring()),
                Align2::CENTER_TOP,
                label,
                font,
                fade(theme::key_ink(k), a),
            );
            scene
                .icons
                .push((k.into(), page.shelf_cell(i).union(bounds)));
        }
        if let Some(drag) = &drag {
            let k = &drag.key;
            let r = grid.radius;
            if swap {
                let at = scene.at[k];
                let up = scene.labels[k].center().y < at.y;
                let mark = at + vec2(1., if up { 1. } else { -1. }) * r * 0.95;
                ui.painter().circle_filled(
                    mark,
                    t::tree_marker() * t::tree_marker_scale()[page.size],
                    t::gold(),
                );
                ui.painter().text(
                    mark,
                    Align2::CENTER_CENTER,
                    "⇄",
                    theme::font_bold(t::tree_font()[2]),
                    t::bg(),
                );
            } else if preview.is_none() {
                let mut at = tip(drag);
                if let Some(why) = invalid
                    && let Some(Target::Board(other)) = &target
                {
                    let dest = scene.at[other];
                    let delta = at - dest;
                    at = dest
                        + if delta.length() < 4. {
                            vec2(0.75, 0.66)
                        } else {
                            delta.normalized()
                        } * delta.length().max(r * 1.35);
                    tree::ring(ui, dest, r, t::tree_red());
                    let label = if page.size == 2 {
                        format!("Can't swap: {why}")
                    } else {
                        why.clone()
                    };
                    let size = vec2(
                        ui.painter()
                            .layout_no_wrap(
                                label.clone(),
                                theme::font_bold(t::tree_when()[1]),
                                t::tree_red(),
                            )
                            .size()
                            .x
                            + t::tree_gap() * 2.,
                        t::tree_reason_height(),
                    );
                    let rect = Rect::from_center_size(
                        page.board.center(),
                        (page.board.size() - size).max(Vec2::ZERO),
                    );
                    let low = drag.is_touch && dest.y > grid.at(0, 0).y;
                    let center = [
                        if low {
                            dest - vec2(size.x / 2. + r + t::tree_detail_pad(), 0.)
                        } else {
                            dest - vec2(0., r + t::tree_reason_height())
                        },
                        dest + vec2(0., r + 24.),
                        dest - vec2(0., r + 24.),
                        dest - vec2(size.x / 2. + r + 10., 0.),
                        dest + vec2(size.x / 2. + r + 10., 0.),
                    ]
                    .into_iter()
                    .map(|x| rect.clamp(x))
                    .find(|x| {
                        let b = Rect::from_center_size(*x, size);
                        b.distance_to_pos(at) > r * 1.3
                            && (!drag.is_touch || b.distance_to_pos(drag.current_pos) > 24.)
                    })
                    .unwrap_or_else(|| rect.clamp(dest - vec2(0., r + 45.)));
                    theme::panel(
                        ui,
                        Rect::from_center_size(center, size),
                        t::tree_lift(),
                        t::tree_red(),
                        t::tree_marker(),
                    );
                    theme::paint_text(
                        ui,
                        p,
                        center,
                        Align2::CENTER_CENTER,
                        label,
                        theme::font_bold(t::tree_when()[1]),
                        t::tree_red(),
                    );
                } else if moving.len() > 1 {
                    let home = self.d.placed_unchecked();
                    let origin = &home[drag.from_board_idx.unwrap()];
                    let position = |n: &PlacedNode| {
                        at + vec2((n.x - origin.x) as f32, (n.y - origin.y) as f32)
                            * r
                            * t::tree_branch_step()
                    };
                    for n in home
                        .iter()
                        .filter(|n| n.key != *k && moving.contains(&n.key.as_str()))
                    {
                        let c = position(n);
                        ui.painter().line_segment(
                            [c, position(&home[n.parent.unwrap().0])],
                            Stroke::new(t::tree_arrow(), t::tree_grey()),
                        );
                        icon(ui, assets, p, &n.key, c, r * t::tree_child(), 1.);
                        scene.at.insert(n.key.clone(), c);
                    }
                }
                icon(ui, assets, p, k, at, r * t::tree_carried(), 1.);
                scene.at.insert(k.clone(), at);
                if invalid.is_some() {
                    let mark = at + vec2(1., -1.) * r * 0.95;
                    ui.painter()
                        .circle_filled(mark, t::tree_marker() * 0.75, t::tree_red());
                    ui.painter().text(
                        mark,
                        Align2::CENTER_CENTER,
                        "×",
                        theme::font_bold(t::tree_font()[2]),
                        t::tree_white(),
                    );
                }
            }
        }
        if let Some(k) = focus
            && scene.at.contains_key(k)
        {
            let rows = details(
                shown,
                &scene,
                k,
                s.node(k).amount,
                doomed.contains(&k),
                s.pieces.len(),
            );
            callout(ui, p, page, &scene, k, &keep, &rows);
        }
        let arcs = blocked
            .iter()
            .map(|b| (&b.parent_key, rules::dir_code(b.dir), &b.blocker_key))
            .collect::<Vec<_>>();
        s.editor.probe = serde_json::json!({"preview":preview,"shown":shown,"arcs":arcs,"doomed":doomed,
        "impossible":impossible,"preview_impossible":preview_impossible,"graph":g,"drag":drag.is_some() || home,"home":home,"shelving":shelving,"swap":swap,"invalid":invalid,
        "falling":falling,"target":target.map(|t|t.id()),"lit":active,"pitch":[grid.pitch.x,grid.pitch.y],
        "board":[grid.area.left(),grid.area.top(),grid.area.right(),grid.area.bottom()]});
        s.editor.last_positions = scene.at;
    }
}
#[derive(Clone)]
struct Detail {
    arrow: &'static str,
    moment: &'static str,
    text: String,
    color: Color32,
}
impl Detail {
    fn plain(text: String, color: Color32) -> Self {
        Self {
            arrow: "",
            moment: "",
            text,
            color,
        }
    }
    fn gap(&self) -> f32 {
        if self.arrow.is_empty() {
            t::tree_hint_gap()
        } else {
            t::tree_port_gap()
        }
    }
    fn indent(&self, size: f32, ui: &Ui) -> f32 {
        if self.arrow.is_empty() {
            return 0.;
        }
        let mut width = t::tree_port_indent();
        if !self.moment.is_empty() {
            width += ui
                .painter()
                .layout_no_wrap(
                    format!("{} ", self.moment),
                    theme::font_bold(size),
                    self.color,
                )
                .size()
                .x;
        }
        width
    }
    fn font(&self, size: f32) -> bevy_egui::egui::FontId {
        if self.color == t::tree_white() {
            theme::font_bold(size)
        } else {
            theme::font_regular(size)
        }
    }
}

fn details(
    d: &Draft,
    scene: &tree::Scene,
    k: &str,
    n: u16,
    doomed: bool,
    total: usize,
) -> Vec<Detail> {
    let mut rows = Vec::new();
    let on = d.index_of_key(k);
    let summary = if k == d.trigger {
        if d.edges.is_empty() {
            "Starts here".into()
        } else {
            "Can also go".into()
        }
    } else {
        rules::effect_sentence(k, n)
    };
    rows.push(Detail::plain(summary, t::tree_white()));
    if let Some(line) = card::together(
        k,
        d.edges
            .iter()
            .filter(|(p, _, _)| Some(*p) == on)
            .map(|(_, dir, _)| *dir),
    ) {
        rows.push(Detail::plain(line.into(), t::tree_note()));
    }
    if doomed {
        rows.push(Detail::plain("no place left".into(), t::tree_red()));
        return rows;
    }
    let (open, blocked) = d.open_and_blocked();
    for dir in rules::DIRS {
        if rules::port_spec(k, dir).is_none() {
            continue;
        }
        let (text, color) = if let Some(b) =
            blocked.iter().find(|b| b.parent_key == k && b.dir == dir)
        {
            if b.parent != 0 && d.index_of_key(&b.blocker_key) == Some(d.edges[b.parent - 1].0) {
                continue;
            }
            (
                format!("blocked by {}", display_name(&b.blocker_key)),
                t::tree_red(),
            )
        } else if on.is_none() {
            (
                captions::recipient(k, dir, "same unit").into(),
                t::tree_note(),
            )
        } else if d.edges.len() < total && open.iter().any(|o| o.parent_key == k && o.dir == dir) {
            (
                format!("to {}", captions::recipient(k, dir, scene.who[k])),
                t::tree_note(),
            )
        } else {
            continue;
        };
        rows.push(Detail {
            arrow: rules::dir_arrow(dir),
            moment: if k == d.trigger {
                ""
            } else {
                captions::words(k, dir).0
            },
            text,
            color,
        });
    }
    rows
}
fn is_trigger(k: &str) -> bool {
    rules::entry_spec(k).is_some_and(|e| e.is_trigger)
}
fn callout(
    ui: &Ui,
    p: &mut Probe,
    page: &Page,
    scene: &tree::Scene,
    k: &str,
    keep: &[String],
    rows: &[Detail],
) -> Rect {
    let at = scene.at[k];
    let col = if is_trigger(k) {
        t::tree_white()
    } else {
        theme::key_color(k)
    };
    let pad = t::tree_detail_pad();
    let radius = if keep.is_empty() {
        t::tree_shelf_radius()[page.size]
    } else if is_trigger(k) {
        scene.icons[0].1.width() / 2.
    } else {
        t::tree_radius()[page.size]
    };
    let mut area = page.board.shrink(t::tree_cross());
    // Also use vacant shelf space. A tall callout (e.g. Treant) would
    // otherwise cover Revive's only destination and its rescuer label.
    area.max.y = page.shelf.bottom() - t::tree_cross();
    let size = t::tree_hint()[page.size];
    let mut best = Rect::NOTHING;
    let mut score = f32::INFINITY;
    let mut lines = Vec::new();
    let obstacles = scene
        .obstacles()
        .map(|(key, r)| {
            (
                keep.is_empty()
                    || key == "shelf"
                    || is_trigger(key)
                    || keep.iter().any(|a| a == key)
                    || r.top() >= page.shelf.top(),
                r,
            )
        })
        .collect::<Vec<_>>();
    // A clear panel can still point straight through its neighbour on the shelf.
    let crosses_icon = |panel: Rect| {
        let end = panel.shrink(t::tree_cross()).clamp(at);
        let span = Rect::from_two_pos(at, end);
        let dir = (end - at).normalized();
        scene
            .icons
            .iter()
            .any(|(key, icon)| key != k && icon.intersects(span) && icon.intersects_ray(at, dir))
    };
    for columns in [
        if page.size == 2 {
            36
        } else {
            if rows.len() == 1 { 19 } else { 30 }
        },
        20,
        15,
    ] {
        let mut wrapped = Vec::new();
        for row in rows {
            let mut line = row.clone();
            line.text.clear();
            let mut used = if row.arrow.is_empty() {
                0
            } else {
                row.moment.len() + 2
            };
            for word in row.text.split_whitespace() {
                if used + word.chars().count() > columns && !line.text.is_empty() {
                    wrapped.push(line);
                    line = Detail::plain(String::new(), row.color);
                    used = 0;
                }
                if !line.text.is_empty() {
                    line.text.push(' ');
                }
                line.text += word;
                used += word.chars().count() + 1;
            }
            wrapped.push(line);
        }
        let width = wrapped
            .iter()
            .map(|line| {
                let text = ui
                    .painter()
                    .layout_no_wrap(line.text.clone(), line.font(size), line.color)
                    .size()
                    .x;
                text + line.indent(size, ui)
            })
            .fold(0., f32::max);
        let height = size
            + wrapped
                .iter()
                .skip(1)
                .map(|row| size + row.gap())
                .sum::<f32>();
        let dim = vec2(width + (pad + t::thin()) * 2., height + pad * 2.);
        let range = area.shrink2(dim * 0.5);
        if !range.is_positive() {
            continue;
        }
        let step = t::tree_gap();
        for y in 0..=(range.height() / step).ceil() as i32 {
            for x in 0..=(range.width() / step).ceil() as i32 {
                let center = range.clamp(range.min + vec2(x as f32, y as f32) * step);
                let r = Rect::from_center_size(center, dim);
                let gap = r.distance_to_pos(at);
                if gap < radius + pad {
                    continue;
                }
                // Keep the preview anchored even if that means covering a dimmed branch.
                let distance_penalty = if gap <= radius + 60. {
                    0.
                } else if page.size == 0 {
                    // A long stem can reach the empty shelf on a short phone.
                    400.
                } else {
                    3000.
                };
                let mut cost =
                    distance_penalty + gap + at.distance(center) * 0.07 + wrapped.len() as f32 * 2.;
                if is_trigger(k) {
                    cost += (at.x - center.x).abs() * 0.25;
                }
                if cost >= score {
                    continue;
                }
                for (lit, b) in &obstacles {
                    if r.intersects(*b) {
                        cost += if *lit {
                            10000. + r.intersect(*b).area()
                        } else {
                            100. + r.intersect(*b).area()
                        };
                    }
                }
                if cost < score && crosses_icon(r) {
                    cost += 2000.;
                }
                if cost < score {
                    best = r;
                    score = cost;
                    lines.clone_from(&wrapped);
                }
            }
        }
        if score < 85. {
            break;
        }
    }
    if !best.is_positive() {
        return best;
    }
    let end = best.shrink(t::tree_cross()).clamp(at);
    // If the stem would cross the piece's own name, start it beyond the text.
    let dir = (end - at).normalized();
    let mut start = at + dir * radius;
    if let Some(label) = scene.labels.get(k) {
        let padded = label.expand(t::thin());
        let mut point = end;
        while point.distance(end) < at.distance(end) - radius {
            if padded.contains(point) {
                start = point + dir * t::thin();
                break;
            }
            point -= dir;
        }
    }
    if !crosses_icon(best) {
        ui.painter()
            .line_segment([start, end], Stroke::new(t::tree_arrow(), col));
    }
    theme::panel(ui, best, t::tree_lift(), col, t::tree_corner());
    p.push_panel(best);
    let mut at = best.min + vec2(pad + t::thin(), pad + size * 0.5);
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            at.y += size + line.gap();
        }
        if !line.arrow.is_empty() {
            theme::paint_text(
                ui,
                p,
                at,
                Align2::LEFT_CENTER,
                line.arrow,
                theme::font_regular(size),
                t::tree_note(),
            );
            if !line.moment.is_empty() {
                theme::paint_text(
                    ui,
                    p,
                    at + vec2(t::tree_port_indent(), 0.),
                    Align2::LEFT_CENTER,
                    line.moment,
                    theme::font_bold(size),
                    col,
                );
            }
        }
        theme::paint_text(
            ui,
            p,
            at + vec2(line.indent(size, ui), 0.),
            Align2::LEFT_CENTER,
            &line.text,
            line.font(size),
            line.color,
        );
    }
    p.pop_panel();
    best
}

#[cfg(test)]
mod sweep {
    use super::*;
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};

    fn sample(seed: &mut u64) -> Draft {
        let mut pick = |count: usize| {
            *seed = *seed * 16807 % 2147483647;
            (*seed as usize * count) / 2147483647
        };
        let mut d = Draft::empty(if pick(10) < 6 { "wound" } else { "hurt" });
        for _ in 0..2 + pick(4) {
            let mut candidates = Vec::new();
            for o in d.open_and_blocked().0 {
                for k in d.remaining(&STUDY_ABILITIES) {
                    if let Ok(next) = d.attach_single(o.parent, o.dir, k) {
                        candidates.push(next);
                    }
                }
            }
            if candidates.is_empty() {
                break;
            }
            d = candidates.swap_remove(pick(candidates.len()));
        }
        d
    }
    #[derive(Debug, Default)]
    struct Counts {
        trees: usize,
        hovers: usize,
        holds: usize,
        detached: usize,
        distant: usize,
        rim: usize,
        lab: usize,
        off: usize,
        far: usize,
        cover: usize,
        arr: usize,
        hold: usize,
    }
    fn overlaps(a: Rect, b: Rect) -> bool {
        a.intersect(b).size().min_elem() > 2.
    }
    fn check(s: &mut Session, ui: &Ui, page: &Page, d: &Draft, c: &mut Counts) {
        c.trees += 1;
        let nodes = d.placed_unchecked();
        let grid = Grid::editor(page.board, page.size, d, &d.open_and_blocked().0);
        let mut paint = |draft: &Draft, hold: Option<&str>| {
            let mut p = Probe::default();
            p.push_panel(page.screen);
            let e = s.f.editor(draft).unwrap();
            let (open, mut blocked) = draft.open_and_blocked();
            blocked.retain(|b| {
                b.parent == 0
                    || draft.index_of_key(&b.blocker_key) != Some(draft.edges[b.parent - 1].0)
            });
            let view = tree::View {
                blocked: &blocked,
                spots: if hold.is_some() { &open } else { &[] },
                carry: hold,
                ..Default::default()
            };
            let frame = tree::paint(
                ui,
                &mut p,
                &mut s.assets,
                &graph::GraphSpec::full(e.graph()),
                &grid,
                &view,
            );
            if hold.is_none() {
                for n in nodes.iter().skip(1) {
                    let name = card::name(&n.key, s.f.amount_for_key(&n.key, true, false));
                    let (_, x, y, x1, y1, ..) = p.text_rects.iter().find(|r| r.0 == name).unwrap();
                    let rect = Rect::from_min_max(pos2(*x, *y), pos2(*x1, *y1));
                    let at = frame.at[&n.key];
                    assert!(
                        frame.at.iter().all(|(key, pos)| key == &n.key
                            || rect.center().distance(*pos) > rect.center().distance(at)),
                        "{name} nearer another node in {d:?}"
                    );
                    let label = frame.labels[&n.key];
                    assert!(
                        (rect.center().x - at.x).abs() < 0.1
                            || (rect.right() - label.right()).abs() < 0.1,
                        "{name} misaligned in {d:?}"
                    );
                }
            }
            frame
        };
        let scene = paint(d, None);
        let moment_hits = |g: &tree::Scene| {
            let mut hits = 0;
            for (i, (_, r)) in g.moments.iter().enumerate() {
                if g.icons.iter().any(|(_, b)| overlaps(*b, *r))
                    || g.labels.values().any(|b| overlaps(*b, *r))
                    || g.moments[..i].iter().any(|(_, b)| overlaps(*b, *r))
                    || !page.board.expand(0.5).contains_rect(*r)
                {
                    hits += 1;
                }
            }
            hits
        };
        c.arr += moment_hits(&scene);
        for k in STUDY_ABILITIES {
            let rest = if let Some(i) = d.index_of_key(k) {
                if d.edges.iter().any(|(p, _, _)| *p == i) {
                    continue;
                }
                d.remove_branch(i)
            } else {
                d.clone()
            };
            c.holds += 1;
            c.hold += moment_hits(&paint(&rest, Some(k)));
        }
        for (k, r) in &scene.moments {
            let shaft = scene
                .shafts
                .iter()
                .find(|(key, _)| key == k)
                .unwrap()
                .1
                .shrink(t::tree_arrow());
            let gap = shaft.distance_to_pos(r.clamp(shaft.center()));
            if gap > 12.001 {
                c.distant += 1;
            }
        }
        for (k, r) in &scene.labels {
            if k != &d.trigger {
                let at = scene.at[k];
                let own = r.center().distance(at);
                let nearest = scene
                    .at
                    .iter()
                    .all(|(other, pos)| other == k || r.center().distance(*pos) > own);
                let below = nodes
                    .iter()
                    .any(|node| scene.at[&node.key].distance(at + vec2(0., grid.pitch.y)) < 0.1);
                let aligned = (r.center().x - at.x).abs() < 0.1
                    || (below
                        && (t::tree_cross() - 0.1..=t::touch_size() * 0.5 + 0.1)
                            .contains(&(at.x - r.right())));
                let clear = scene.labels.iter().all(|(other, b)| {
                    other == k || !b.intersects(Rect::from_two_pos(at, r.center()))
                });
                if !nearest || !aligned || !clear {
                    c.detached += 1;
                }
            }
            if !page.board.expand(0.5).contains_rect(*r) {
                c.off += 1;
            }
            if scene.icons.iter().any(|(_, b)| overlaps(*b, *r))
                || scene
                    .labels
                    .iter()
                    .any(|(other, b)| other > k && overlaps(*b, *r))
            {
                c.lab += 1;
            }
        }
        assert_eq!(scene.shafts.len(), d.edges.len());
        assert_eq!(scene.labels.len(), nodes.len());
        assert!(grid.radius >= 15.);
        for n in nodes.iter().skip(1) {
            let parent = n.parent.unwrap().0;
            let at = scene.at[&n.key];
            let gap = at.distance(scene.at[&nodes[parent].key])
                - grid.radius
                - if parent == 0 {
                    grid.diamond
                } else {
                    grid.radius
                };
            if gap < 15. {
                c.rim += 1;
            }
            c.hovers += 1;
            let keep = focus_path(&nodes, &n.key);
            let rows = details(
                d,
                &scene,
                &n.key,
                s.f.amount_for_key(&n.key, true, false),
                false,
                STUDY_ABILITIES.len(),
            );
            let mut probe = Probe::default();
            probe.push_panel(page.screen);
            let rect = callout(ui, &mut probe, page, &scene, &n.key, &keep, &rows);
            if !rect.is_positive() || !page.screen.contains_rect(rect) {
                c.off += 1;
            }
            if rect.distance_to_pos(at) - grid.radius > 60. {
                c.far += 1;
            }
            if scene
                .obstacles()
                .any(|(key, b)| keep.iter().any(|k| k == key) && overlaps(rect, b))
            {
                c.cover += 1;
            }
        }
    }

    #[test]
    fn seeded_editor_geometry() {
        let mut seed = 7;
        for (w, h) in [(390., 720.), (960., 600.), (320., 568.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let page = Page::new(screen);
            let mut s = Session::new("fusion", "");
            let ctx = Context::default();
            let input = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(input.clone(), theme::ensure_fonts);
            let mut c = Counts::default();
            for _ in 0..160 {
                let draft = sample(&mut seed);
                let _ = ctx.run(input.clone(), |ctx| {
                    theme::ensure_fonts(ctx);
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        check(&mut s, ui, &page, &draft, &mut c);
                    });
                });
            }
            let mut chain = Counts::default();
            let d = Draft::parse_code("wound L0heal R0shield R2thorn R3expose U4shot").unwrap();
            let _ = ctx.run(input.clone(), |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    check(&mut s, ui, &page, &d, &mut chain);
                });
            });
            println!("{w} chain {chain:?}");
            println!("{w} {c:?}");
            assert_eq!(c.trees, 160);
            for counts in [&c, &chain] {
                assert_eq!(counts.detached + counts.distant, 0, "{w} {counts:?}");
                assert_eq!(
                    counts.lab + counts.arr + counts.hold + counts.cover + counts.off + counts.rim,
                    0,
                    "{w} {counts:?}"
                );
                assert!(
                    counts.far
                        <= if w == 960. {
                            0
                        } else if w == 390. {
                            9
                        } else {
                            24
                        },
                    "{w} {counts:?}"
                );
            }
        }
    }
}

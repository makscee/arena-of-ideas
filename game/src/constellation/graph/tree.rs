//! Readable trees. Reserve the actual icon and shaft footprints first, then
//! anchor words to their shafts and names to their own circles. The trigger
//! caption can use whichever corner remains free.
use super::{
    grid::{Grid, direction},
    *,
};
use crate::{
    captions, card,
    rules::{BlockedSlot, OpenSlot},
};
use bevy_egui::egui::Align2;
use theme::with_alpha as fade;

#[derive(Default)]
pub struct View<'a> {
    pub interactive: bool,
    pub positions: BTreeMap<String, Pos2>,
    pub incompatible: Vec<OpenSlot>,
    pub spots: &'a [OpenSlot],
    pub blocked: &'a [BlockedSlot],
    pub carry: Option<&'a str>,
    pub focus: Option<&'a str>,
    pub dim: Vec<String>,
    pub future: Vec<String>,
    pub snapped: bool,
    pub alternate: Option<&'a OpenSlot>,
    pub rejected: Option<&'a str>,
    pub hide: Option<&'a str>,
}
pub struct Scene {
    pub at: BTreeMap<String, Pos2>,
    pub who: BTreeMap<String, &'static str>,
    pub nodes: Rect,
    pub bounds: Rect,
    pub labels: BTreeMap<String, Rect>,
    pub moments: Vec<(String, Rect)>,
    pub shafts: Vec<(String, Rect)>,
    pub icons: Vec<(String, Rect)>,
    label_gap: f32,
    painted_edges: usize,
}
impl Scene {
    pub fn obstacles(&self) -> impl Iterator<Item = (&str, Rect)> {
        self.icons
            .iter()
            .chain(&self.shafts)
            .map(|(k, r)| (k.as_str(), *r))
            .chain(
                self.moments
                    .iter()
                    .map(|(k, r)| (k.as_str(), r.expand2(vec2(self.label_gap, 0.)))),
            )
            .chain(
                self.labels
                    .iter()
                    .map(|(k, r)| (k.as_str(), r.expand2(vec2(self.label_gap, 0.)))),
            )
    }
    pub(crate) fn place(&self, area: Rect, size: Vec2, choices: &[Pos2]) -> Rect {
        self.place_near(area, size, choices, None)
    }
    fn place_near(&self, area: Rect, size: Vec2, choices: &[Pos2], shaft: Option<Rect>) -> Rect {
        let mut best = Rect::NOTHING;
        let mut cost = f32::INFINITY;
        let mut consider = |c: Pos2, penalty: f32| {
            let center = pos2(
                c.x.clamp(
                    area.left() + size.x / 2.,
                    (area.right() - size.x / 2.).max(area.left() + size.x / 2.),
                ),
                c.y.clamp(
                    area.top() + size.y / 2.,
                    (area.bottom() - size.y / 2.).max(area.top() + size.y / 2.),
                ),
            );
            let r = Rect::from_center_size(center, size);
            if let Some(line) = shaft
                && line.distance_to_pos(r.clamp(line.center())) > t::tree_moment_gap() + 0.001
            {
                return false;
            }
            let mut score = penalty + c.distance(center);
            for (_, b) in self.obstacles() {
                if r.intersects(b) {
                    let overlap = r.intersect(b).size().max(Vec2::ZERO);
                    score += if shaft.is_some() && overlap.min_elem() < 1. {
                        overlap.min_elem()
                    } else if shaft.is_some() {
                        // Balance a tight fit between both adjacent touch targets.
                        500. * overlap.min_elem().powi(2)
                    } else {
                        500. + overlap.x * overlap.y
                    };
                }
            }
            if score < cost {
                best = r;
                cost = score;
            }
            score < 500.
        };
        for (i, c) in choices.iter().enumerate() {
            if consider(*c, i as f32 * t::tree_gap()) {
                return best;
            }
        }
        for step in 1..=24 {
            let d = step as f32
                * if shaft.is_some() {
                    t::thin()
                } else {
                    t::tree_step()
                };
            for c in choices {
                for offset in [
                    vec2(d, 0.),
                    vec2(-d, 0.),
                    vec2(0., d),
                    vec2(0., -d),
                    vec2(d, d),
                    vec2(-d, d),
                    vec2(d, -d),
                    vec2(-d, -d),
                ] {
                    if consider(*c + offset, d) {
                        return best;
                    }
                }
            }
        }
        if !best.is_positive() && shaft.is_some() {
            return self.place(area, size, choices);
        }
        best
    }
}
pub fn ring(ui: &Ui, at: Pos2, r: f32, col: Color32) {
    ui.painter().circle_stroke(
        at,
        r + t::tree_ring(),
        Stroke::new(t::tree_arrow(), fade(col, 0.75)),
    );
}
pub fn dotted(ui: &Ui, at: Pos2, r: f32, col: Color32, empty: bool) {
    let segs = if empty { 16 } else { 12 };
    for i in 0..segs {
        let v = |d| at + Vec2::angled((i as f32 + d) * std::f32::consts::TAU / segs as f32) * r;
        ui.painter().line_segment(
            [v(0.), v(if empty { 0.3 } else { 0.58 })],
            Stroke::new(if empty { 1.5 } else { t::tree_arrow() }, col),
        );
    }
}
pub fn icon(
    ui: &Ui,
    p: &mut Probe,
    assets: &mut AssetCache,
    k: &str,
    at: Pos2,
    r: f32,
    style: NodeStyle,
) -> bool {
    if is_trigger_key(k) {
        let c = fade(theme::key_color(k), style.alpha);
        let width = if style.filled {
            t::tree_stroke()
        } else {
            t::thin()
        };
        let diamond = |r: f32, fill, stroke| {
            let cut = t::tree_corner_cut();
            let corners = [-Vec2::Y, Vec2::X, Vec2::Y, -Vec2::X];
            let points = corners
                .into_iter()
                .flat_map(|u| {
                    let v = vec2(-u.y, u.x);
                    let tip = at + u * (r - cut);
                    [tip - v * cut, at + u * (r - cut * 0.4), tip + v * cut]
                })
                .collect();
            ui.painter()
                .add(Shape::convex_polygon(points, fill, stroke));
        };
        diamond(
            r + t::tree_ring(),
            Color32::TRANSPARENT,
            Stroke::new(width, fade(c, if style.filled { 1. } else { 0.35 })),
        );
        diamond(r, c, Stroke::NONE);
        theme::paint_icon(ui, assets, at, r, k, false, fade(t::bg(), style.alpha));
        p.record_circle(k, at, r / t::tree_diamond());
        style.filled
    } else {
        let (_, filled) = paint_node(ui, p, assets, k, at, r, style);
        if !style.filled {
            ui.painter().circle_stroke(
                at,
                r,
                Stroke::new(t::tree_stroke(), fade(style.color, style.alpha)),
            );
        }
        filled
    }
}
fn measure(ui: &Ui, text: &str, size: f32) -> Vec2 {
    ui.painter()
        .layout_no_wrap(text.into(), theme::font_bold(size), t::tree_white())
        .size()
}
struct Edge<'a> {
    parent: &'a str,
    key: &'a str,
    dir: Direction,
    start: Pos2,
    end: Pos2,
    dashed: bool,
    alpha: f32,
    ink: Color32,
    source: Color32,
}
impl Edge<'_> {
    fn line(&self, ui: &Ui, scene: &mut Scene) {
        let a = self.start;
        let b = self.end;
        let u = (b - a).normalized();
        let col = fade(self.ink, self.alpha);
        let w = if !self.dashed && is_trigger_key(self.parent) {
            t::tree_first()
        } else {
            t::tree_arrow()
        };
        let head = t::tree_head().min(Vec2::splat(a.distance(b) * 0.55));
        let base = b - u * head.x;
        let delta = vec2(-u.y, u.x) * head.y;
        let line = [a, b - u * head.x * 0.5];
        let stroke = Stroke::new(w, col);
        if self.dashed {
            ui.painter().extend(Shape::dashed_line(
                &line,
                stroke,
                t::tree_cross(),
                t::tree_ring(),
            ));
        } else {
            ui.painter().line_segment(line, stroke);
        }
        ui.painter().add(Shape::convex_polygon(
            vec![b, base + delta, base - delta],
            col,
            Stroke::NONE,
        ));
        if !self.dashed {
            scene.painted_edges += 1;
        }
        scene
            .shafts
            .push((self.key.into(), Rect::from_two_pos(a, b).expand(w)));
    }
    fn words(&self, ui: &Ui, p: &mut Probe, scene: &mut Scene, grid: &Grid, view: &View) {
        let at_rest = view.carry.is_none();
        if is_trigger_key(self.parent) {
            return;
        }
        let text = captions::words(self.parent, self.dir).0;
        let size = t::tree_sub()[grid.size];
        let u = direction(self.dir);
        let mid = self.start.lerp(self.end, 0.5)
            - u * if (grid.pitch.x < t::tree_split() || (at_rest && grid.size != 2)) && u.x != 0. {
                0.
            } else {
                t::tree_cross()
            };
        let short = grid.bare
            || (grid.size != 2
                && (u.x != 0. || grid.pitch.y >= t::touch_size() + t::tree_sub()[0] * 2.));
        let parts = if short { text.rsplit_once(' ') } else { None };
        let (first, last) = parts.unwrap_or((text, ""));
        let dim = measure(ui, first, size).max(measure(ui, last, size));
        let color = fade(self.source, self.alpha);
        let gap = t::tree_gap();
        let side = u.x != 0.;
        let split = side
            && !(grid.bare && view.interactive)
            && (!self.dashed || at_rest)
            && short
            && (grid.pitch.x < t::tree_split() || (!grid.bare && at_rest))
            && !last.is_empty();
        let height = if last.is_empty() { dim.y } else { dim.y * 2. };
        let dx = vec2(gap + dim.x * 0.5, 0.);
        // In a narrow inspector the touch targets and selection rings can
        // fill the space between nodes. Keep the two words together just
        // outside the rings, centred over their own arrow.
        let clearance = if grid.bare && view.interactive && side && grid.pitch.x < t::tree_split() {
            grid.radius + t::card_inset() + t::mark_width()
        } else {
            0.
        };
        let dy = vec2(0., height * 0.5 + t::tree_cross() + clearance);
        let positions = if side {
            [mid - dy, mid + dy]
        } else {
            let c = mid + u * t::tree_cross();
            [c + dx, c - dx]
        };
        let area = grid.area;
        let near = (!grid.bare && at_rest).then(|| Rect::from_two_pos(self.start, self.end));
        if split {
            let mid = if let Some(to) = scene.at.get(self.key).filter(|_| near.is_some()) {
                scene.at[self.parent].lerp(*to, 0.5)
            } else {
                mid
            };
            for (sign, word) in [(-1., first), (1., last)] {
                let c = mid + vec2(0., sign * (dim.y * 0.5 + t::tree_cross()));
                let r = scene.place_near(area, measure(ui, word, size), &[c], near);
                theme::paint_text(
                    ui,
                    p,
                    r.center(),
                    Align2::CENTER_CENTER,
                    word,
                    theme::font_bold(size),
                    color,
                );
                scene.moments.push((self.key.into(), r));
            }
        } else {
            let r = scene.place_near(area, vec2(dim.x, height), &positions, near);
            for (i, word) in [first, last]
                .iter()
                .enumerate()
                .filter(|(_, w)| !w.is_empty())
            {
                let y = r.top() + dim.y * (i as f32 + 0.5);
                let (x, align) = if side {
                    (r.center().x, Align2::CENTER_CENTER)
                } else if r.center().x < mid.x {
                    (r.right(), Align2::RIGHT_CENTER)
                } else {
                    (r.left(), Align2::LEFT_CENTER)
                };
                let word_rect = theme::paint_text(
                    ui,
                    p,
                    pos2(x, y),
                    align,
                    *word,
                    theme::font_bold(size),
                    color,
                );
                scene.moments.push((self.key.into(), word_rect));
            }
        }
    }
}

pub fn paint(
    ui: &Ui,
    p: &mut Probe,
    assets: &mut AssetCache,
    spec: &GraphSpec<'_>,
    grid: &Grid,
    view: &View<'_>,
) -> Scene {
    let g = spec.graph;
    let coords = compute_coords(g);
    let mut scene = Scene {
        at: BTreeMap::new(),
        who: BTreeMap::new(),
        nodes: Rect::NOTHING,
        bounds: Rect::NOTHING,
        labels: BTreeMap::new(),
        moments: vec![],
        shafts: vec![],
        icons: vec![],
        painted_edges: 0,
        label_gap: if grid.bare {
            t::tree_step() + t::thin()
        } else if view.carry.is_some() && !view.snapped {
            t::tree_cross()
        } else {
            0.
        },
    };
    let radius = |k: &str| {
        if is_trigger_key(k) {
            grid.diamond
        } else {
            grid.radius
        }
    };
    let ink = |k: &str| {
        if !spec.use_colour || is_trigger_key(k) {
            t::tree_white()
        } else {
            theme::key_color(k)
        }
    };
    let text_ink = |k: &str| {
        if spec.use_colour {
            theme::key_ink(k)
        } else {
            t::tree_white()
        }
    };
    let alpha = |k: &str| {
        if view.dim.iter().any(|a| a == k) {
            t::tree_dim()
        } else if view.future.iter().any(|a| a == k) {
            t::tree_past()
        } else {
            1.
        }
    };
    let mut edges = Vec::new();
    for n in &g.nodes {
        let k = &n.key;
        let v = coords[&n.id];
        let at = view
            .positions
            .get(k)
            .copied()
            .unwrap_or_else(|| grid.at(v.x as i32, v.y as i32));
        scene.at.insert(k.clone(), at);
        let r = radius(k);
        let rect = Rect::from_center_size(at, Vec2::splat(2. * r));
        scene.nodes = scene.nodes.union(rect);
        let touch = if grid.bare && !view.interactive {
            0.
        } else {
            t::touch_size() * 0.5
        };
        let extent = if view.interactive && grid.bare {
            r + t::card_inset() + t::mark_width()
        } else if view.focus == Some(k) || spec.armed.contains(&n.id) {
            r + t::tree_ring()
        } else {
            r + t::thin()
        };
        if is_trigger_key(k) {
            // A diamond's free corners can hold a neighbouring branch label.
            for scale in [vec2(1., 0.22), vec2(0.7, 0.7), vec2(0.22, 1.)] {
                scene
                    .icons
                    .push((k.clone(), Rect::from_center_size(at, scale * extent * 2.)));
            }
        } else {
            scene.icons.push((
                k.clone(),
                Rect::from_center_size(at, Vec2::splat(touch.max(extent) * 2.)),
            ));
        }
        let who = if let Some((id, dir)) = n.parent {
            let parent = &g.nodes.iter().find(|a| a.id == id).unwrap().key;
            let source = scene.at[parent];
            let u = (at - source).normalized();
            let gap = (source.distance(at) - r - radius(parent)).max(0.);
            let active = spec.active.contains(&n.id) && !spec.quiet_edges.contains(&n.id);
            edges.push(Edge {
                parent,
                key: k,
                dir,
                start: source + u * (radius(parent) + 3f32.min(gap * 0.15)),
                end: at - u * (r + 6f32.min(gap * 0.25)),
                dashed: false,
                alpha: alpha(k).min(alpha(parent)),
                ink: if active {
                    ink(k)
                } else if is_trigger_key(parent) {
                    t::tree_white()
                } else {
                    t::tree_grey()
                },
                source: text_ink(parent),
            });
            captions::recipient(parent, dir, scene.who[parent])
        } else {
            captions::root_recipient(k)
        };
        scene.who.insert(k.clone(), who);
    }
    let mut spots = Vec::new();
    for o in view.spots {
        if view.snapped && Some(o) != view.alternate {
            continue;
        }
        let parent = &o.parent_key;
        let a = scene.at[parent];
        let at = grid.slot(o, view.spots).center();
        let r = grid.radius * if at == grid.at(o.x, o.y) { 0.92 } else { 0.8 };
        let u = (at - a).normalized();
        let c = fade(
            if view.incompatible.contains(o) {
                t::tree_red()
            } else {
                ink(view.carry.unwrap())
            },
            if view.snapped { 0.4 } else { 1. },
        );
        edges.push(Edge {
            parent,
            key: parent,
            dir: o.dir,
            start: a + u * (radius(parent) + 3.),
            end: at - u * (r + 4.),
            dashed: true,
            ink: t::tree_grey(),
            alpha: if view.snapped { 0.4 } else { 0.9 },
            source: text_ink(parent),
        });
        scene.icons.push((
            parent.clone(),
            Rect::from_center_size(at, Vec2::splat(r * 2.)),
        ));
        spots.push((o, at, r, c));
    }
    for e in &edges {
        e.line(ui, &mut scene);
    }
    for b in view.blocked {
        if view
            .alternate
            .is_some_and(|o| o.parent_key == b.parent_key && o.dir == b.dir)
        {
            continue;
        }
        let k = &b.parent_key;
        let at = scene.at[k];
        let u = direction(b.dir);
        let a = at + u * radius(k);
        let z = t::tree_cross();
        let b = a + u * t::tree_gap();
        let center = b + u * z;
        let hot = view.carry.is_some() || view.focus == Some(k);
        ui.painter().line_segment(
            [a, b],
            Stroke::new(t::tree_arrow(), fade(t::tree_grey(), alpha(k))),
        );
        for x in [-z, z] {
            let v = vec2(x, z);
            ui.painter().line_segment(
                [center - v, center + v],
                Stroke::new(
                    if hot { 3. } else { t::tree_arrow() },
                    fade(if hot { t::tree_red() } else { t::tree_grey() }, alpha(k)),
                ),
            );
        }
        scene
            .icons
            .push((k.clone(), Rect::from_two_pos(a, center).expand(z)));
    }
    // Give horizontal captions first choice of their shaft. Vertical
    // captions can use either side of the column on a crowded short board.
    if grid.bare && !view.interactive && grid.pitch.x >= t::tree_split() {
        edges.sort_by_key(|e| e.start.x == e.end.x);
    }
    for e in edges.iter().filter(|_| spec.show_words) {
        e.words(ui, p, &mut scene, grid, view);
    }
    let sub = t::tree_sub()[grid.size];
    for (o, at, r, c) in spots {
        ui.painter().circle_filled(at, r, fade(c, 0.12));
        dotted(ui, at, r, c, false);
        if !view.snapped {
            let sign = if view.incompatible.contains(o) {
                "×"
            } else {
                "+"
            };
            ui.painter().text(
                at,
                Align2::CENTER_CENTER,
                sign,
                theme::font_bold(r * 1.3),
                c,
            );
            let who = captions::recipient(&o.parent_key, o.dir, scene.who[&o.parent_key]);
            let dim = measure(ui, who, sub);
            let dy = vec2(0., r + t::tree_cross() + dim.y * 0.5)
                * if o.dir == Direction::Up { -1. } else { 1. };
            let text = scene.place(grid.area, dim, &[at + dy, at - dy]);
            theme::paint_text(
                ui,
                p,
                text.center(),
                Align2::CENTER_CENTER,
                who,
                theme::font_bold(sub),
                t::tree_white(),
            );
            scene.moments.push((o.parent_key.clone(), text));
        }
    }
    let mut filled_nodes = vec![];
    for (i, n) in g.nodes.iter().enumerate().rev() {
        let k = &n.key;
        let at = scene.at[k];
        let a = alpha(k);
        if view.hide == Some(k) {
            continue;
        }
        let opacity = if spec.spent.contains(&n.id) {
            t::spent_node_alpha()
        } else if spec.fired_muted.contains(&n.id) {
            t::fired_muted_alpha()
        } else {
            1.
        };
        let style = spec.node_style(i, ink(k), t::tree_idle(), a * opacity, a);
        if icon(ui, p, assets, k, at, radius(k), style) {
            filled_nodes.push(n.id.0);
        }
        if view.focus == Some(k) && !is_trigger_key(k) {
            ring(ui, at, grid.radius, ink(k));
        }
        if !spec.show_words || view.rejected == Some(k) {
            continue;
        }
        let r = radius(k);
        if is_trigger_key(k) {
            let lines = match k.as_str() {
                "wound" => ["WHEN", "another ally", "loses HP"],
                "hurt" => ["WHEN", "this unit loses", "HP and survives"],
                "shatter" => ["WHEN", "ally Shield", "breaks"],
                "recovery" => ["WHEN", "Heal restores", "ally HP"],
                "death" => ["WHEN", "this unit", "dies"],
                "slain" => ["WHEN", "an enemy", "dies"],
                "arrive" => ["WHEN", "an enemy", "is summoned"],
                "join" => ["WHEN", "another ally", "is summoned"],
                "blood" => ["WHEN", "enemy wounded", "outside strike"],
                "falls" => ["WHEN", "another ally", "dies"],
                "strike" => ["AFTER", "surviving", "a strike"],
                "move" => ["WHEN", "this unit", "changes slots"],
                _ => ["WHEN", rules::display_name(k), ""],
            };
            let size = t::tree_when()[grid.size];
            let dim = lines
                .iter()
                .map(|l| measure(ui, l, size))
                .fold(Vec2::ZERO, Vec2::max);
            let sz = vec2(dim.x, dim.y * 3.);
            let dx = vec2(r * 0.45 + dim.x / 2., 0.);
            let dy = vec2(0., r * 0.7 + sz.y / 2.);
            let shift = if grid.pitch.x < t::tree_label_clear()
                && coords.values().any(|v| *v == Vec2::ONE)
            {
                t::tree_trigger_shift()[grid.size]
            } else {
                0.
            };
            let down = at + vec2(0., r + t::tree_gap() + sz.y / 2. + shift);
            let mut choices = vec![at - dx - dy, at + dx - dy, at - dx + dy, at + dx + dy];
            if !coords.values().any(|v| *v == Vec2::Y) {
                choices.insert(0, down);
                if !grid.bare && grid.pitch.x <= t::tree_narrow() {
                    // In a narrow row, clear the two adjacent names before
                    // trying a corner that might read as a different trigger.
                    choices.insert(1, down + vec2(0., dim.y * 2.));
                }
            }
            let rect = scene.place(grid.area, sz, &choices);
            for (i, line) in lines.into_iter().enumerate() {
                theme::paint_text(
                    ui,
                    p,
                    rect.center() + vec2(0., (i as f32 - 1.) * dim.y),
                    Align2::CENTER_CENTER,
                    line,
                    theme::font_bold(if i == 0 { sub } else { size }),
                    fade(t::tree_white(), a),
                );
            }
            scene.labels.insert(k.clone(), rect);
            continue;
        }
        let name = card::name(k, n.amount);
        let size = t::tree_font()[grid.size];
        let title = measure(ui, &name, size);
        let who = scene.who[k];
        let carry = view.carry.is_some() && !view.snapped && grid.size < 2;
        let prefix = if grid.size == 0
            || grid.pitch.x <= t::tree_narrow()
            || (grid.size == 1 && measure(ui, &format!("to {who}"), sub).x > t::tree_narrow())
        {
            ""
        } else {
            "to "
        };
        let second = if carry || n.parent.is_none() {
            Vec2::ZERO
        } else {
            measure(ui, &format!("{prefix}{who}"), sub)
        };
        let sz = vec2(title.x.max(second.x), title.y + second.y);
        let v = coords[&n.id];
        let above = coords.values().any(|a| *a == v - Vec2::Y);
        let below = coords.values().any(|a| *a == v + Vec2::Y);
        let stagger = !grid.bare
            && grid.pitch.x < t::tree_narrow()
            && v.x >= 2.
            && coords.values().any(|a| *a == v + Vec2::X);
        let up = !above && (below || stagger || n.parent.is_some_and(|(_, d)| d == Direction::Up));
        let side = above && below;
        let ring_gap = if view.focus == Some(k) {
            t::thin() * 2.
        } else {
            0.
        };
        let dy = vec2(0., r + t::tree_ring() + ring_gap + sz.y / 2.) * if up { -1. } else { 1. };
        let dx = vec2(sz.x / 2. + t::tree_gap(), 0.);
        let preferred = if side { at + dy - dx } else { at + dy };
        // Stay on the node axis. Only stacked nodes need a right-aligned
        // label beside the lower shaft. Prefer a small collision to a name
        // crossing the midpoint into another node's cell.
        let mut best = (f32::INFINITY, Rect::NOTHING);
        for (shift, sign) in [
            (0., 1.),
            (0., -1.),
            (-t::tree_cross(), 1.),
            (t::tree_cross(), 1.),
            (t::touch_size() * 0.5 - t::tree_gap(), 1.),
        ] {
            if shift != 0. && !side {
                continue;
            }
            if sign < 0. && (above || below) {
                continue;
            }
            for step in [0., 1., 2., 3., 4., -1., -2., -3., -4.] {
                let center = preferred + dy * (sign - 1.) + vec2(-shift, step * t::tree_step());
                let rect = Rect::from_center_size(center, sz);
                let mut cost = step.abs() + if sign < 0. { 6. } else { 0. };
                if !grid.area.expand(0.1).contains_rect(rect) {
                    cost += 10000.;
                }
                if scene
                    .at
                    .iter()
                    .any(|(other, p)| other != k && center.distance(*p) <= center.distance(at))
                {
                    cost += 5000.;
                }
                for (_, other) in scene.obstacles() {
                    let overlap = rect.intersect(other);
                    if overlap.is_positive() {
                        cost += 20. + overlap.area();
                    }
                }
                if cost < best.0 {
                    best = (cost, rect);
                }
                if cost < 20. {
                    break;
                }
            }
            if best.0 < 20. {
                break;
            }
        }
        let rect = if best.0 >= 20. && (grid.bare || view.carry.is_some()) {
            scene.place(
                grid.area,
                sz,
                &[preferred, at + dy, at + dy - dx, at + dy + dx],
            )
        } else {
            best.1
        };
        if carry
            && (scene
                .obstacles()
                .any(|(_, b)| rect.intersect(b).is_positive())
                || rect.center().distance(at) > r + sz.length())
        {
            continue;
        }
        let center = rect.center();
        theme::paint_text(
            ui,
            p,
            center - vec2(0., second.y / 2.) + vec2(if side { sz.x / 2. } else { 0. }, 0.),
            if side {
                Align2::RIGHT_CENTER
            } else {
                Align2::CENTER_CENTER
            },
            name,
            theme::font_bold(size),
            fade(text_ink(k), a),
        );
        if second.y > 0. {
            let where_at = center
                + vec2(
                    if side {
                        sz.x / 2. - second.x
                    } else {
                        -second.x / 2.
                    },
                    title.y / 2.,
                );
            let x = if prefix.is_empty() {
                where_at
            } else {
                theme::paint_text(
                    ui,
                    p,
                    where_at,
                    Align2::LEFT_CENTER,
                    prefix,
                    theme::font_regular(sub),
                    fade(t::tree_grey(), a),
                )
                .right_center()
            };
            theme::paint_text(
                ui,
                p,
                x,
                Align2::LEFT_CENTER,
                who,
                theme::font_bold(sub),
                fade(t::tree_white(), a),
            );
        }
        scene.labels.insert(k.clone(), rect);
    }
    let b = scene.nodes;
    scene.bounds = scene.obstacles().fold(b, |all, (_, r)| all.union(r));
    filled_nodes.reverse();
    let active = g
        .nodes
        .iter()
        .filter(|n| spec.active.contains(&n.id))
        .map(|n| n.id.0)
        .collect::<Vec<_>>();
    p.graphs.push(GraphMetric {
        nodes: g.nodes.len(),
        painted_edges: scene.painted_edges,
        filled_nodes,
        active_nodes: active,
        circle_d: grid.radius * 2.,
        bounds: [b.left(), b.top(), b.right(), b.bottom()],
    });
    scene
}

#[test]
fn drawn_edges_and_fills_match_the_graph() {
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
    let mut s = crate::Session::new("scale", "");
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    let g = &s.f.build;
    let active = [g.nodes[1].id, g.nodes[2].id];
    let mut spec = GraphSpec::full(g);
    spec.active = &active;
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let mut probe = Probe::default();
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(390., 360.));
            probe.push_panel(rect);
            super::paint_graph(ui, &mut probe, &mut s.assets, rect, &spec);
            let metric = &probe.graphs[0];
            assert_eq!(metric.painted_edges, g.nodes.len() - 1);
            assert_eq!(metric.filled_nodes, metric.active_nodes);
        });
    });
}

#[test]
fn short_wells_keep_moments_and_names_separate() {
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
    let mut s = crate::Session::new("scale", "");
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    for (w, h) in [(296., 198.), (284., 206.), (300., 340.), (240., 191.)] {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        for code in &rules::study().scale {
            let d = rules::Draft::parse_code(code).unwrap();
            let graph = d.to_graph(
                arena_core::constellation::SourceId(1),
                |k| s.f.node_id_for_key(k),
                |k| s.f.amount_for_key(k, true, false),
            );
            let _ = ctx.run(RawInput::default(), |ctx| {
                theme::ensure_fonts(ctx);
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    let mut probe = Probe::default();
                    probe.push_panel(r);
                    super::paint_graph(ui, &mut probe, &mut s.assets, r, &GraphSpec::full(&graph));
                    for (i, (a, x, y, x1, y1, ..)) in probe.text_rects.iter().enumerate() {
                        let rect = Rect::from_min_max(pos2(*x, *y), pos2(*x1, *y1));
                        for (b, l, t, right, bottom, ..) in &probe.text_rects[..i] {
                            let other = Rect::from_min_max(pos2(*l, *t), pos2(*right, *bottom));
                            assert!(
                                !rect.shrink(0.5).intersects(other),
                                "{w} {code} {a} {rect:?} {b} {other:?}"
                            );
                        }
                    }
                });
            });
        }
    }
}

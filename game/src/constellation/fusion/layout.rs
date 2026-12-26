//! Stable cell centres for the duration of a gesture. A new draft is fitted
//! only after release, so a preview cannot move its own hit target.
use super::*;
pub struct Page {
    pub wide: bool,
    pub head: Rect,
    pub board: Rect,
    pub shelf: Rect,
    pub parents: Rect,
    pub inspect: Rect,
    pub actions: Rect,
    pub tune: Rect,
}
impl Page {
    pub fn new(r: Rect, d: &Draft, slots: &[OpenSlot]) -> Self {
        let wide = r.width() > t::editor_wide();
        let small = r.height() < t::short_height();
        let gap = t::section_gap();
        let mut field = r;
        let mut rail = r;
        let mut head = r;
        let mut actions = r;
        let mut shelf = r;
        let mut inspect = r;
        let mut parents = r;
        if wide {
            rail.min.x = r.right() - t::side_width();
            field.max.x = rail.left() - 2. * t::rail_gap();
            head.max.x = field.right();
            parents = rail;
            parents.min.y += t::intro_height();
            parents.max.y = parents.top() + t::parent_height();
            actions = rail;
            actions.min.y = actions.bottom() - 3. * t::touch_size() - 2. * gap;
            inspect = rail;
            inspect.min.y = parents.bottom() + t::rail_gap();
            inspect.max.y = actions.top() - gap;
            shelf = field;
            shelf.min.y = field.bottom() - t::shelf_height();
        } else {
            parents.min.y += t::touch_size();
            parents.max.y = parents.top()
                + if small {
                    t::parent_small()
                } else {
                    t::parent_phone()
                };
            actions.min.y = actions.bottom() - 2. * t::touch_size() - gap;
            shelf.max.y = actions.top() - gap;
            shelf.min.y = shelf.bottom()
                - if small {
                    t::shelf_tiny()
                } else {
                    t::shelf_mobile()
                };
            inspect.max.y = shelf.top() - t::well_inset();
            inspect.min.y = inspect.bottom() - t::parent_small();
        }
        let ys = d
            .placed_unchecked()
            .into_iter()
            .map(|n| n.y)
            .chain(slots.iter().map(|o| o.y));
        let rows = (ys.clone().max().unwrap() - ys.min().unwrap() + 1) as f32;
        // Deep chains on a short phone need all five or six touch rows.
        // Show the inspector in the parent row while holding a node.
        if !wide
            && (small
                || rows * t::touch_size() + t::shelf_label() > inspect.top() - parents.bottom())
        {
            inspect = parents;
        }
        head.max.y = head.top() + t::touch_size();
        let board = Rect::from_min_max(
            if wide {
                head.left_bottom()
            } else {
                parents.left_bottom()
            },
            if wide || inspect == parents {
                shelf.right_top()
            } else {
                inspect.right_top()
            },
        );
        let tune = Rect::from_min_size(
            head.right_top() - vec2(t::header_side(), 0.),
            vec2(t::header_side(), t::touch_size()),
        );
        Self {
            wide,
            head,
            board,
            shelf,
            parents,
            inspect,
            actions,
            tune,
        }
    }
    pub fn shelf_cell(&self, i: usize) -> Rect {
        let r = self.shelf;
        let gap = if self.wide {
            t::rail_gap()
        } else {
            t::well_inset()
        };
        let step = ((r.width() + gap) / STUDY_ABILITIES.len() as f32).min(t::shelf_cell() + gap);
        let span =
            (step - gap).min(r.height() - t::shelf_label() - t::heading_size() - t::well_inset());
        let center = r.min
            + vec2(
                step * (i as f32 + 0.5) - gap * 0.5,
                t::shelf_label() + span * 0.5,
            );
        Rect::from_center_size(center, Vec2::splat(span))
    }
}
pub struct Grid {
    pub area: Rect,
    pub origin: Pos2,
    pub pitch: Vec2,
    pub radius: f32,
}
impl Grid {
    pub fn new(area: Rect, d: &Draft, slots: &[OpenSlot], interactive: bool) -> Self {
        let nodes = d.placed_unchecked();
        let (lo, hi) = nodes
            .iter()
            .map(|n| (n.x, n.y))
            .chain(slots.iter().map(|n| (n.x, n.y)))
            .fold((Vec2::ZERO, Vec2::ZERO), |(lo, hi), (x, y)| {
                let v = vec2(x as f32, y as f32);
                (lo.min(v), hi.max(v))
            });
        let mut span = hi - lo;
        let mut middle = (hi + lo) * 0.5;
        let center_build = interactive
            && d.edges.len() == STUDY_ABILITIES.len()
            && !slots
                .iter()
                .enumerate()
                .any(|(i, a)| slots[..i].iter().any(|b| a.x == b.x && a.y == b.y));
        if center_build {
            // Centre the finished constellation, reserving equal space for
            // the ports that become visible again when a node is lifted.
            let (left, right) = nodes.iter().fold((Vec2::ZERO, Vec2::ZERO), |(lo, hi), n| {
                let cell = vec2(n.x as f32, n.y as f32);
                (lo.min(cell), hi.max(cell))
            });
            let core = (left + right) * 0.5;
            let fit = (hi - core).max(core - lo) * 2.;
            if fit.x * t::board_label_space() <= area.width() - t::touch_size() {
                span.x = fit.x;
                middle.x = core.x;
            }
            if fit.y * t::parent_small() <= area.height() - t::touch_size() {
                span.y = fit.y;
                middle.y = core.y;
            }
        }
        let wide = area.width() > t::side_max_width() * 2.;
        let xpad = if center_build && !wide {
            t::shelf_label()
        } else if wide {
            t::touch_size()
        } else {
            t::intro_height()
        };
        let ypad = if !wide && center_build {
            t::slot_mobile()
        } else {
            t::board_label_space()
        };
        let min = if interactive {
            t::touch_size()
        } else {
            t::min_full_circle_px() + t::shelf_label()
        };
        let x = ((area.width() - xpad * 2.) / span.x.max(1.)).clamp(min, t::board_step());
        let y = ((area.height() - ypad.min(area.height() - span.y * min)) / span.y.max(1.))
            .clamp(min, t::board_rise());
        let pitch = vec2(x, y);
        let dims = if wide {
            t::node_size()
        } else {
            t::small_node_size()
        };
        let radius = (dims * 0.5)
            .min(x * t::cell_width_limit())
            .min(y * t::cell_height_limit())
            .max(t::min_full_circle_px() * 0.5);
        let center = area.center()
            - vec2(
                0.,
                (if wide {
                    t::section_gap()
                } else {
                    t::slot_pad()
                })
                .min(((area.height() - span.y * y - min) * 0.5).max(0.)),
            );
        Self {
            area,
            origin: center - middle * pitch,
            pitch,
            radius,
        }
    }
    pub fn at(&self, x: i32, y: i32) -> Pos2 {
        self.origin + vec2(x as f32, y as f32) * self.pitch
    }
    pub fn node(&self, n: &PlacedNode) -> Pos2 {
        self.at(n.x, n.y)
    }
    pub fn slot(&self, slot: &OpenSlot, others: &[OpenSlot]) -> Rect {
        let center = self.at(slot.x, slot.y);
        let room = self.pitch.min_elem();
        let mut size = room.min(if self.area.width() > t::side_max_width() * 2. {
            t::slot_size()
        } else {
            t::slot_mobile()
        });
        let mut offset = Vec2::ZERO;
        let mut along_x = false;
        let same = others
            .iter()
            .filter(|o| o.x == slot.x && o.y == slot.y)
            .collect::<Vec<_>>();
        if same.len() > 1 {
            // Two ports can point into one cell. Split it on its longer axis.
            let space = vec2(
                (center.x - self.area.left()).min(self.area.right() - center.x),
                (center.y - self.area.top()).min(self.area.bottom() - center.y),
            );
            along_x = self.pitch.x.min(space.x * 2.) >= self.pitch.y.min(space.y * 2.);
            let index = same.iter().position(|o| **o == *slot).unwrap();
            let step = t::touch_size();
            size = step;
            let delta = step * (index as f32 - (same.len() - 1) as f32 * 0.5);
            offset = if along_x {
                vec2(delta, 0.)
            } else {
                vec2(0., delta)
            };
        }
        let safe = self.area.shrink(size * 0.5);
        let half = (same.len() - 1) as f32 * size * 0.5;
        let mid = safe
            .shrink2(vec2(
                if along_x { half } else { 0. },
                if !along_x { half } else { 0. },
            ))
            .clamp(center);
        Rect::from_center_size(mid + offset, Vec2::splat(size))
    }
    pub fn hit(&self, n: &PlacedNode) -> Rect {
        Rect::from_center_size(
            self.node(n),
            Vec2::splat(t::touch_size().max(self.radius * 2.)),
        )
    }
}

pub fn word(key: &str, dir: Direction) -> &'static str {
    let (event, to) = captions::words(key, dir);
    match event {
        "another ally loses HP" | "loses HP" => to,
        "Thorns hits" => "hits",
        "after hit" => "after hit",
        _ => event.trim_start_matches("on "),
    }
}

/// Find space around the node or shaft, measuring the actual font including
/// the fallback symbols. Reserve slots, arrows, rims and previously laid text.
struct Labels {
    area: Rect,
    taken: Vec<Rect>,
}
impl Labels {
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        ui: &Ui,
        p: &mut Probe,
        text: &str,
        options: &[(Pos2, Align2)],
        size: f32,
        ink: Color32,
        title: bool,
    ) -> bool {
        for sz in [size, t::small_size()] {
            let font = if title {
                theme::title_font(sz)
            } else {
                theme::font_regular(sz)
            };
            let measured = ui
                .painter()
                .layout_no_wrap(text.into(), font.clone(), ink)
                .size();
            for &(at, anchor) in options {
                let rect = anchor.anchor_size(at, measured);
                if self.area.contains_rect(rect)
                    && !self.taken.iter().any(|r| r.shrink(0.25).intersects(rect))
                {
                    let r = theme::paint_text(ui, p, at, anchor, text, font, ink);
                    self.taken.push(r);
                    return true;
                }
            }
        }
        false
    }
}
#[allow(clippy::too_many_arguments)]
pub fn labels(
    ui: &Ui,
    p: &mut Probe,
    grid: &Grid,
    nodes: &[PlacedNode],
    g: &Graph,
    mut taken: Vec<Rect>,
    interactive: bool,
    highlight: Option<&str>,
) {
    let r = grid.radius;
    let wide = grid.area.width() > t::side_max_width() * 2.;
    let size = if wide {
        t::name_size()
    } else {
        t::name_size().min(t::note_size())
    };
    let gap = if interactive {
        r.max(t::touch_size() * 0.5)
    } else {
        r
    } + t::slot_pad();
    for n in nodes {
        let at = grid.node(n);
        taken.push(Rect::from_center_size(
            at,
            Vec2::splat((gap - t::well_inset()) * 2.),
        ));
        if let Some((parent, _)) = n.parent {
            taken.push(Rect::from_two_pos(at, grid.node(&nodes[parent])).expand(t::well_inset()));
        }
    }
    let mut labels = Labels {
        area: grid.area,
        taken,
    };
    for n in nodes {
        let at = grid.node(n);
        let key = &n.key;
        let text = card::name(key, g.nodes[n.index].amount);
        let gap = gap + if n.index == 0 { t::trigger_extra() } else { 0. };
        let below = (at + vec2(0., gap), Align2::CENTER_TOP);
        let above = (at - vec2(0., gap), Align2::CENTER_BOTTOM);
        let left = (at - vec2(gap, 0.), Align2::RIGHT_CENTER);
        let right = (at + vec2(gap, 0.), Align2::LEFT_CENTER);
        let mut options = if wide && interactive && n.index != 0 {
            vec![left, below, right, above]
        } else {
            vec![below, above, left, right]
        };
        for sign in [-1., 1.] {
            let anchor = if sign < 0. {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            };
            for dy in [gap, -gap] {
                options.push((
                    at + vec2(sign * t::slot_pad(), dy.signum() * (gap + size * 0.5)),
                    anchor,
                ));
            }
        }
        // On tightly stacked branches, use a free corner beside the rim.
        for sign in [-1., 1.] {
            for dy in [gap, -gap] {
                options.push((
                    at + vec2(sign * (gap + t::section_gap()), dy),
                    Align2::CENTER_CENTER,
                ));
            }
        }
        for sign in [-1., 1.] {
            for dy in [gap, -gap] {
                options.push((
                    at + vec2(sign * t::arrow_width() * 2., dy),
                    if sign < 0. {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::LEFT_CENTER
                    },
                ));
            }
        }
        labels.place(ui, p, &text, &options, size, theme::key_ink(key), true);
    }
    for n in nodes {
        let Some((parent, dir)) = n.parent else {
            continue;
        };
        let a = grid.node(&nodes[parent]);
        let b = grid.node(n);
        let mid = a.lerp(b, 0.5);
        let key = &nodes[parent].key;
        let (when, who) = captions::words(key, dir);
        let preview = highlight == Some(&n.key);
        let font = if wide {
            t::slot_word()
        } else {
            t::small_size()
        };
        let col = if preview { t::choice() } else { t::quiet() };
        let mut options = vec![];
        for f in [0.5, 0.36, 0.64, 0.8, 0.2] {
            let at = a.lerp(b, f);
            for pad in [
                t::section_gap(),
                t::shelf_label(),
                t::touch_size(),
                t::parent_small(),
            ] {
                if a.x == b.x {
                    options.extend([
                        (at + vec2(pad, 0.), Align2::LEFT_CENTER),
                        (at - vec2(pad, 0.), Align2::RIGHT_CENTER),
                    ]);
                } else {
                    options.extend([
                        (at - vec2(0., pad), Align2::CENTER_BOTTOM),
                        (at + vec2(0., pad), Align2::CENTER_TOP),
                    ]);
                }
            }
        }
        let short = word(key, dir);
        let text = if !interactive && wide {
            when
        } else if grid.pitch.x < t::shelf_cell() + t::section_gap() && short == "that ally" {
            "ally"
        } else {
            short
        };
        if !labels.place(ui, p, text, &options, font, col, false) {
            labels.place(
                ui,
                p,
                short,
                &[
                    (mid - vec2(0., gap), Align2::CENTER_BOTTOM),
                    (mid + vec2(0., gap), Align2::CENTER_TOP),
                ],
                font,
                col,
                false,
            );
        }
        if preview || (!interactive && wide) {
            labels.place(
                ui,
                p,
                who,
                &[
                    (b + vec2(gap, 0.), Align2::LEFT_CENTER),
                    (b - vec2(gap, 0.), Align2::RIGHT_CENTER),
                ],
                font,
                col,
                false,
            );
        }
    }
}

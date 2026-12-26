//! The occupied cells and immediately available ports get full spacing.
//! Reserve smaller outer tracks for the next move, keeping the camera stable.
use super::*;
use rules::{Draft, OpenSlot};
#[derive(Clone, Debug)]
pub struct Grid {
    pub area: Rect,
    pub pitch: Vec2,
    pub radius: f32,
    pub diamond: f32,
    pub size: usize,
    pub bare: bool,
    axes: [BTreeMap<i32, f32>; 2],
    cells: Vec<[i32; 2]>,
}
pub fn size(area: Rect) -> usize {
    if area.width() >= t::tree_phone() {
        2
    } else if area.height() < t::tree_short() {
        0
    } else {
        1
    }
}
pub fn direction(dir: Direction) -> Vec2 {
    let (x, y) = rules::dir_delta(dir);
    vec2(x as f32, y as f32)
}
impl Grid {
    pub fn display(area: Rect, g: &Graph) -> Self {
        let cells = compute_coords(g)
            .values()
            .map(|c| [c.x as i32, c.y as i32])
            .collect::<Vec<_>>();
        let mut grid = Self::fit(
            area,
            if area.height() < t::scale_phone_min() {
                0
            } else {
                size(area).max(1)
            },
            &cells,
            &[],
            &[],
            true,
        );
        if !is_trigger_key(&g.nodes[0].key) {
            grid.diamond = grid.radius;
        }
        grid
    }
    pub fn editor(area: Rect, size: usize, d: &Draft, slots: &[OpenSlot]) -> Self {
        let cells = d
            .placed_unchecked()
            .iter()
            .map(|n| [n.x, n.y])
            .collect::<Vec<_>>();
        let rest = d.remaining(&rules::STUDY_ABILITIES);
        let immediate = slots.iter().map(|o| [o.x, o.y]).collect::<Vec<_>>();
        let mut reserve = immediate.clone();
        if rest.len() < 3 {
            for o in slots {
                for k in &rest {
                    if let Ok(next) = d.attach_single(o.parent, o.dir, k) {
                        reserve.extend(next.open_and_blocked().0.iter().map(|o| [o.x, o.y]));
                    }
                }
            }
        }
        Self::fit(
            area,
            size,
            &cells,
            if rest.is_empty() { &[] } else { &immediate },
            &reserve,
            false,
        )
    }
    fn fit(
        area: Rect,
        size: usize,
        cells: &[[i32; 2]],
        open: &[[i32; 2]],
        reserve: &[[i32; 2]],
        bare: bool,
    ) -> Self {
        let mut axes = [BTreeMap::new(), BTreeMap::new()];
        let mut pitch = Vec2::ZERO;
        for i in 0..2 {
            let present = |v| cells.iter().chain(open).any(|c| c[i] == v);
            let all = cells.iter().chain(open).chain(reserve).map(|p| p[i]);
            let (lo, hi) = (all.clone().min().unwrap(), all.max().unwrap());
            let mut tracks = vec![0.];
            for v in lo..hi {
                let fraction = if present(v) && present(v + 1) {
                    1.
                } else {
                    t::tree_future()[i]
                };
                tracks.push(tracks.last().unwrap() + fraction);
            }
            let (lead, tail, limit) = if i == 0 {
                let lead = if lo == 0 && cells.contains(&[0, 1]) {
                    t::tree_caption()[size]
                } else if lo == 0 {
                    t::tree_lead()[size] + 10.
                } else {
                    t::tree_lead()[size]
                };
                (
                    if bare { lead.min(t::tree_well()) } else { lead },
                    if bare {
                        t::tree_well() - 8.
                    } else {
                        t::tree_tail()[size]
                    },
                    t::tree_pitch()[size],
                )
            } else if bare {
                (t::tree_well(), t::tree_well(), t::tree_rise()[size])
            } else {
                (
                    t::tree_above()[size],
                    if hi == 0 {
                        t::tree_caption()[size]
                    } else {
                        t::tree_below()[size]
                    },
                    t::tree_rise()[size],
                )
            };
            let len = area.size()[i];
            // Trade a little margin for a full shaft on long, narrow trees.
            let span = *tracks.last().unwrap();
            let reserve = (span * t::tree_well() - (len - lead - tail)).max(0.) * 0.5;
            let lead = (lead - reserve).max(t::touch_size() * 0.5);
            let tail = (tail - reserve).max(t::touch_size() * 0.5);
            let room = (len - lead - tail)
                .max((hi - lo) as f32 * t::touch_size())
                .min(len - t::touch_size())
                .max(0.);

            pitch[i] = (room / span.max(1.)).min(limit).max(t::touch_size());
            let occupied = cells
                .iter()
                .map(|p| tracks[(p[i] - lo) as usize] * pitch[i]);
            let mid = (occupied.clone().fold(f32::INFINITY, f32::min)
                + occupied.fold(0., f32::max))
                * 0.5;
            let start = area.min[i]
                + lead.min((len - room) * 0.5 + ((lead - tail) * 0.5).max(0.))
                + (room * 0.5 - mid).clamp(0., (room - span * pitch[i]).max(0.));
            for (j, u) in tracks.iter().enumerate() {
                axes[i].insert(lo + j as i32, start + u * pitch[i]);
            }
        }
        let vertical = cells.contains(&[0, -1]);
        let horizontal = cells
            .iter()
            .any(|&[x, y]| x != 0 && cells.contains(&[x + 1, y]) && [x + 1, y] != [0, 0]);
        let mut radius = if bare {
            t::tree_radius()[0]
        } else {
            t::tree_radius()[size]
        };
        if vertical {
            radius = radius.min((pitch.y - t::tree_trigger_room()) / 2.86)
        } else if cells.iter().any(|p| p[1] != 0) {
            radius = radius.min((pitch.y - 40.) / 2.);
        }
        if horizontal {
            radius = radius.min((pitch.x - t::tree_edge_room()) / 2.);
        }
        radius = radius.max(t::min_full_circle_px());
        let near = if vertical { pitch.min_elem() } else { pitch.x };
        let diamond = (near - radius - t::tree_trigger_room()).clamp(
            radius * t::tree_diamond() * 1.02,
            radius * t::tree_diamond() * t::tree_start()[size],
        );
        Self {
            area,
            pitch,
            radius,
            diamond,
            size,
            bare,
            axes,
            cells: cells.to_vec(),
        }
    }
    pub fn retain_camera(&self, next: &mut Self) {
        if self.fits(next) {
            next.axes.clone_from(&self.axes);
            next.pitch = self.pitch;
            next.radius = self.radius;
            next.diamond = self.diamond;
        }
    }
    fn fits(&self, next: &Self) -> bool {
        self.area == next.area
            && self.size == next.size
            && (0..2).all(|i| {
                next.axes[i].iter().all(|(k, pos)| {
                    self.axes[i].contains_key(k)
                        && next.axes[i].get(&(k + 1)).is_none_or(|b| {
                            self.axes[i].get(&(k + 1)).is_some_and(|x| {
                                x - self.axes[i][k]
                                    >= (b - pos) / next.pitch[i] * self.pitch[i] * 0.93
                            })
                        })
                })
            })
    }
    pub fn at(&self, x: i32, y: i32) -> Pos2 {
        let along = |i: usize, v: i32| {
            let a = &self.axes[i];
            let k = v.clamp(*a.keys().next().unwrap(), *a.keys().next_back().unwrap());
            a[&k] + (v - k) as f32 * self.pitch[i]
        };
        pos2(along(0, x), along(1, y))
    }
    fn preferred(&self, o: &OpenSlot, slots: &[OpenSlot]) -> Rect {
        let mut at = self.at(o.x, o.y);
        if let Some(other) = slots.iter().find(|q| q.x == o.x && q.y == o.y && q != &o) {
            let v = direction(o.dir);
            let off = direction(other.dir);
            let (a, b) = if self.size > 0 {
                (1., 0.55)
            } else if v.x == 0. {
                (0.7, 0.9)
            } else {
                (0.5, 1.)
            };
            at += (off * b - v * a) * (self.radius * 1.15).max(t::tree_spot());
        }
        let pad = Vec2::splat(t::touch_size() * 0.5);
        Rect::from_center_size(self.area.shrink2(pad).clamp(at), pad * 2.)
    }

    pub fn slot(&self, o: &OpenSlot, slots: &[OpenSlot]) -> Rect {
        // Resolve tight corners against both the existing hit areas and
        // earlier ports, so two parents never own the same touch target.
        let step = t::touch_size();
        let size = Vec2::splat(step);
        let mut used = self
            .cells
            .iter()
            .filter(|[x, y]| !slots.iter().any(|q| q.x == *x && q.y == *y))
            .map(|[x, y]| self.at(*x, *y))
            .collect::<Vec<_>>();
        let range = self.area.shrink2(size * 0.5);
        for q in slots {
            let goal = self.preferred(q, slots).center();
            let free = |at: Pos2| {
                used.iter()
                    .all(|v| (*v - at).abs().max_elem() >= step - 0.001)
            };
            let mut at = goal;
            if !free(goal) {
                let mut dist = f32::INFINITY;
                for &center in &used {
                    for axis in [Vec2::X, Vec2::Y] {
                        for sign in [-1., 1.] {
                            let c = range
                                .clamp(goal + axis * ((center - goal).dot(axis) + step * sign));
                            if free(c) && goal.distance(c) < dist {
                                at = c;
                                dist = goal.distance(c);
                            }
                        }
                    }
                }
            }
            if q == o {
                return Rect::from_center_size(at, size);
            }
            used.push(at);
        }
        self.preferred(o, slots)
    }
}

//! Who wakes whom, as ropes. Each runs from an ability to the trigger it wakes. The way is chosen once per
//! arrangement so that it misses everything it can. Between choices the rope only swings with its two ends.
use super::pen::*;
use super::rules::Link;
use super::table::*;
use bevy_egui::egui::*;

#[derive(Clone)]
pub struct Rope {
    pub link: Link,
    /// Both ends and their handles, from the middle of the tile they are tied to, in cells.
    pub way: [Vec2; 4],
    pub want: [Vec2; 4],
    /// Swings behind when its ends move.
    pub sway: Spring,
    mid: Pos2,
    /// Its far end when nothing holds it.
    pub tip: Spring,
    /// 1 tied, 0 hanging loose.
    pub taut: f32,
    pub tied: f32,
    /// When it last came off.
    pub cut: f32,
    pub k: f32,
    pub born: f32,
    /// It is part of the team as it stands, not only of what would be.
    pub real: bool,
    pub fresh: bool,
    /// How far the light on it has run. It keeps going from where it is, however the rope is pulled about.
    pub run: f32,
}
impl Rope {
    pub fn new(link: Link, t: f32) -> Self {
        Self { link, way: [Vec2::ZERO; 4], want: [Vec2::ZERO; 4], sway: Spring::default(), mid: Pos2::ZERO, tip: Spring::default(), taut: 0., tied: t, cut: -9., k: 0., born: t, real: false, fresh: true, run: hash(t * 7.3) }
    }
    /// The curve right now, between the two tiles it is tied to.
    pub fn curve(&self, a: &Tile, b: &Tile, cell: f32) -> Vec<Pos2> {
        let (za, zb) = (a.size.x / 0.88, b.size.x / 0.88);
        let p = a.at.x + self.way[0] * za;
        let q = b.at.x + self.way[3] * zb;
        let held = [p, a.at.x + self.way[1] * cell + self.sway.x.to_vec2(), b.at.x + self.way[2] * cell + self.sway.x.to_vec2(), q];
        let tip = mixp(self.tip.x, q, smooth(self.taut));
        // Loose, it hangs from its ability.
        let slack = [p, p + vec2(0., (tip.y - p.y).abs() * 0.3 + 14.), pos2(mix(p.x, tip.x, 0.85), tip.y - 10.), tip];
        let u = smooth(self.taut);
        let c: Vec<Pos2> = (0..4).map(|i| mixp(slack[i], held[i], u)).collect();
        (0..=30).map(|i| cubic(c[0], c[1], c[2], c[3], i as f32 / 30.)).collect()
    }
    pub fn step(&mut self, t: f32, tied: bool, a: &Tile, b: &Tile, cell: f32) {
        for i in 0..4 {
            let to = self.want[i];
            self.way[i] += (to - self.way[i]) * (1. - (-9. * DT).exp());
        }
        let p = a.at.x + self.way[0] * a.size.x / 0.88;
        let q = b.at.x + self.way[3] * b.size.x / 0.88;
        let mid = mixp(p, q, 0.5);
        if self.fresh {
            self.fresh = false;
            self.mid = mid;
            self.tip = Spring { x: p, v: (q - p) * 2. };
            self.sway.v = (q - p).normalized().rot90() * 420.;
        }
        self.sway.x -= (mid - self.mid) * 0.5;
        self.mid = mid;
        self.run = (self.run + DT * 150. / ((q - p).length() * 1.3).max(60.)).fract();
        self.sway.pull(Pos2::ZERO, 2.6, 0.17);
        let l = self.sway.x.to_vec2();
        if l.length() > cell * 1.2 {
            self.sway.x = (l.normalized() * cell * 1.2).to_pos2();
        }
        if tied {
            if self.taut < 0.02 {
                self.tied = t;
            }
            let was = self.taut;
            self.taut = (self.taut + DT / 0.2).min(1.);
            if self.taut >= 1. {
                self.tip = Spring { x: q, v: Vec2::ZERO };
                if was < 1. {
                    // It snaps tight.
                    self.sway.v += (q - p).normalized().rot90() * 520.;
                }
            }
        } else {
            if self.taut >= 1. {
                self.tip = Spring { x: q, v: vec2(0., 60.) };
                self.cut = t;
            }
            self.taut = (self.taut - DT / 0.2).max(0.);
            self.tip.v.y += 1500. * DT;
            self.tip.v *= 1. - 1.1 * DT;
            self.tip.x += self.tip.v * DT;
            let long = ((q - p).length() * 0.55).clamp(cell * 0.6, cell * 1.9);
            let d = self.tip.x - p;
            if d.length() > long {
                let n = d.normalized();
                self.tip.x = p + n * long;
                let out = self.tip.v.dot(n);
                if out > 0. {
                    self.tip.v -= n * out;
                }
            }
        }
    }
}
pub fn cubic(a: Pos2, b: Pos2, c: Pos2, d: Pos2, u: f32) -> Pos2 {
    let v = 1. - u;
    (a.to_vec2() * (v * v * v) + b.to_vec2() * (3. * v * v * u) + c.to_vec2() * (3. * v * u * u) + d.to_vec2() * (u * u * u)).to_pos2()
}

/// Where things stand while a way is looked for.
#[derive(Default)]
pub struct Scene {
    /// Unit, key, middle, half size.
    pub tiles: Vec<(String, String, Pos2, f32)>,
    pub marks: Vec<Pos2>,
    /// Middle and radius of portraits.
    pub bodies: Vec<(Pos2, f32)>,
    pub cell: f32,
    pub stats: f32,
}
const STEPS: usize = 18;
const SIDES: [Vec2; 8] = [Vec2 { x: 0., y: -1. }, Vec2 { x: 1., y: 0. }, Vec2 { x: 0., y: 1. }, Vec2 { x: -1., y: 0. }, Vec2 { x: 0.71, y: -0.71 }, Vec2 { x: 0.71, y: 0.71 }, Vec2 { x: -0.71, y: 0.71 }, Vec2 { x: -0.71, y: -0.71 }];
/// Finds a way for every link. Short ones choose first, long ones go around them.
pub fn route(scene: &Scene, links: &[Link]) -> Vec<(Link, [Vec2; 4])> {
    let find = |u: &str, k: &str| scene.tiles.iter().find(|t| t.0 == u && t.1 == k);
    let mut jobs: Vec<_> = links.iter().filter_map(|l| Some((l, find(&l.from, &l.node)?, find(&l.to, "t")?))).collect();
    jobs.sort_by(|a, b| (a.1.2 - a.2.2).length().total_cmp(&(b.1.2 - b.2.2).length()));
    let mut laid: Vec<(Vec<Pos2>, &Link, usize, usize)> = vec![];
    let mut out = vec![];
    let cell = scene.cell;
    for (l, a, b) in jobs {
        let far = (a.2 - b.2).length() / cell;
        // A side is open if nothing of its own stands there.
        let open = |t: &(String, String, Pos2, f32), d: Vec2| {
            let near = t.2 + vec2(d.x.signum() * (d.x.abs() > 0.1) as i32 as f32, d.y.signum() * (d.y.abs() > 0.1) as i32 as f32) * cell;
            !scene.tiles.iter().any(|o| (o.2 - near).length() < cell * 0.45)
        };
        let mut tries: Vec<(f32, [Vec2; 4], Vec<Pos2>, usize, usize)> = vec![];
        for (i, &e) in SIDES.iter().enumerate().take(4) {
            if !open(a, e) {
                continue;
            }
            for (j, &n) in SIDES.iter().enumerate() {
                if j != 2 && !open(b, n) && j < 4 {
                    continue;
                }
                for h in [0.35, 0.7, 1.15] {
                    for g in [0.35, 0.7, 1.15] {
                        let (ha, hb) = ((far * h).clamp(0.7, 4.2), (far * g).clamp(0.7, 4.2));
                        let way = [e * 0.46, e * (0.46 + ha), n * (0.46 + hb), n * 0.47];
                        let c = [a.2 + way[0] * cell, a.2 + way[1] * cell, b.2 + way[2] * cell, b.2 + way[3] * cell];
                        let pts: Vec<Pos2> = (0..=STEPS).map(|s| cubic(c[0], c[1], c[2], c[3], s as f32 / STEPS as f32)).collect();
                        let mut cost = 0.;
                        for (s, p) in pts.iter().enumerate() {
                            for t in &scene.tiles {
                                let own = std::ptr::eq(t, a) && s < 3 || std::ptr::eq(t, b) && s + 3 > STEPS;
                                let d = (*p - t.2).abs();
                                if !own && d.x.max(d.y) < t.3 + 5. {
                                    cost += 3.;
                                }
                            }
                            for m in &scene.marks {
                                if (*p - *m).length() < cell * 0.2 {
                                    cost += 1.2;
                                }
                            }
                            for (m, r) in &scene.bodies {
                                if (*p - *m).length() < r * 1.05 {
                                    cost += 0.8;
                                }
                            }
                            if p.y > scene.stats {
                                cost += 5.;
                            }
                            if p.y < 40. || p.x < 14. {
                                cost += 6.;
                            }
                            // Around the outside is a long way for nothing.
                            if p.x > a.2.x.max(b.2.x) + cell * 0.8 || p.x < a.2.x.min(b.2.x) - cell * 0.8 {
                                cost += 1.2;
                            }
                        }
                        let long: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                        cost += 1.4 * long / cell;
                        if j == 2 {
                            // From below it has to come up between trigger and portrait.
                            cost += 0.8;
                        }
                        tries.push((cost, way, pts, i, j));
                    }
                }
            }
        }
        tries.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut best: Option<(f32, usize)> = None;
        for (k, x) in tries.iter().enumerate().take(28) {
            let mut cost = x.0;
            for (pts, o, i, j) in &laid {
                if o.to == l.to && *j == x.4 {
                    cost += 5.;
                }
                if o.from == l.from && o.node == l.node && *i == x.3 {
                    cost += 1.2;
                }
                // Crossing is fine, running along each other is not.
                for p in &x.2[1..STEPS] {
                    if pts.iter().any(|q| (*q - *p).length() < cell * 0.16) {
                        cost += 0.8;
                    }
                }
            }
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, k));
            }
        }
        if let Some((_, k)) = best {
            let x = tries.swap_remove(k);
            laid.push((x.2, l, x.3, x.4));
            out.push((l.clone(), x.1));
        }
    }
    out
}

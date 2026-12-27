//! THE PART TO REPLACE. This plain version only proves the data plays.
use super::kit::*;
use bevy_egui::egui::*;

pub struct Film {
    battles: Vec<Battle>,
    /// Start time of every event, per battle, on one shared clock.
    starts: Vec<Vec<f32>>,
    total: f32,
}
impl Film {
    pub fn new(battles: Vec<Battle>) -> Self {
        let mut t = 0.;
        let starts = battles
            .iter()
            .map(|b| {
                b.events
                    .iter()
                    .map(|e| {
                        let at = t;
                        t += match e.kind.as_str() {
                            "node" => 0.35,
                            "slam" => 0.6,
                            "trigger" | "death" => 0.3,
                            "end" => 1.,
                            _ => 0.05,
                        };
                        at
                    })
                    .collect()
            })
            .collect();
        Self {
            battles,
            starts,
            total: t,
        }
    }
    pub fn battles(&self) -> &[Battle] {
        &self.battles
    }
    pub fn duration(&self) -> f32 {
        self.total
    }
    /// Must depend only on `t`, so any frame can be drawn in any order.
    pub fn draw(&self, s: &mut Stage, t: f32) {
        let b = (0..self.battles.len())
            .rev()
            .find(|&b| t >= self.starts[b][0])
            .unwrap_or(0);
        let battle = &self.battles[b];
        let i = self.starts[b].partition_point(|&at| at <= t).max(1) - 1;
        let e = &battle.events[i];
        let r = s.size.y * 0.06;
        for u in &battle.units {
            let Some(st) = e.after.get(&u.id).filter(|st| st.alive) else {
                continue;
            };
            let x = (st.rank as f32 + 0.8) * r * 2.6 * if u.side == "A" { -1. } else { 1. };
            let at = pos2(s.size.x * 0.5 + x, s.size.y * 0.65);
            s.body(Body::new(b, &u.id, at, r, t));
            s.text(at + vec2(-r, r), r * 0.5, Color32::GOLD, st.p);
            s.text(at + vec2(r, r), r * 0.5, Color32::LIGHT_RED, st.hp);
            if let Some(trig) = &u.trigger {
                let cell = r * 0.8;
                let root = at - vec2(0., r * 3.2);
                s.icon(true, trig, root, cell * 0.7, Color32::WHITE);
                for (n, p) in u.nodes.iter().zip(&u.spots) {
                    let p = root + vec2(p[0] as f32, p[1] as f32) * cell;
                    s.icon(false, &n.ability, p, cell * 0.7, color(ability_rgb(&n.ability)));
                }
            }
        }
        let used = battle.budget - e.budget;
        s.text(
            pos2(s.size.x * 0.5, s.size.y * 0.1),
            r * 0.7,
            Color32::WHITE,
            format!("{used}/{}", battle.budget),
        );
    }
}

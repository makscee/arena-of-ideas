//! What is to be heard: every event of a fight becomes a sound at the moment it is seen. `alchemy/sound.js` plays them.
use super::kit::Outcome;
use super::pen::*;
use super::score::*;
use super::yard::Cry;

/// Steps of a minor scale with five notes, in semitones. Whatever climbs, climbs on it, in the key of the music.
pub fn scale(step: usize) -> f32 {
    // High up it circles on the last notes instead of leaving the ear.
    let step = if step < 13 { step } else { 10 + (step - 10) % 3 };
    [0., 3., 5., 7., 10.][step % 5] + 12. * (step / 5) as f32
}
/// The sounds of a fight and how short of triggers it is, both in played seconds.
pub struct Track {
    pub cries: Vec<(f32, Cry)>,
    strain: Vec<(f32, f32)>,
}
impl Track {
    pub fn new(s: &Show) -> Self {
        let mut out = Self { cries: vec![], strain: vec![(0., 0.)] };
        let evs = &s.b.events;
        let at = |id: &str, t: f32| s.x(id, t);
        // How far up the chain is. It starts again from the bottom after every blow.
        let mut climb = 0;
        let mut worn = false;
        let mut slams = s.slams.iter();
        for (e, c) in evs.iter().zip(&s.cues) {
            let slam = if e.kind == "slam" { slams.next() } else { None };
            if c.skip {
                continue;
            }
            let who = e.unit.as_deref().unwrap_or("");
            let x = if who.is_empty() { W * 0.5 } else { at(who, c.at) };
            let ours = !who.is_empty() && s.b.unit(who).side == "A";
            let mut say = |t: f32, kind: &'static str, gain: f32, pitch: f32, x: f32| out.cries.push((t, Cry { kind, gain, pitch, x }));
            match e.kind.as_str() {
                "strike" => {
                    say(c.land - LUNGE - 0.05, "swing", 1., 0., x);
                    say(c.land, "strike", (0.55 + 0.9 * power(e.a.unwrap_or(1))).min(1.), 2. - 4. * power(e.a.unwrap_or(1)).min(1.), W * 0.5);
                }
                "queue" => say(c.at, "wake", 1., scale(climb.min(5)) * 0.5, x),
                "trigger" => say(c.at, "trigger", 1., (climb as f32).min(7.), x),
                "node" if e.a != Some(0) => {
                    let total = (e.a.unwrap_or(1) * e.c.unwrap_or(1)).max(1) as f32;
                    say(c.land, "node", (0.6 + 0.12 * total.log10()).min(1.), scale(climb), x);
                    climb += 1;
                }
                "spent" => say(c.at, "spent", 1., 0., W * 0.5),
                "slam" => {
                    climb = 0;
                    let Some(slam) = slam else { continue };
                    let kind = e.more["kind"].as_str().unwrap_or("");
                    if let Some(a) = slam.tired.filter(|_| !worn) {
                        // Both sides tire from here on: said once.
                        worn = true;
                        say(a + 0.1, "tire", 1., 0., W * 0.5);
                    }
                    let soft = matches!(kind, "plague" | "fatigue");
                    for h in &slam.hits {
                        let x = at(&h.unit, h.at);
                        let p = power(h.total);
                        if h.total == slam.top {
                            say(h.at, "hit", (0.3 + 0.7 * p) * if soft { 0.5 } else { 1. }, 3. - 6. * p, x);
                            if p > 0.45 {
                                say(h.at, "deep", p.min(1.), 0., x);
                            }
                        } else {
                            say(h.at, "hurt", 0.45 + 0.5 * p, -3. * p, x);
                        }
                        if h.soak > 0 {
                            say(h.at, "soak", 1., 0., x);
                        }
                    }
                    if slam.mark > 0 {
                        // A new nought: a chord above the blow, one note more for each.
                        for i in 0..slam.mark as usize + 1 {
                            say(slam.impact + 0.02 + 0.05 * i as f32, "first", 1., scale([0, 3, 5, 8, 10, 11, 12][i.min(6)]), W * 0.5);
                        }
                    }
                }
                "death" => say(c.at, "death", 1., if ours { -2. } else { 2. }, x),
                "summon" => say(c.at, "born", 1., 0., x),
                "bomb" => say(c.arrive, "bomb", 1., 0., x),
                "end" => match s.b.outcome() {
                    Outcome::Win => say(c.at, "win", 1., 0., W * 0.5),
                    Outcome::Loss => say(c.at, "loss", 1., 0., W * 0.5),
                    Outcome::Draw => {}
                },
                _ => {}
            }
            // From the fifth of ten on it is felt.
            let left = if e.kind == "turn" { 1. } else { e.budget as f32 / s.b.budget.max(1) as f32 };
            let v = ramp(1. - left, 0.4, 0.6);
            if out.strain.last().is_none_or(|l| l.1 != v) {
                out.strain.push((c.at, v));
            }
        }
        out.cries.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
    pub fn between(&self, a: f32, b: f32) -> impl Iterator<Item = &Cry> {
        self.cries.iter().filter(move |c| c.0 > a && c.0 <= b).map(|c| &c.1)
    }
    pub fn strain(&self, t: f32) -> f32 {
        self.strain.iter().rev().find(|s| s.0 <= t).map_or(0., |s| s.1)
    }
}
/// What the page hears about: only what is new since the last frame.
#[derive(Default)]
pub struct Ear {
    mood: Option<(i32, i32)>,
}
impl Ear {
    /// `fight` is 0 in the shop and 1 in a fight.
    pub fn hear<'a>(&mut self, cries: impl Iterator<Item = &'a Cry>, fight: f32, strain: f32) {
        let play: Vec<_> = cries.map(|c| serde_json::json!([c.kind, r2(c.gain), r2(c.pitch), r2(c.x / W * 2. - 1.)])).collect();
        let mood = ((c01(fight) * 40.) as i32, (c01(strain) * 40.) as i32);
        let new = self.mood != Some(mood);
        if play.is_empty() && !new {
            return;
        }
        let mut v = serde_json::Map::new();
        if new {
            self.mood = Some(mood);
            v.insert("mood".into(), serde_json::json!([mood.0 as f32 / 40., mood.1 as f32 / 40.]));
        }
        if !play.is_empty() {
            v.insert("play".into(), play.into());
        }
        super::page::gameSound(&serde_json::Value::Object(v).to_string());
    }
}
fn r2(x: f32) -> f64 {
    (x as f64 * 100.).round() / 100.
}

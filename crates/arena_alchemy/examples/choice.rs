//! Offline shop continuations. Commands and sample design in theory/DECISIONS.md.
use arena_alchemy::{bot::replay::Shopper, *};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[path = "choice/comparison.rs"]
mod comparison;
use comparison::*;

#[path = "choice/partners.rs"]
mod partners;
#[path = "choice/record.rs"]
mod record;
#[path = "choice/shelf.rs"]
mod shelf;
#[path = "choice/spend.rs"]
mod spend;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Snapshot {
    run: Run,
    // At the start of the row, before this row affects the bot's intent.
    bot: Shopper,
    bought: Vec<String>,
}

fn read_lines<T: serde::de::DeserializeOwned>(path: &str) -> Vec<T> {
    BufReader::new(fs::File::open(path).unwrap())
        .lines()
        .map(|s| serde_json::from_str(&s.unwrap()).unwrap())
        .collect()
}
fn line<T: Serialize>(w: &mut impl Write, data: &T) {
    serde_json::to_writer(&mut *w, data).unwrap();
    writeln!(w).unwrap();
}
fn observe(c: &Content, t: &Tower, seed: u32, neutral: bool, quick: bool) -> Vec<Snapshot> {
    let mut r = Run::new(c, t, seed);
    let mut bot = Shopper::new(seed, neutral, quick);
    let mut out = vec![];
    while !r.over {
        let start = bot;
        let mut shop = r.clone();
        // Keep the hidden enemy out of the saved data. Outcomes use a fresh one.
        shop.opponent.team.clear();
        shop.opponent.origin = Origin {
            wins: 0,
            losses: 0,
            strategy: String::new(),
        };
        bot.see(c, &r);
        let mut bought = vec![];
        for a in bot.plan(c, t, &r) {
            if let Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } = a {
                bought.push(r.offers[offer].as_ref().unwrap().unit.looks[0].clone());
            }
            r.act_with_log(c, t, a, Log::Result).unwrap();
        }
        out.push(Snapshot {
            run: shop,
            bot: start,
            bought,
        });
    }
    out
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Arm {
    Buy,
    Pass,
    Blank,
    Peer,
    Matched,
    Stack,
    Free,
    Hold,
    HoldBlank,
    NoTrigger,
    NoAbility,
    // Negative controls only. Twin plays the identical offer. Stat and
    // StatBlank both lack the signature even when the body is strong.
    Twin,
    Stat,
    StatBlank,
}
#[derive(Clone, Debug, Deserialize)]
struct Job {
    index: usize,
    slot: usize,
    peer: String,
    seed: u32,
    arms: Vec<Arm>,
    reps: usize,
    panel: usize,
    quick: bool,
    #[serde(default)]
    short: bool,
    #[serde(default)]
    story: bool,
    #[serde(default)]
    trace: bool,
    #[serde(default)]
    stat_factor: Option<u32>,
}
struct Study<'a> {
    content: &'a Content,
    practice: &'a Tower,
    test: &'a Tower,
    check: &'a Tower,
    quiet: Trigger,
}

#[derive(Clone, Copy)]
struct Draws {
    opponent: u32,
    roll: u32,
    fight: u32,
    check: u32,
}
fn futures(seed: u32, n: usize) -> Vec<Draws> {
    let mut rng = Rng(seed);
    (0..n)
        .map(|_| Draws {
            opponent: rng.draw(),
            roll: rng.draw(),
            fight: rng.draw(),
            check: rng.draw(),
        })
        .collect()
}

/// Direct stacks consume an offered node. A later manual stack can move
/// those levels again. Track this separately from trigger and ability credit.
fn follow_levels(r: &Run, a: &Action, carrier: &mut u32) {
    let (source, into) = match *a {
        Action::BuyAndStack { offer, into } => (&r.offers[offer].as_ref().unwrap().unit, into),
        Action::Stack { from, into } => (r.at(from).unwrap(), into),
        _ => return,
    };
    let n = &source.nodes[0];
    if n.key == *carrier {
        *carrier = r
            .at(into)
            .unwrap()
            .nodes
            .iter()
            .find(|x| x.ability == n.ability)
            .unwrap()
            .key;
    }
}

fn step(
    r: &mut Run,
    c: &Content,
    t: &Tower,
    a: Action,
    notes: &mut record::Turn,
    carrier: &mut u32,
) {
    follow_levels(r, &a, carrier);
    match a {
        Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } => {
            let u = &r.offers[offer].as_ref().unwrap().unit;
            notes.buys.push(u.looks[0].clone());
            notes.stacks += usize::from(matches!(a, Action::BuyAndStack { .. }));
        }
        Action::Fuse { .. } => notes.fuses += 1,
        Action::Reroll => notes.rolls += 1,
        _ => (),
    }
    assert!(r.act_with_log(c, t, a, Log::Result).unwrap().is_none());
}

// A later fusion can reacquire the same *kind* of trigger after the
// original was discarded. Never give that credit to the first purchase.
// Conservatively give neither donor exclusive credit when both match.
fn at_seal(r: &Run, key: u32, owner: Option<Trigger>) -> Option<Trigger> {
    let f = r.fusion.as_ref().unwrap();
    let u = r.at(f.unit).unwrap();
    if u.nodes.iter().any(|n| n.key == key)
        && (Some(u.trigger) != owner || f.other.trigger == u.trigger)
    {
        return None;
    }
    owner
}

impl Study<'_> {
    fn play(&self, s: &Snapshot, j: &Job, arm: Arm, draws: &[Draws]) -> Option<record::Outcome> {
        self.continue_shop(s, j, arm, draws, true)
    }

    fn continue_shop(
        &self,
        s: &Snapshot,
        j: &Job,
        arm: Arm,
        draws: &[Draws],
        untouched: bool,
    ) -> Option<record::Outcome> {
        use Arm::*;
        let mut r = s.run.clone();
        let mut shopper = s.bot;
        shopper.quick = j.quick;
        let mut c = self.content.clone();
        if shopper.neutral {
            c.law.probe.no_links = true;
        }
        let offer = r.offers[j.slot].as_mut().unwrap();
        let key = offer.unit.id;
        let name = offer.unit.looks[0].clone();
        if matches!(arm, Peer | Matched) {
            let donor = c.hero(&j.peer).unwrap();
            assert!(donor.tier <= c.tier(r.floor));
            let mut other = make(&c, key, donor);
            if arm == Matched {
                other.p = offer.unit.p;
                other.hp = offer.unit.hp;
                other.nodes[0].level = offer.unit.nodes[0].level;
            }
            offer.unit = other;
        }
        let mut carrier = key;
        let level = offer.unit.nodes[0].level;
        let trigger = offer.unit.trigger;
        let mut owner = Some(trigger);
        let alt = muted(&c, self.quiet, trigger);
        if matches!(arm, Stat | StatBlank) {
            // Deliberately conspicuous stat donor, stripped of both effects.
            let factor = j.stat_factor.unwrap_or(2);
            offer.unit.hp = offer.unit.hp.saturating_mul(factor).clamp(1, CAP);
            offer.unit.p = offer.unit.p.saturating_mul(factor).min(CAP);
        }
        if matches!(arm, Blank | HoldBlank | NoTrigger | Stat | StatBlank) {
            c = alt.clone();
            offer.unit.trigger = self.quiet;
            owner = None;
        }
        if matches!(arm, Blank | HoldBlank | NoAbility | Stat | StatBlank) {
            c.law.probe.omit_node = Some(key);
        }
        let mut out = record::Outcome::new(arm);
        for (i, d) in draws.iter().enumerate() {
            if r.over || (i > 0 && j.short) || (j.trace && i >= 3) {
                break;
            }
            // The samples used to plan are disjoint from the actual enemy
            // pool AND the replay panel. Rerolls can spend different amounts
            // of gold. Resynchronise the streams at each shop and battle.
            r.rng = Rng(d.roll);
            if i > 0 || untouched {
                shopper.see(&c, &r);
            }
            let mut notes = record::Turn::default();
            let mut actions = vec![];
            if i == 0 {
                if arm == Pass {
                    // Pass all copies in this initial row. Later rolls are free
                    // to find the hero again. No change to future shop odds.
                    for o in &mut r.offers {
                        if o.as_ref().is_some_and(|x| x.unit.looks[0] == name) {
                            *o = None
                        }
                    }
                } else if arm != Free {
                    for a in shopper.field(&c, self.practice, &r, j.slot, arm == Stack)? {
                        if j.story {
                            actions.push(a.clone());
                        }
                        step(&mut r, &c, self.test, a, &mut notes, &mut carrier);
                    }
                }
            }
            // Never provide the scored enemy to planning. A plan includes
            // contingent shopping after rerolls, which use the live shop RNG.
            let hold = i == 0 && matches!(arm, Hold | HoldBlank);
            let plan = shopper.plan_holding(&c, self.practice, &r, hold.then_some(key));
            assert_eq!(plan.last(), Some(&Action::StartFight));
            for a in plan {
                if j.story {
                    actions.push(a.clone());
                }
                if !matches!(a, Action::StartFight) {
                    if a == Action::Seal {
                        owner = at_seal(&r, key, owner);
                    }
                    step(&mut r, &c, self.test, a, &mut notes, &mut carrier);
                }
            }
            if hold {
                assert!(r.team.iter().any(|u| u.nodes.iter().any(|n| n.key == key)));
            }
            r.validate(&c).unwrap();
            let floor = r.floor;
            r.opponent = self.test.pick(floor, &mut Rng(d.opponent)).clone();
            let status = r.clone();
            r.rng = Rng(d.fight);
            let f = r.act(&c, self.test, Action::StartFight).unwrap().unwrap();
            if j.story {
                out.stories
                    .push(serde_json::json!({"floor":floor, "actions":actions,
                    "team":status.team,"enemy":status.opponent.team,"seed":f.seed,"fight":f}));
            }
            // Grade the very same formations independently at equal initiative.
            notes.measure(&status, &f, key, owner, carrier);
            if j.trace {
                out.boards.push(partners::Board {
                    floor,
                    team: status.team.clone(),
                    key,
                    owner,
                    seed: d.check,
                });
            }
            if i < 3 && j.panel > 0 {
                let panel = record::Audit {
                    content: &c,
                    alt: &alt,
                    quiet: self.quiet,
                    field: self.check,
                    key,
                    trigger: owner,
                    carrier,
                    level,
                    n: j.panel,
                    seed: d.check,
                };
                notes.score = Some(panel.rate(&status, arm == Buy));
            }
            out.turns.push(notes);
            // The next matched opponent is only assigned after decisions.
            r.opponent.team.clear();
        }
        out.clear = r.won;
        out.lives = r.lives;
        Some(out)
    }

    fn evaluate(&self, s: &Snapshot, j: &Job) -> serde_json::Value {
        let mut rng = Rng(j.seed);
        let mut futures_data = Vec::new();
        for _ in 0..j.reps {
            let future = rng.draw();
            let draws = futures(future, self.content.floors);
            let results = j
                .arms
                .iter()
                .filter_map(|&arm| self.play(s, j, arm, &draws))
                .collect::<Vec<_>>();
            futures_data.push(serde_json::json!({"draw":future,"arms":results}));
        }
        serde_json::json!({"index":j.index,"slot":j.slot,"peer":j.peer,
            "hero":s.run.offers[j.slot].as_ref().unwrap().unit.looks[0],
            "run":s.run.seed,"floor":s.run.floor,"seed":j.seed,"futures":futures_data})
    }
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    let mut c = Content::load(&fs::read_to_string(&a[1]).unwrap()).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    if a[0] == "validate" {
        assert_eq!(a.len(), 2, "validate CONTENT");
        let _ = quiet_slot(&c);
        for h in &c.heroes {
            make(&c, 1, h).validate(&c).unwrap();
        }
        println!("{} offers checked", c.heroes.len());
        return;
    }
    let tower = |path: &str| Tower::load(&c, &fs::read_to_string(path).unwrap()).unwrap();
    let practice = tower(&a[2]);
    let n = |k: usize| a[k].parse::<usize>().unwrap();
    match a[0].as_str() {
        "shops" => {
            assert_eq!(
                a.len(),
                9,
                "shops CONTENT PRACTICE OUT SEED N THREADS NEUTRAL QUICK"
            );
            let mut w = BufWriter::new(fs::File::create(&a[3]).unwrap());
            let neutral = n(7) == 1;
            if neutral {
                c.law.probe.no_links = true;
            }
            let seed = n(4) as u32;
            for batch in (0..n(5)).collect::<Vec<_>>().chunks(24) {
                let rows = parallel_map(batch, n(6), |&i| {
                    observe(&c, &practice, seed + i as u32, neutral, n(8) == 1)
                });
                for sample in rows {
                    for snap in sample {
                        line(&mut w, &snap)
                    }
                }
            }
            w.flush().unwrap();
        }
        "shelf" => {
            assert_eq!(
                a.len(),
                10,
                "shelf CONTENT PRACTICE TEST CHECK OUT SEED N THREADS COLOURS"
            );
            let test = tower(&a[3]);
            let check = tower(&a[4]);
            let lab = Study {
                content: &c,
                practice: &practice,
                test: &test,
                check: &check,
                quiet: quiet_slot(&c),
            };
            let colours: Vec<Colour> = serde_json::from_str(&a[9]).unwrap();
            let mut w = BufWriter::new(fs::File::create(&a[5]).unwrap());
            shelf::sample(&lab, &colours, n(6) as u32, n(7), n(8), &mut w);
        }
        "spend" => {
            assert_eq!(
                a.len(),
                9,
                "spend CONTENT PRACTICE TEST CHECK SNAP OUT SEED THREADS"
            );
            let test = tower(&a[3]);
            let check = tower(&a[4]);
            let lab = Study {
                content: &c,
                practice: &practice,
                test: &test,
                check: &check,
                quiet: quiet_slot(&c),
            };
            let rows = read_lines::<Snapshot>(&a[5]);
            let mut out = BufWriter::new(fs::File::create(&a[6]).unwrap());
            spend::sample(&lab, &rows, n(7) as u32, n(8), &mut out);
            out.flush().unwrap();
        }
        "branch" | "partners" => {
            assert_eq!(
                a.len(),
                9,
                "branch CONTENT PRACTICE TEST CHECK SNAP JOBS OUT THREADS"
            );
            let test = tower(&a[3]);
            let check = tower(&a[4]);
            let sample = read_lines::<Snapshot>(&a[5]);
            let jobs = read_lines::<Job>(&a[6]);
            let mut w = BufWriter::new(fs::File::create(&a[7]).unwrap());
            let lab = Study {
                content: &c,
                practice: &practice,
                test: &test,
                check: &check,
                quiet: quiet_slot(&c),
            };
            let profiles = (a[0] == "partners").then(|| partners::profiles(&lab));
            for batch in jobs.chunks(32) {
                for result in parallel_map(batch, n(8), |j| {
                    if let Some(fields) = &profiles {
                        partners::evaluate(&lab, &sample[j.index], j, fields)
                    } else {
                        lab.evaluate(&sample[j.index], j)
                    }
                }) {
                    line(&mut w, &result);
                }
                w.flush().unwrap();
            }
        }
        _ => panic!("expected shops, branch, partners, spend or shelf"),
    }
}

#[cfg(test)]
#[path = "choice/tests.rs"]
mod tests;

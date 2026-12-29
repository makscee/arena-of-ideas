//! What part of an authored mechanic earns wins? Paired replay on a
//! fixed team and field with a single component muted on team A only.
use arena_alchemy::{Ability as A, Component as C, EventKind as E, Trigger as T, *};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}

type Counts = BTreeMap<String, u32>;

fn source(team: &[Unit], unit: &str) -> &'static str {
    let i = unit[1..].parse::<usize>().unwrap() - 1;
    let u = &team[i];
    match (u.looks.iter().any(|a| a == "Saboteur"), u.trigger) {
        (true, T::Start) => "start",
        (true, _) => "startMoved",
        (false, T::Adeath) => "death",
        (false, _) => "deathMoved",
    }
}

fn counts(f: &Fight, team: &[Unit], out: &mut Counts) {
    let mut add = |key: &str| *out.entry(key.into()).or_default() += 1;
    let mut theft = false;
    let mut rob = false;
    let mut thorns = false;
    let mut resources = BTreeSet::new();
    for e in &f.events {
        match &e.kind {
            E::Node {
                unit,
                ability,
                fizzle: false,
                targets,
                ..
            } if unit.starts_with('A') => match *ability {
                A::Rob => {
                    rob = true;
                    let donor = source(team, unit);
                    add("uses");
                    add(&format!("{donor}_uses"));
                    if let Some(what) = targets.iter().find_map(|effect| match effect.effect {
                        Change::Rob { rob, what } if rob > 0 => Some(what),
                        _ => None,
                    }) {
                        add("steals");
                        add(&format!("{donor}_steals"));
                        add(&format!("theft_{what:?}"));
                        theft = true;
                    } else {
                        assert!(
                            targets
                                .iter()
                                .any(|t| matches!(t.effect, Change::Damage { .. }))
                        );
                        add("fallback");
                    }
                }
                A::Thorns => add("givesThorns"),
                A::Siphon => {
                    add("siphons");
                    if targets
                        .iter()
                        .any(|t| matches!(t.effect, Change::Vitality{vitality} if vitality>0))
                    {
                        add("overheals");
                    }
                }
                A::Blessing | A::Grow => add("growth"),
                _ => {}
            },
            E::Trigger { unit, trigger, .. } if unit.starts_with('A') => {
                let Some(i) = e.cause else { continue };
                match &f.events[i].kind {
                    E::Node {
                        unit: src,
                        ability,
                        targets,
                        ..
                    } if src.starts_with('A') => match (*ability, *trigger) {
                        (A::Rob, T::Arob) => {
                            if targets
                                .iter()
                                .any(|v| matches!(v.effect, Change::Rob{rob,..} if rob>0))
                            {
                                add("heardTheft");
                            } else {
                                add("heardFallback");
                            }
                        }
                        (A::Rob, T::Ashield | T::Ahp | T::Apower) => {
                            // Count separate listeners but also distinct Rob actions with >=1 listener.
                            add("wakes");
                            if resources.insert(i) {
                                add("linked");
                                add(&format!("{}_linked", source(team, src)));
                            }
                        }
                        (A::Siphon, T::Ahp) => add("siphonLinks"),
                        (A::Blessing | A::Grow, T::Ahp) => add("growthHp"),
                        (A::Blessing | A::Grow, T::Apower) => add("growthPower"),
                        _ => {}
                    },
                    E::Death { unit, .. } if *trigger == T::Anydeath => {
                        add("deaths");
                        if unit.as_bytes()[1] == b't' {
                            add("tokenDeath");
                        }
                        if unit.starts_with('A') {
                            add("ownDeath");
                        }
                    }
                    _ => {}
                }
            }
            E::Slam { hits, .. } => {
                for p in hits.iter().flat_map(|h| &h.parts) {
                    if p.node == OriginNode::Kind(DamageKind::Thorns)
                        && p.src.as_deref().is_some_and(|s| s.starts_with('A'))
                    {
                        thorns = true;
                        add("returns");
                    }
                }
            }
            _ => {}
        }
    }
    if theft {
        add("theftFights");
    }
    if rob {
        add("robFights");
    }
    if thorns {
        add("returnFights");
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        5,
        "components CONTENT FIXED_TOWER SAMPLE OUT SEED"
    );
    let mut c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&args[1]).unwrap()).unwrap();
    let sample = BufReader::new(fs::File::open(&args[2]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&args[3]).unwrap());
    let round: u32 = args[4].parse().unwrap();
    for line in sample.lines() {
        let Trace { seed, board } = serde_json::from_str(&line.unwrap()).unwrap();
        let Some(Board { team }) = board else {
            writeln!(out, "{}", json!({"seed":seed,"tests":0})).unwrap();
            continue;
        };
        let has = |a| team.iter().flat_map(|u| &u.nodes).any(|n| n.ability == a);
        let hear = |ear| team.iter().any(|u| u.trigger == ear);
        let both = has(A::Grow) || has(A::Blessing);
        let variants = [
            (C::RobAsHit, has(A::Rob)),
            (C::OnlyTheftWakes, hear(T::Arob) && has(A::Rob)),
            (C::SiphonAsHit, has(A::Siphon)),
            (C::NoRetaliation, has(A::Thorns)),
            (C::IgnoreSummonedDeaths, hear(T::Anydeath)),
            (C::GrowthPower, both),
            (C::GrowthHp, both),
        ];
        let relevant: Vec<_> = variants
            .iter()
            .filter_map(|(a, yes)| yes.then_some(*a))
            .collect();
        let mut arms: BTreeMap<_, [u32; 6]> = relevant
            .iter()
            .map(|a| (format!("{a:?}"), [0; 6]))
            .collect();
        let mut rng = Rng(seed ^ round);
        let mut wins = 0;
        let mut events = Counts::new();
        let mut tests = 0;
        for foe in &t.floors[8] {
            let z = rng.draw() & !1;
            for s in [z, z | 1] {
                c.law.probe.component = None;
                let f = fight(
                    &c,
                    &team,
                    &foe.team,
                    s,
                    if relevant.is_empty() {
                        Log::Result
                    } else {
                        Log::Full
                    },
                );
                let win = f.winner == Winner::A;
                wins += u32::from(win);
                tests += 1;
                if !relevant.is_empty() {
                    counts(&f, &team, &mut events);
                }
                for a in &relevant {
                    c.law.probe.component = Some(*a);
                    let muted = fight(&c, &team, &foe.team, s, Log::Result);
                    let other = muted.winner == Winner::A;
                    let diff = arms.get_mut(&format!("{a:?}")).unwrap();
                    let k = 2 * (s & 1) as usize;
                    diff[k] += u32::from(win && !other);
                    diff[k + 1] += u32::from(!win && other);
                    diff[4] += u32::from(f.winner == Winner::Draw);
                    diff[5] += u32::from(muted.winner == Winner::Draw);
                }
            }
        }
        let looks: Vec<_> = team.iter().flat_map(|u| &u.looks).collect();
        writeln!(
            out,
            "{}",
            json!({"seed":seed,"tests":tests,"wins":wins,"names":looks,
            "supply":has(A::Treant)||has(A::Plague),"summon":hear(T::Asummon),
            "events":events,"arms":arms})
        )
        .unwrap();
    }
    out.flush().unwrap();
}

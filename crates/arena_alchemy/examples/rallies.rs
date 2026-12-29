//! Conservative proof of returns through damage. Do not guess who caused a
//! multi-target or multi-source Slam. Source and node must agree with the log.
use EventKind as E;
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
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
#[derive(Serialize, Default, Debug)]
struct Evidence {
    direct: bool,
    via_hit: bool,
    solo: bool,
    solo_hit: bool,
    chain: Vec<usize>,
    mixed: bool,
    /// Distinct ordered trigger paths. A repeated path only counts once per battle.
    paths: Vec<Vec<Trigger>>,
}

fn sole(f: &Fight, e: &Event) -> Option<usize> {
    let E::Slam { kind, hits } = &e.kind else {
        return None;
    };
    if kind != "chain" || hits.len() != 1 || hits[0].parts.len() != 1 {
        return None;
    }
    let h = &hits[0];
    let part = &h.parts[0];
    let src = part.src.as_ref()?;
    let OriginNode::Index(idx) = part.node else {
        return None;
    };
    let mut matching=f.events[..e.i].iter().rev()
        .take_while(|v|v.turn==e.turn && !matches!(v.kind,E::Slam{..}|E::Fatigue{..}))
        .filter(|v|matches!(&v.kind,E::Node{unit,node,targets,..} if unit==src && *node==idx &&
            targets.iter().any(|t|t.unit==h.unit && matches!(t.effect,Change::Damage{a,c,..} if a==part.a && c==part.c))));
    let i = matching.next()?.i;
    matching.next().is_none().then_some(i)
}

fn trace(f: &Fight) -> Evidence {
    let mut result = Evidence::default();
    for e in &f.events {
        let E::Trigger { unit, .. } = &e.kind else {
            continue;
        };
        if !unit.starts_with('A') {
            continue;
        }
        let mut path = vec![e.i];
        let (mut current, mut another, mut hit, mut enemy) = (e, false, false, false);
        while let Some(k) = match current.kind {
            E::Slam { .. } => {
                hit = true;
                sole(f, current)
            }
            _ => current.cause,
        } {
            if k >= current.i {
                break;
            }
            current = &f.events[k];
            if current.turn != e.turn {
                break;
            }
            if let E::Trigger { unit: other, .. } = &current.kind {
                path.push(k);
                if unit == other {
                    if enemy {
                        result.mixed = true;
                    } else if another {
                        result.direct |= !hit;
                        result.via_hit |= hit;
                        let triggers = path
                            .iter()
                            .rev()
                            .map(|&i| match &f.events[i].kind {
                                E::Trigger { trigger, .. } => *trigger,
                                _ => unreachable!(),
                            })
                            .collect::<Vec<_>>();
                        if !result.paths.contains(&triggers) {
                            result.paths.push(triggers);
                        }
                        if path.len() > result.chain.len() {
                            path.reverse();
                            result.chain = path;
                        }
                    } else {
                        result.solo |= !hit;
                        result.solo_hit |= hit;
                    }
                    break;
                }
                another = true;
                enemy |= other.starts_with('B');
            }
        }
    }
    result
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 7,
        "rallies CONTENT OUT N FOES THREADS SEED SAMPLES... [or --one TEAM FOE FIGHT_SEED]"
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let arg = |k: usize| a[k].parse::<usize>().unwrap();
    let one = a.iter().position(|k| k == "--one");
    let mut all = vec![];
    for path in &a[6..one.unwrap_or(a.len())] {
        for line in BufReader::new(fs::File::open(path).unwrap()).lines() {
            let t: Trace = serde_json::from_str(&line.unwrap()).unwrap();
            if t.board.is_some() {
                all.push(t);
            }
        }
    }
    let mut out = BufWriter::new(fs::File::create(&a[1]).unwrap());
    if let Some(k) = one {
        let team = |seed: u32| {
            &all.iter()
                .find(|t| t.seed == seed)
                .unwrap()
                .board
                .as_ref()
                .unwrap()
                .team
        };
        let (x, y) = (team(arg(k + 1) as u32), team(arg(k + 2) as u32));
        let f = fight(&c, x, y, arg(k + 3) as u32, Log::Full);
        let evidence = trace(&f);
        serde_json::to_writer(
            out,
            &serde_json::json!({"team":x,"enemy":y,"fight":f,"evidence":evidence}),
        )
        .unwrap();
        return;
    }
    let (n, foes, threads) = (arg(2), arg(3), arg(4));
    let mut rng = Rng(arg(5) as u32);
    for j in (1..all.len()).rev() {
        all.swap(j, rng.index(j + 1));
    }
    let mut seen = std::collections::BTreeSet::new();
    assert!(all.iter().all(|t| seen.insert(t.seed)));
    let n = n.min(all.len() - foes);
    let base = rng.draw();
    let rows = parallel_map(&all[..n], threads, |t| {
        let mut rng = Rng(t.seed.wrapping_add(base));
        let mut encounters = vec![];
        for enemy in &all[n..n + foes] {
            let seed = rng.draw() & !1;
            for coin in [0, 1] {
                let b = &t.board.as_ref().unwrap().team;
                let other = &enemy.board.as_ref().unwrap().team;
                let f = fight(&c, b, other, seed | coin, Log::Full);
                let evidence = trace(&f);
                encounters.push(serde_json::json!({"seed":f.seed,"team":t.seed,"foe":enemy.seed,
                    "win":f.winner,"e":evidence,"turns":f.turns,"hit":f.biggest_hit,"spent":f.spent}));
            }
        }
        encounters
    });
    for row in rows.iter().flatten() {
        serde_json::to_writer(&mut out, &row).unwrap();
        writeln!(out).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn piece(t: Trigger, a: Ability, d: Side) -> Unit {
        Unit {
            id: 1,
            looks: vec!["test".into()],
            battles: 1,
            trigger: t,
            p: 1,
            hp: 200,
            nodes: vec![Node {
                key: 1,
                ability: a,
                level: 2,
                parent: -1,
                dir: d,
            }],
        }
    }
    #[test]
    fn one_hit_a_time_proves_a_loop_and_two_hits_are_ambiguous() {
        let mut c = Content::default();
        let mut bolt = c.abilities[&Ability::Shot].clone();
        bolt.acts = vec![Act {
            verb: Verb::Hit,
            thing: None,
            me: false,
        }];
        c.abilities.insert(Ability::Y1, bolt);
        let mut ear = c.triggers[&Trigger::Ehurt].clone();
        ear.hear = Some(Hear {
            on: On::Hurt,
            who: Who::Front,
            whose: Whose::Theirs,
            take: None,
            every: 1,
        });
        c.triggers.insert(Trigger::X0, ear);
        c.law.probe.external = true;
        let plain = piece(Trigger::Esummon, Ability::Shield, Side::Up);
        let listening = piece(Trigger::X0, Ability::Y1, Side::Right);
        let foe = [plain.clone()];
        let f = fight(&c, &[plain.clone(), listening.clone()], &foe, 0, Log::Full);
        let e = f
            .events
            .iter()
            .find(|e| matches!(&e.kind,E::Slam{hits,..} if hits.len()==1 && hits[0].parts.len()==1))
            .unwrap();
        assert!(sole(&f, e).is_some());
        assert!(!trace(&f).via_hit);
        let f = fight(
            &c,
            &[plain, listening.clone(), listening],
            &foe,
            0,
            Log::Full,
        );
        let both = f
            .events
            .iter()
            .find(|e| matches!(&e.kind,E::Slam{hits,..} if hits.len()==1 && hits[0].parts.len()==2))
            .unwrap();
        assert!(sole(&f, both).is_none());
        assert!(!trace(&f).via_hit);
    }

    #[test]
    fn shield_and_single_hit_return_to_the_same_two_allies() {
        let mut c = Content::default();
        for (t, event, whose, who) in [
            (Trigger::X0, On::Shield, Whose::Ours, Who::Near),
            (Trigger::X1, On::Hurt, Whose::Theirs, Who::Front),
        ] {
            let mut d = c.triggers[&Trigger::Ashield].clone();
            d.hear = Some(Hear {
                on: event,
                who,
                whose,
                take: None,
                every: 1,
            });
            c.triggers.insert(t, d);
        }
        let mut guard = c.abilities[&Ability::Shield].clone();
        guard.acts = vec![Act {
            verb: Verb::Give,
            thing: Some(Thing::Shield),
            me: false,
        }];
        let mut shot = c.abilities[&Ability::Shot].clone();
        shot.acts = vec![Act {
            verb: Verb::Hit,
            thing: None,
            me: false,
        }];
        c.abilities.insert(Ability::Y1, guard);
        c.abilities.insert(Ability::Y2, shot);
        let front = piece(Trigger::Esummon, Ability::Shield, Side::Up);
        let a = [
            front.clone(),
            piece(Trigger::X0, Ability::Y2, Side::Right),
            piece(Trigger::X1, Ability::Y1, Side::Up),
        ];
        let f = fight(&c, &a, &[front], 0, Log::Full);
        let e = trace(&f);
        assert!(e.via_hit && !e.direct);
        assert_eq!(e.chain.len(), 3);
        assert!(
            e.paths
                .iter()
                .any(|t| t == &[Trigger::X0, Trigger::X1, Trigger::X0]
                    || t == &[Trigger::X1, Trigger::X0, Trigger::X1])
        );
    }
}

//! Combat probes shared by the browser and the seeded roster report.
use super::{Entry, POOL};
use crate::constellation::{
    combat::{self, Kind, Report},
    graph::{self, Fusion, Unit},
    *,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub fn entry(hero: &str) -> &'static Entry {
    POOL.iter().find(|e| e.hero == hero).expect("catalog hero")
}

#[derive(Default, Serialize, Clone, Copy, Debug)]
pub struct Stats {
    pub fights: u32,
    pub wins: u32,
    pub draws: u32,
    pub alive: u32,
    pub casts: u32,
    pub stopped: u32,
    pub misses: u32,
    pub repeats: u32,
    pub useful: u32,
    pub first_sum: u32,
    pub damage: u32,
    pub peak: u32,
    pub peak_hp: u32,
    pub peak_result: &'static str,
    pub silent: u32,
}

impl Stats {
    /// Count each successful root once. A contact, including a full block,
    /// is a valid target. A grant alone is not evidence that a status paid off.
    pub fn record(&mut self, r: &Report, owner: SourceId) {
        self.fights += 1;
        self.wins += u32::from(r.winner == Some(0));
        self.draws += u32::from(r.winner.is_none());
        let beats = &r.replay.beats;
        self.alive += u32::from(
            beats
                .last()
                .unwrap()
                .hp
                .iter()
                .any(|&(id, h)| id == owner && h > 0),
        );
        let mut roots = BTreeSet::new();
        let mut reached = BTreeSet::new();
        let mut applications = BTreeSet::new();
        let mut first = None;
        let mut damage = 0;
        let mut removed = 0;
        let mut previous: &[(SourceId, u16)] = &[];
        for (frame, beat) in r.frames.iter().zip(beats) {
            // Attribute simultaneous damage in event order, capped by the
            // previous snapshot. The opening beat has normal strikes only.
            let mut available = previous.to_vec();
            for e in beat.waves.iter().flatten() {
                let mut lost = 0;
                if e.hp_delta < 0
                    && let Some((_, hp)) = available.iter_mut().find(|(id, _)| *id == e.target)
                {
                    lost = (*hp).min(e.hp_delta.unsigned_abs());
                    *hp -= lost;
                }
                let d = &r.details[&e.id];
                // A dying caster can spend Curse on Death without taking damage.
                // Count its actual Hit, never the consumption on Activate.
                if d.kind != Kind::Activate
                    && e.consumed.iter().any(|c| applications.contains(&c.status))
                {
                    first.get_or_insert(frame.turn);
                }
                if e.source != owner {
                    continue;
                }
                match d.kind {
                    Kind::Activate => {
                        roots.insert(e.id);
                        continue;
                    }
                    Kind::Prevent => {
                        self.stopped += 1;
                        continue;
                    }
                    Kind::Strike | Kind::Death | Kind::Fatigue | Kind::Displaced => continue,
                    _ => {}
                }
                if let Some(id) = e.cause.filter(|c| roots.contains(c)) {
                    reached.insert(id);
                }
                applications.extend(d.granted.iter().copied());
                if !matches!(d.kind, Kind::Grant | Kind::Sacrifice)
                    && (d.kind != Kind::Hit || e.hp_delta < 0 || !e.consumed.is_empty())
                {
                    first.get_or_insert(frame.turn);
                }
                if matches!(d.kind, Kind::Hit | Kind::Plague | Kind::Steal) && e.hp_delta < 0 {
                    damage += u32::from(e.hp_delta.unsigned_abs());
                    removed += u32::from(lost);
                }
            }
            previous = &beat.hp;
        }
        self.damage += damage;
        if damage > self.peak {
            self.peak = damage;
            self.peak_hp = removed;
            self.peak_result = match r.winner {
                Some(0) => "win",
                None => "draw",
                _ => "loss",
            };
        }
        self.casts += roots.len() as u32;
        self.misses += (roots.len() - reached.len()) as u32;
        self.silent += u32::from(roots.is_empty());
        self.repeats += u32::from(reached.len() > 1);
        if let Some(turn) = first {
            self.useful += 1;
            self.first_sum += u32::from(turn);
        }
    }
}

pub fn fight(sides: [&[Unit]; 2], seed: u64) -> Result<Report, combat::Error> {
    combat::simulate(combat::Battle {
        id: ReplayId(186),
        seed,
        teams: sides.map(|line| {
            line.iter()
                .map(|u| combat::Fighter {
                    graph: u.graph.clone(),
                    power: u.body.power,
                    hp: u.body.health,
                })
                .collect()
        }),
    })
}

/// Digger supplies the exact triple. Both bodies keep Missile 1, with the
/// same Expose 3 aimed at the attacker. Only the root's direction changes.
pub fn missile(hero: &str, fused: bool, equal: bool) -> Unit {
    let e = entry(hero);
    let mut unit = e.unit(1);
    if fused {
        let mut donor = entry("Digger").unit(20);
        for _ in 0..2 {
            donor.stack("Digger").unwrap();
        }
        let mut f = Fusion::new(&unit, &donor).unwrap();
        f.clear();
        let root = unit.graph.nodes[0].id;
        let charge = donor.donors[0].node;
        f.place(charge, root, e.direction).unwrap();
        f.place(unit.donors[0].node, charge, Direction::Up).unwrap();
        unit = f.confirm().unwrap();
    }
    if equal {
        unit.body.power = 2;
        unit.body.health = 4;
    }
    unit
}

#[derive(Deserialize)]
pub struct Setup {
    pub hero: String,
    pub allies: Vec<String>,
    pub enemy: Vec<String>,
    pub front: bool,
    pub equal: bool,
    pub fused: bool,
    pub seed: u32,
}

pub fn play(s: Setup) -> Result<serde_json::Value, String> {
    let known = |h: &str| POOL.iter().any(|e| e.hero == h);
    if !known(&s.hero)
        || s.allies.len() > 4
        || s.allies.iter().any(|h| !known(h) || *h == s.hero)
        || s.allies.iter().collect::<BTreeSet<_>>().len() != s.allies.len()
        || !(1..=5).contains(&s.enemy.len())
        || s.enemy.iter().any(|h| !known(h))
        || s.enemy.iter().collect::<BTreeSet<_>>().len() != s.enemy.len()
        || s.fused
            && s.allies.iter().any(|h| {
                h == if s.hero == "Caster" {
                    "Planter"
                } else {
                    "Digger"
                }
            })
    {
        return Err("Choose distinct heroes on each side, including donors.".into());
    }
    let focus = if matches!(s.hero.as_str(), "Passer" | "Wizard") {
        missile(&s.hero, s.fused, s.equal)
    } else if s.hero == "Caster" && s.fused {
        let mut caster = entry("Caster").unit(1);
        for _ in 0..2 {
            caster.stack("Caster").unwrap();
        }
        let planter = entry("Planter").unit(20);
        let mut f = Fusion::new(&caster, &planter).unwrap();
        f.clear();
        let tree = planter.donors[0].node;
        f.place(tree, caster.graph.nodes[0].id, Direction::Up)
            .unwrap();
        f.place(caster.donors[0].node, tree, Direction::Right)
            .unwrap();
        f.confirm().unwrap()
    } else {
        entry(&s.hero).unit(1)
    };
    let description = graph::describe(&focus.graph).unwrap();
    let mut team = vec![focus];
    for (i, h) in s.allies.iter().enumerate() {
        team.push(entry(h).unit(2 + i as u16));
    }
    if !s.front {
        team.rotate_left(1);
    }
    let enemy: Vec<_> = s
        .enemy
        .iter()
        .enumerate()
        .map(|(i, h)| entry(h).unit(10 + i as u16))
        .collect();
    let report = fight([&team, &enemy], s.seed.into()).map_err(|e| format!("{e:?}"))?;
    let mut stats = Stats::default();
    stats.record(&report, SourceId(1));
    Ok(
        serde_json::json!({"report":report,"lines":[team,enemy],"stats":stats,"description":description}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constellation::Direction::*;

    #[test]
    fn sacrifice_and_betray_use_the_actual_actor() {
        let run = |team: &[&str], foes: &[&str]| {
            let line = |names: &[&str], start: u16| {
                names
                    .iter()
                    .enumerate()
                    .map(|(i, h)| entry(h).unit(start + i as u16))
                    .collect::<Vec<_>>()
            };
            fight([&line(team, 1), &line(foes, 10)], 177).unwrap()
        };
        let observed = |r: &Report, source, target, kind| {
            r.replay
                .beats
                .iter()
                .flat_map(|b| b.waves.iter().flatten())
                .any(|e| {
                    e.source == SourceId(source)
                        && e.target == SourceId(target)
                        && r.details[&e.id].kind == kind
                })
        };
        let sacrifice = run(
            &["Spore", "Pit", "Caster"],
            &["Trickster", "Guardian", "Rose"],
        );
        assert!(observed(&sacrifice, 3, 2, Kind::Hit));
        assert!(observed(&sacrifice, 11, 2, Kind::Grant));
        let betrayal = run(&["Physician", "Passer"], &["Deceptor"]);
        assert!(observed(&betrayal, 2, 1, Kind::Hit));
    }

    #[test]
    fn exact_triple_on_either_body() {
        for h in ["Passer", "Wizard"] {
            let u = missile(h, true, false);
            u.validate().unwrap();
            assert_eq!(u.donor("Digger").unwrap().copies, 3);
            assert_eq!(
                u.graph.nodes.iter().map(|n| n.amount).collect::<Vec<_>>(),
                [1, 3, 1]
            );
            assert_eq!(u.body, entry(h).unit(1).body);
            assert!(!u.triple_ready());
        }
    }

    #[test]
    fn legal_loop_probe() {
        for hero in ["Caster", "Wizard", "Nurse", "Bat"] {
            let mut u = entry(hero).unit(1);
            for _ in 0..2 {
                u.stack(hero).unwrap();
            }
            let p = entry("Planter").unit(4);
            let mut f = Fusion::new(&u, &p).unwrap();
            f.place(p.donors[0].node, u.graph.nodes[0].id, Up).unwrap();
            let team = [
                entry("Injector").unit(2),
                entry("Syren").unit(3),
                f.confirm().unwrap(),
            ];
            let enemy = [
                entry("Balista").unit(10),
                entry("Henchman").unit(11),
                entry("Digger").unit(12),
            ];
            let result = fight([&team, &enemy], 286).unwrap();
            assert_eq!(result, fight([&team, &enemy], 286).unwrap());
        }
    }

    #[test]
    fn repeat_summons_on_printed_bodies() {
        let run = |hero: &str, allies: [&str; 2], enemy: [&str; 3], seed, fused| {
            play(Setup {
                hero: hero.into(),
                allies: allies.map(String::from).to_vec(),
                enemy: enemy.map(String::from).to_vec(),
                front: false,
                equal: false,
                fused,
                seed,
            })
            .unwrap()
        };
        let caster = run(
            "Caster",
            ["Bat", "Virus"],
            ["Gardener", "Detective", "Henchman"],
            296,
            true,
        );
        assert!(caster["stats"]["casts"].as_u64().unwrap() > 0);
        let mirror = run(
            "Virus",
            ["Pit", "Spore"],
            ["Planter", "Wizard", "Virus"],
            234,
            false,
        );
        assert!(mirror["report"]["frames"].as_array().unwrap().len() < 94);
    }

    #[test]
    fn one_attacker_two_recipients() {
        for fused in [false, true] {
            for front in [true, false] {
                for h in ["Passer", "Wizard"] {
                    let mut line = [missile(h, fused, true), entry("Rose").unit(2)];
                    if !front {
                        line.reverse();
                    }
                    let foe = [entry("Physician").unit(10), entry("Spore").unit(11)];
                    let r = fight([&line, &foe], 177).unwrap();
                    let expected = (h == "Passer") == front;
                    let first_hits: Vec<_> = r
                        .frames
                        .iter()
                        .zip(&r.replay.beats)
                        .filter(|(fr, _)| fr.turn == 1)
                        .flat_map(|(_, b)| b.waves.iter().flatten())
                        .filter(|e| e.source == SourceId(1) && r.details[&e.id].kind == Kind::Hit)
                        .map(|e| (e.target, e.hp_delta))
                        .collect();
                    assert_eq!(
                        first_hits,
                        if expected {
                            vec![(SourceId(10), if fused { -2 } else { -1 })]
                        } else {
                            vec![]
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn statuses_pay_later_and_missing_targets_do_not_count() {
        let run = |h: &str, ally: &str, foe: &str| {
            let team = [entry(ally).unit(2), entry(h).unit(1)];
            let enemy = [entry(foe).unit(10)];
            let r = fight([&team, &enemy], 177).unwrap();
            let mut s = Stats::default();
            s.record(&r, SourceId(1));
            s
        };
        let miss = run("Caster", "Victim", "Victim");
        assert!(miss.casts > 0 && miss.misses == miss.casts && miss.useful == 0);
        let recovery = run("Gardener", "Physician", "Vixen");
        assert!(recovery.casts > 0 && recovery.useful == 1);
        let no_heal = run("Gardener", "Bat", "Passer");
        assert_eq!(no_heal.casts, 0);
    }
}

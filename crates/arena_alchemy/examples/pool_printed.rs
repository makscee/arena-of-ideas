//! Check each hero straight from the shop in matched teams from pool_eval.
//! Input: content.json and paired/{0..5}/tower.json. Output: counts of battles.
//! See alchemy/second-playtest/PAIRINGS.md for interpretation.
use arena_alchemy::{EventKind as E, *};
use std::fs;
#[path = "pool_effects/target.rs"]
mod target;

#[derive(Default)]
struct Counts {
    fights: usize,
    fired: usize,
    changed: usize,
    wrong: usize,
    fizzled: usize,
    follow: usize,
    casts: usize,
    empty: usize,
    friendly_break: usize,
    queued_hits: usize,
    had_bonus: usize,
    spent_bonus: usize,
}

// For marks, check whether the marked unit later experiences the relevant
// effect. Marks may stack, so this is evidence of an opportunity, not credit.
fn followed(f: &Fight, event: &Event, a: Ability, id: &str) -> bool {
    use Ability::*;
    if !matches!(a, Bomb | Plague | Thorns | Expose) {
        return true;
    }
    f.events[event.i + 1..].iter().any(|e| match (&e.kind, a) {
        (E::Bomb { unit, targets, .. }, Bomb) => unit == id && !targets.is_empty(),
        (E::Slam { hits, .. }, Plague) => hits.iter().any(|h| {
            h.unit == id
                && h.parts
                    .iter()
                    .any(|p| p.node == OriginNode::Kind(DamageKind::Plague))
        }),
        (E::Slam { hits, .. }, Thorns) => hits.iter().any(|h| {
            h.parts.iter().any(|p| {
                p.src.as_deref() == Some(id) && p.node == OriginNode::Kind(DamageKind::Thorns)
            })
        }),
        (
            E::Node {
                ability: Cleanse, ..
            },
            Expose,
        ) => false,
        (_, Expose) => e
            .after
            .get(id)
            .zip(f.events[e.i - 1].after.get(id))
            .is_some_and(|(now, prev)| now.expose < prev.expose && now.hp > 0),
        _ => false,
    })
}

impl Counts {
    fn record(&mut self, c: &Content, f: &Fight, id: &str) {
        let me = f.units.iter().find(|u| u.id == id).unwrap().nodes[0].ability;
        let (mut fired, mut changed, mut wrong, mut fizzled, mut follow) =
            (false, false, false, false, false);
        let mut friendly_break = false;
        for e in &f.events {
            match &e.kind {
                // This is the impact that queued the reaction, even if the
                // activation budget later runs out. Recover the pre-hit value
                // from the hit itself, without including later buffs.
                E::Queue {
                    unit,
                    trigger: Trigger::Dealt,
                    that: Some(v),
                    ..
                } if unit == id && matches!(me, Ability::Break | Ability::Siphon) => {
                    let slam = &f.events[e.cause.unwrap()];
                    let E::Slam { hits, .. } = &slam.kind else {
                        unreachable!()
                    };
                    let hit = hits.iter().find(|h| h.unit == *v).unwrap();
                    let after = slam.after[v];
                    let (left, lost) = if me == Ability::Break {
                        (after.sh as i64, hit.soak)
                    } else {
                        let initial = f.events.iter().find_map(|e| e.after.get(v)).unwrap().max;
                        (i64::from(after.hp) - i64::from(initial), hit.lost)
                    };
                    self.queued_hits += 1;
                    if left + i64::from(lost) > 0 {
                        self.had_bonus += 1;
                        self.spent_bonus += usize::from(left <= 0);
                    }
                }
                E::Trigger { unit, .. } if unit == id => fired = true,
                E::Node {
                    unit,
                    ability,
                    node,
                    targets,
                    fizzle,
                    ..
                } if unit == id => {
                    self.casts += 1;
                    fizzled |= fizzle;
                    let mut landed = false;
                    for t in targets {
                        if !target::landed(f, e, id, *node, t) {
                            continue;
                        }
                        if !target::right_side(c, *ability, &t.unit) {
                            wrong = true;
                            continue;
                        }
                        landed = true;
                        changed = true;
                        friendly_break |= *ability == Ability::Break && t.unit.starts_with('A');
                        follow |= followed(f, e, *ability, &t.unit);
                    }
                    self.empty += usize::from(!landed);
                }
                _ => {}
            }
        }
        self.fights += 1;
        self.friendly_break += usize::from(friendly_break);
        self.fired += usize::from(fired);
        self.changed += usize::from(changed);
        self.wrong += usize::from(wrong);
        self.fizzled += usize::from(fizzled);
        self.follow += usize::from(follow);
    }
}
fn main() {
    let root = std::env::args().nth(1).expect("path to paired fields");
    let c =
        Content::load_trial(&fs::read_to_string(format!("{root}/content.json")).unwrap()).unwrap();
    let fields: Vec<_> = (0..6)
        .map(|i| {
            Tower::load(
                &c,
                &fs::read_to_string(format!("{root}/paired/{i}/tower.json")).unwrap(),
            )
            .unwrap()
        })
        .collect();
    println!(
        "hero,tier,trigger,side,ability,level,fights,fired,changed,follow,wrong_side,fizzle,casts,empty_casts,friendly_break,queued_hits,had_bonus,spent_bonus"
    );
    let arrows = std::env::args().any(|arg| arg == "--arrows");
    let debuffs = std::env::args().any(|arg| arg == "--debuffs");
    assert!(!(debuffs && arrows), "choose one comparison");
    let mut list = Vec::new();
    if debuffs {
        // Compare with the pre-debuff proposal in identical teammates and fights.
        for (name, trigger, side) in [
            ("Nurse", Trigger::Ahp, Side::Right),
            ("Director", Trigger::Ehp, Side::Right),
            ("Equalizer", Trigger::Ehp, Side::Up),
        ] {
            let hero = c.hero(name).unwrap();
            let mut before = hero.clone();
            before.trigger = trigger;
            before.side = side;
            assert!(c.legal_starter(&before));
            list.push(hero.clone());
            list.push(before);
        }
    } else if arrows {
        for hero in &c.heroes {
            for &side in c.triggers[&hero.trigger].sides.keys() {
                let mut h = hero.clone();
                h.side = side;
                if side != hero.side && c.legal_starter(&h) {
                    list.push(h);
                }
            }
        }
    } else {
        list.clone_from(&c.heroes);
        let mut old = c.hero("Bat").unwrap().clone();
        assert_eq!(old.trigger, Trigger::Ehp);
        old.trigger = Trigger::Esummon;
        list.push(old);
    }
    for (i, h) in list.iter().enumerate() {
        let mut totals = Counts::default();
        let entry = c.tiers[h.tier - 1];
        for (k, field) in fields.iter().enumerate() {
            for floor in [entry, entry + 2, 10] {
                let teams = &field.floors[floor - 1];
                assert!(teams.len() >= 2);
                for j in 0..64 {
                    let ix = (j * 31 + k * 11) % teams.len();
                    let mut a = teams[ix].team.clone();
                    if a.is_empty() {
                        a.push(make(&c, 9000, h));
                    }
                    let pos = (j + k) % a.len();
                    a[pos] = make(&c, 9000, h);
                    let actor = format!("A{}", pos + 1);
                    let b = &teams[(ix + 1 + j % (teams.len() - 1)) % teams.len()].team;
                    let seed = 2 * ((k * 10 + floor) * 64 + j) as u32;
                    for order in [0, 1] {
                        totals.record(&c, &fight(&c, &a, b, seed + order, Log::Full), &actor);
                    }
                }
            }
        }
        let name = if !arrows && !debuffs && i == c.heroes.len() {
            "Bat_before"
        } else {
            &h.name
        };
        let Counts {
            fights,
            fired,
            changed,
            wrong,
            fizzled,
            follow,
            casts,
            empty,
            friendly_break,
            queued_hits,
            had_bonus,
            spent_bonus,
        } = totals;
        println!(
            "{name},{},{:?},{:?},{:?},{},{fights},{fired},{changed},{follow},{wrong},{fizzled},{casts},{empty},{friendly_break},{queued_hits},{had_bonus},{spent_bonus}",
            h.tier, h.trigger, h.side, h.ability, h.level
        );
    }
}

//! Structural audit on a compiled v3 roster. This verifies placement, not how
//! often a shopper can afford it or whether a particular enemy will enable it.
//! Give the program content.json (or its directory). Valid files always emit
//! JSON, even when the structure misses a mission target. Inspect "issues".
use arena_alchemy::{Ability::*, Side::*, Trigger::*, *};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use std::{env, fs, path::PathBuf};

const RELEASE: &str = include_str!("../../../alchemy/first-pool/frozen/weave-90.json");

fn house(c: &Content, a: Ability) -> Colour {
    c.abilities[&a].colour
}

fn root(c: &Content, u: &Unit, key: u32, dir: Side) -> Unit {
    // When the desired socket is occupied, use the actual insertion gesture.
    let bare = u.without(c, key).unwrap();
    let place = bare
        .nodes
        .iter()
        .find(|n| n.parent == -1 && n.dir == dir)
        .map_or(Place::Arrow { from: None, dir }, |n| Place::Before(n.key));
    let moved = u.move_ability(c, key, place).unwrap();
    assert!(
        moved
            .nodes
            .iter()
            .any(|n| n.key == key && n.parent == -1 && n.dir == dir)
    );
    moved
}

fn back_to_origin(a: Side, b: Side) -> bool {
    matches!((a, b), (Left, Right) | (Right, Left))
}

// Structural alignment only. Source may still be missing at runtime, or a
// player may deliberately prefer a different direction in the actual fight.
fn aligned(c: &Content, u: &Unit) -> bool {
    u.nodes.iter().all(|n| {
        let target = u.reach(c, n.parent, n.dir);
        let preference = c.abilities[&n.ability].likes;
        !(u.trigger == Start && target.who == Target::Source)
            && (preference == Affinity::Any || preference == target.side)
    })
}

#[derive(Default, Serialize)]
struct Layouts {
    options: usize,
    defaults_aligned: usize,
    layouts: usize,
    aligned: usize,
    no_aligned: usize,
    multiple_aligned: usize,
}

// All possible placements of two differently coloured abilities: both on
// the trigger, or a chain in either order. Try each through real unit moves,
// checking available slots independently of the client's port list.
fn layouts(c: &Content, u: &Unit, stats: &mut Layouts) -> usize {
    stats.options += 1;
    stats.defaults_aligned += usize::from(aligned(c, u));
    let mut count = 0;
    for (i, parent) in u.nodes.iter().enumerate() {
        let child = u.nodes[1 - i];
        for &dir in c.triggers[&u.trigger].sides.keys() {
            let frame = root(c, u, parent.key, dir);
            for (from, ports) in [
                (None, &c.triggers[&u.trigger].sides),
                (Some(parent.key), &c.abilities[&parent.ability].sides),
            ] {
                for &side in ports.keys() {
                    // Count each sibling layout once, regardless of move order.
                    if from.is_none() && i != 0 {
                        continue;
                    }
                    let blocked = if from.is_none() {
                        side == dir
                    } else {
                        back_to_origin(dir, side)
                    };
                    let trial = frame.move_ability(c, child.key, Place::Arrow { from, dir: side });
                    assert_eq!(
                        trial.is_err(),
                        blocked,
                        "{:?} {:?} {dir:?} {side:?}",
                        u.looks,
                        u.trigger
                    );
                    if let Ok(wired) = trial {
                        wired.validate(c).unwrap();
                        stats.layouts += 1;
                        count += usize::from(aligned(c, &wired));
                    }
                }
            }
        }
    }
    stats.aligned += count;
    stats.no_aligned += usize::from(count == 0);
    stats.multiple_aligned += usize::from(count > 1);
    count
}

fn fusions(c: &Content, units: &[Unit]) -> Value {
    let (mut pairs, mut swaps) = (0, 0);
    let mut by_trigger = Map::<Trigger, Layouts>::new();
    let mut neither = Vec::new();
    let mut rescued_by_swap = 0;
    let mut rescued_by_move = 0;
    for a in units {
        for b in units {
            let eligible = house(c, a.nodes[0].ability) != house(c, b.nodes[0].ability);
            assert_eq!(can_fuse(c, a, b), eligible);
            if !eligible {
                continue;
            }
            let mut fresh = b.clone();
            fresh.battles = 0;
            assert!(!can_fuse(c, a, &fresh) && !can_fuse(c, &fresh, a));
            let host = fuse(c, a, b, a.trigger).unwrap();
            host.validate(c).unwrap();
            pairs += 1;
            let primary = layouts(c, &host, by_trigger.entry(a.trigger).or_default());
            let mut other_count = 0;
            if a.trigger != b.trigger {
                let other = fuse(c, a, b, b.trigger).unwrap();
                let swapped = host.swap(c, &other, &[]).unwrap();
                assert_eq!(swapped, other);
                swapped.validate(c).unwrap();
                swaps += 1;
                other_count = layouts(c, &swapped, by_trigger.entry(b.trigger).or_default());
            }
            if primary > 0 {
                rescued_by_move += usize::from(!aligned(c, &host));
            } else if other_count > 0 {
                rescued_by_swap += 1;
            } else if a.id < b.id {
                // Reachable layouts are symmetric with respect to the input order.
                neither.push([&a.looks[0], &b.looks[0]]);
            }
        }
    }
    json!({"ordered":pairs,"distinct_swaps":swaps,"options":pairs+swaps,
        "layouts":by_trigger.values().map(|x|x.layouts).sum::<usize>(),
        "aligned":by_trigger.values().map(|x|x.aligned).sum::<usize>(),
        "no_aligned":by_trigger.values().map(|x| x.no_aligned).sum::<usize>(),
        "multiple_aligned":by_trigger.values().map(|x|x.multiple_aligned).sum::<usize>(),
        "host_default_fixed_by_move":rescued_by_move,
        "host_trigger_requires_swap":rescued_by_swap,
        "neither_trigger_unordered":neither,
        "by_trigger":by_trigger})
}

// Try the desired Self branch with the original trigger and placement first,
// then a different host. If neither works, insert a hostile parent as a bridge.
// The second fusion represents a subsequent shop after fighting again.
fn siphon(c: &Content, v: &Unit, units: &[Unit]) -> Option<Value> {
    let attach = |u: &Unit, heal: &Unit| {
        let wired = u
            .move_ability(
                c,
                heal.id,
                Place::Arrow {
                    from: Some(v.id),
                    dir: Left,
                },
            )
            .ok()?;
        wired.validate(c).unwrap();
        let host = wired.nodes.iter().find(|n| n.key == v.id)?;
        let child = wired.nodes.iter().find(|n| n.key == heal.id)?;
        let to = wired.reach(c, child.parent, child.dir);
        (host.dir == Up
            && wired.reach(c, host.parent, host.dir).side == Affinity::Foe
            && to.who == Target::Me
            && aligned(c, &wired))
        .then(|| {
            json!({
                "heroes":wired.looks, "keep":wired.trigger,
                "chain":wired.nodes.iter().map(|n|(n.ability,n.dir)).collect::<Vec<_>>()
            })
        })
    };
    let medics: Vec<_> = units
        .iter()
        .filter(|u| u.nodes[0].ability == Vitality)
        .collect();
    for &heal in &medics {
        let joined = fuse(c, v, heal, v.trigger).unwrap();
        if let Some(mut proof) = attach(&joined, heal) {
            proof["mode"] = json!("direct");
            return Some(proof);
        }
    }
    for &heal in &medics {
        if !matches!(heal.trigger, Dealt | Esummon) {
            continue;
        }
        let joined = fuse(c, heal, v, heal.trigger).unwrap();
        if let Some(mut proof) = attach(&root(c, &joined, v.id, Up), heal) {
            proof["mode"] = json!("other_host");
            return Some(proof);
        }
    }
    for first in units {
        if !matches!(
            first.nodes[0].ability,
            Shot | Expose | Split | Plague | Ricochet
        ) {
            continue;
        }
        let joined = fuse(c, first, v, first.trigger).unwrap();
        let mut chain = joined
            .move_ability(
                c,
                v.id,
                Place::Arrow {
                    from: Some(first.id),
                    dir: Up,
                },
            )
            .unwrap();
        chain.battles = 1;
        for &heal in &medics {
            let triple = fuse(c, &chain, heal, first.trigger).unwrap();
            if let Some(mut proof) = attach(&triple, heal) {
                proof["mode"] = json!("chain");
                return Some(proof);
            }
        }
    }
    None
}

// A started ability which silently converts zero or misses its damage
// recipient is not an active opener. Positive hits include absorbed damage.
fn active(f: &Fight) -> bool {
    f.events.iter().any(|e| match &e.kind {
        EventKind::Node {
            unit,
            targets,
            fizzle: false,
            ..
        } if unit == "A1" => targets.iter().any(|t| match &t.effect {
            Change::Shield { shield: x }
            | Change::Vitality { vitality: x }
            | Change::Strength { strength: x }
            | Change::Plague { plague: x }
            | Change::Bomb { bomb: x }
            | Change::Expose { expose: x }
            | Change::Thorns { thorns: x }
            | Change::Rob { rob: x, .. }
            | Change::Summon { summon: x, .. } => *x > 0,
            Change::Heal { heal } => *heal > 0,
            _ => false,
        }),
        EventKind::Slam { hits, .. } => hits.iter().any(|hit| {
            hit.parts.iter().any(|p| {
                p.src.as_deref() == Some("A1") && p.node == OriginNode::Index(0) && p.a > 0
            })
        }),
        _ => false,
    })
}

fn audit(c: &Content) -> Value {
    // Stable hero IDs, independent of JSON order when choosing witnesses.
    let mut roster: Vec<_> = c.heroes.iter().collect();
    roster.sort_by_key(|h| (h.tier, &h.name));
    let units: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, h)| Unit {
            battles: 1,
            ..make(c, 1 + i as u32, h)
        })
        .collect();
    let mut issues = vec![];
    let mut carriers: Map<_, Vec<_>> = Map::new();
    let mut kits: Map<_, Vec<_>> = Map::new();
    let mut abilities: Map<_, Vec<_>> = Map::new();
    let mut houses: Map<_, Set<_>> = Map::new();
    let mut blocked: Map<_, Vec<_>> = Map::new();
    let mut source_missing: Map<_, Vec<_>> = Map::new();
    let mut siphons = Map::new();
    let mut direct = vec![];
    let mut openers = Map::new();
    let old = Content::load_trial(RELEASE).unwrap();
    let mut expected: Map<_, _> = old
        .heroes
        .iter()
        .map(|h| (&h.name, house(&old, h.ability)))
        .collect();
    let starters = roster.iter().take_while(|h| h.tier == 1).count();
    for (&h, u) in roster.iter().zip(&units) {
        let n = &h.name;
        let colour = house(c, h.ability);
        if expected.remove(n) != Some(colour) {
            issues.push(format!("changed identity or House: {n}"));
        }
        u.validate(c).unwrap();
        carriers
            .entry(h.trigger)
            .or_default()
            .push(json!([n, colour, h.ability, h.side, h.tier]));
        houses.entry(h.trigger).or_default().insert(colour);
        abilities.entry(h.ability).or_default().push(n);
        kits.entry((h.trigger, h.side, h.ability))
            .or_default()
            .push(n);
        for a in u.view(c).arrows.iter().filter(|a| a.from.is_some()) {
            assert_eq!(a.free, !back_to_origin(h.side, a.dir));
            let out = format!(
                "{:?}.{:?}.{}",
                h.ability,
                a.dir,
                c.abilities[&h.ability].sides[&a.dir].word()
            );
            if !a.free {
                blocked.entry(out).or_default().push(n);
            } else if h.trigger == Start && a.reach.who == Target::Source {
                source_missing.entry(out).or_default().push(n);
            }
        }
        if h.ability == Siphon {
            match siphon(c, u, &units) {
                Some(proof) => {
                    if proof["mode"] == "direct" {
                        direct.push(n);
                    }
                    siphons.insert(n, proof);
                }
                None => issues.push(format!("no hostile Siphon to self Vitality: {n}")),
            }
        }
        if h.tier == 1 {
            let mut fired = 0;
            let mut draws = 0;
            for other in &units[..starters] {
                for seed in [11402, 11403] {
                    let f = fight(
                        c,
                        std::slice::from_ref(u),
                        std::slice::from_ref(other),
                        seed,
                        Log::Full,
                    );
                    fired += usize::from(active(&f));
                    draws += usize::from(f.winner == Winner::Draw);
                }
            }
            if fired == 0 {
                issues.push(format!("no effective starter use: {n}"));
            }
            openers.insert(n, json!({"effective":fired,"draws":draws}));
        }
    }
    for n in expected.keys() {
        issues.push(format!("missing identity: {n}"));
    }
    for a in c.abilities.keys() {
        if !abilities.contains_key(a) {
            issues.push(format!("no {a:?} carrier"));
        }
    }
    for &t in c.triggers.keys() {
        let required = if matches!(t, Edeath | Eshield | Ashield | Apower) {
            2
        } else {
            1
        };
        if carriers.get(&t).map_or(0, Vec::len) < required {
            issues.push(format!("{t:?} needs {required} carriers"));
        }
    }
    if houses.get(&Edeath).map_or(0, Set::len) < 2 {
        issues.push("Enemy Death needs two different Houses".into());
    }
    for (t, a, minimum) in [
        (Ashield, Shield, 1),
        (Ashield, Break, 1),
        (Eshield, Break, 2),
    ] {
        let count = roster
            .iter()
            .filter(|h| h.trigger == t && h.ability == a)
            .count();
        if count < minimum {
            issues.push(format!("need {minimum} {t:?} with {a:?}, found {count}"));
        }
    }
    if direct.len() < 3 {
        issues.push(format!(
            "need three direct Siphon → self Vitality, found {}",
            direct.len()
        ));
    }
    let duplicates: Vec<_> = kits
        .iter()
        .filter(|(_, names)| names.len() > 1)
        .map(|(kit, names)| json!({"kit":kit,"names":names}))
        .collect();
    let access: Vec<_> = c
        .tiers
        .iter()
        .enumerate()
        .map(|(i, &floor)| {
            let heroes = roster.iter().filter(|h| h.tier <= i + 1).count();
            let first = (0..heroes).filter(|&j| roster[j].tier == i + 1);
            let unlocks: Set<_> = first.clone().map(|j| roster[j].trigger).collect();
            let offered: Set<_> = roster[..heroes].iter().map(|h| h.trigger).collect();
            let mut links_by_trigger = Map::<Trigger, usize>::new();
            // Ordered two-hero lineups. Links are formation hints, not proof of a wake.
            for u in &units[..heroes] {
                for v in &units[..heroes] {
                    if u.id == v.id {
                        continue;
                    }
                    for l in links(c, &[u.clone(), v.clone()])
                        .iter()
                        .filter(|l| l.from == u.id)
                    {
                        *links_by_trigger.entry(l.trigger).or_default() += 1;
                    }
                }
            }
            json!({"floor":floor, "new":first.count(),"available":heroes,"tier_triggers":unlocks,
            "all_triggers":offered,"potential_links":links_by_trigger})
        })
        .collect();
    json!({"rules_version":c.rules_version, "fingerprint":c.fingerprint(), "heroes":roster.len(),
        "issues":issues,"unique_kits":kits.len(),"duplicate_kits":duplicates,
        "carrier_columns":["hero","colour","ability","side","tier"],
        "carriers":carriers,"houses_by_trigger":houses,"abilities":abilities,
        "blocked_outputs":blocked,"free_but_no_source":source_missing,
        "siphon":{"direct":direct,"proofs":siphons},"access":access,
        "opening":{"duels_per_hero":2*starters,"heroes":openers},"fusions":fusions(c,&units)})
}

fn main() -> Result<(), String> {
    let mut path = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("usage: second_geometry CONTENT_JSON_OR_DIR")?,
    );
    if path.is_dir() {
        path.push("content.json");
    }
    let c = Content::load_trial(
        &fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )?;
    if c.rules_version != 3 {
        return Err("expected v3 content".into());
    }
    println!("{}", audit(&c));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control() -> Content {
        let mut table: Value =
            serde_json::from_str(include_str!("../../../alchemy/second-playtest/rules.json"))
                .unwrap();
        table["heroes"] = serde_json::from_str::<Value>(RELEASE).unwrap()["heroes"].take();
        Content::load_trial(&table.to_string()).unwrap()
    }

    #[test]
    fn unchanged_roster_detects_first_playtest_gaps() {
        let report = audit(&control());
        assert_eq!(report["heroes"], 90);
        assert_eq!(report["unique_kits"], 89);
        assert_eq!(report["siphon"]["direct"], json!(["Gnat"]));
        assert_eq!(report["siphon"]["proofs"]["Bat"]["mode"], "other_host");
        assert_eq!(
            report["blocked_outputs"]["Siphon.Left.self"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(report["carriers"]["edeath"][0][0], "Fruiter");
        assert_eq!(report["access"][0]["potential_links"], json!({}));
        assert_eq!(report["opening"]["duels_per_hero"], 44);
        assert!(
            report["issues"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e.as_str().unwrap().contains("Ashield with Break"))
        );
        assert_eq!(report["fusions"]["ordered"], 7306);
        assert_eq!(report["fusions"]["options"], 13760);
        assert_eq!(report["fusions"]["layouts"], 183654);
    }

    #[test]
    fn blocked_vampire_can_use_a_three_ability_chain_without_a_medic_host() {
        let c = control();
        let units: Vec<_> = ["Bat", "Battle_Mage", "Physician"]
            .iter()
            .enumerate()
            .map(|(i, name)| Unit {
                battles: 1,
                ..make(&c, i as u32 + 1, c.hero(name).unwrap())
            })
            .collect();
        let proof = siphon(&c, &units[0], &units).unwrap();
        assert_eq!(proof["mode"], "chain");
        assert_eq!(proof["heroes"], json!(["Battle_Mage", "Bat", "Physician"]));
        assert_eq!(
            proof["chain"],
            json!([["shot", "R"], ["siphon", "U"], ["vitality", "L"]])
        );
    }
}

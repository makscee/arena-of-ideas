//! Offline experiments. Run regular shops, then collect evidence from their replays.
//! No changes to the bot, the opponents or the choice of actions during a climb.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::{env, fs};

#[derive(Serialize, Deserialize, Clone)]
pub struct Board {
    pub team: Vec<Unit>,
    // At each unit's last actual fusion, swap before sealing instead.
    // The automatic layout can change too. Levels from later stacks carry over.
    pub other: Vec<Option<Unit>>,
}

#[derive(Serialize, Deserialize)]
struct ActorLog {
    trigger: Trigger,
    abilities: Vec<Ability>,
    fires: u32,
    peak: u32,
    damage: u32,
    useful: Vec<Ability>,
    links: Vec<Ability>,
    fork: bool,
    returned: bool,
    echoed: bool,
}

#[derive(Serialize, Deserialize)]
struct BattleLog {
    won: Winner,
    turns: u32,
    spent: usize,
    dropped: usize,
    cap: bool,
    hit: u32,
    last: String,
    mirror: bool,
    actors: Vec<ActorLog>,
    // Actual activations that descend from the same event, not just queued.
    twins: bool,
    opposing: bool,
    buys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    offers: Option<Availability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lineup: Option<Vec<Unit>>,
    // Indices of starting units whose own node directly caused another
    // starting ally to fire. Two units can carry the same ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    providers: Option<Vec<usize>>,
}

#[derive(Serialize, Deserialize, Default)]
struct Availability {
    distinct: usize,
    choices: usize,
    listeners: usize,
    providers: usize,
    missing: usize,
    fielded: usize,
    featured: [bool; 2],
    possible: [bool; 2],
    // Both directions require actual causation in the first fight after the
    // purchase. A card left on the bench or consumed as a stack cannot count.
    heard: bool,
    supplied: bool,
    direct: bool,
    fresh: bool,
    events: Vec<On>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    history: Option<History>,
}

#[derive(Serialize, Deserialize, Default)]
struct History {
    row: Vec<String>,
    links: Vec<Connection>,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct Connection {
    source: u32,
    ability: Ability,
    keys: Vec<u32>,
    listener: Trigger,
    event: On,
    // At least one end was just bought, the other in the incoming team.
    new: bool,
    // That new unit was also on the first visible row of this shop.
    initial: bool,
    // Both ends on the first row. No existing teammate was required.
    together: bool,
}

fn availability(c: &Content, record: &FloorRecord) -> Availability {
    let before = &record.shop_start;
    let mut ways = std::collections::BTreeSet::new();
    let mut distinct = std::collections::BTreeSet::new();
    let mut initial = BTreeMap::new();
    let mut row = Availability::default();
    if c.law.probe.track {
        row.history = Some(History::default());
    }
    for offer in before.offers.iter().flatten() {
        let u = &offer.unit;
        if let Some(history) = &mut row.history {
            history.row.push(u.looks[0].clone());
        }
        initial.insert(u.id, before.resource_fit(c, u));
        if !distinct.insert(&u.looks[0]) {
            continue;
        }
        let [listens, provides, missing] = initial[&u.id];
        if matches!(u.trigger, Trigger::X20 | Trigger::X21) {
            let i = usize::from(u.trigger == Trigger::X21);
            row.featured[i] = true;
            row.possible[i] |= listens;
        }
        row.listeners += usize::from(listens);
        row.providers += usize::from(provides);
        row.missing += usize::from(missing);
        if listens || provides {
            ways.insert(&u.looks[0]);
        }
    }
    row.distinct = distinct.len();
    row.choices = ways.len();
    row.fielded = record
        .team
        .iter()
        .filter(|u| initial.get(&u.id).is_some_and(|x| x[0] || x[1]))
        .count();
    let member = |name: &str| {
        record.team.get(
            name.strip_prefix('A')?
                .parse::<usize>()
                .ok()?
                .checked_sub(1)?,
        )
    };
    let old = |u: &Unit| before.team.iter().any(|a| a.id == u.id);
    let new = |u: &Unit| !old(u) && !before.bench.iter().flatten().any(|a| a.id == u.id);
    for e in &record.fight.events {
        let EventKind::Trigger { unit, .. } = &e.kind else {
            continue;
        };
        let Some(k) = e.cause else {
            continue;
        };
        let EventKind::Node {
            unit: src,
            node,
            ability,
            ..
        } = &record.fight.events[k].kind
        else {
            continue;
        };
        let (Some(a), Some(b)) = (member(src), member(unit)) else {
            continue;
        };
        let Some(h) = c.triggers[&b.trigger].hear else {
            continue;
        };
        if !Thing::ALL.iter().any(|t| t.event() == h.on) {
            continue;
        }
        if a.id != b.id
            && let Some(history) = &mut row.history
        {
            let key = a.nodes[*node].key;
            assert_eq!(a.nodes[*node].ability, *ability);
            let link = Connection {
                source: key,
                ability: *ability,
                keys: b.nodes.iter().map(|n| n.key).collect(),
                listener: b.trigger,
                event: h.on,
                new: old(a) && new(b) || old(b) && new(a),
                initial: old(a) && initial.contains_key(&b.id)
                    || old(b) && initial.contains_key(&a.id),
                together: initial.contains_key(&a.id) && initial.contains_key(&b.id),
            };
            if !history.links.contains(&link) {
                history.links.push(link);
            }
        }
        if old(a) && new(b) || old(b) && new(a) {
            row.direct = true;
            if old(a) && initial.contains_key(&b.id) {
                row.heard = true;
                row.events.push(h.on);
            } else if old(b) && initial.contains_key(&a.id) {
                row.supplied = true;
                row.events.push(h.on);
            } else {
                row.fresh = true;
            }
        }
    }
    row
}

#[derive(Serialize, Deserialize)]
struct Sample {
    seed: u32,
    cleared: bool,
    battles: Vec<BattleLog>,
    board: Option<Board>,
}

// A...B...A, following direct causal links only. Slams have multiple possible
// parents, so we never infer a causal edge from a mere overlap in time.
fn returns(f: &Fight, e: &Event, unit: &str) -> (bool, bool) {
    let mut at = e;
    let (mut second, mut enemy) = (false, false);
    while let Some(k) = at.cause {
        if k >= at.i {
            break;
        }
        at = &f.events[k];
        if at.turn != e.turn {
            break;
        }
        if let EventKind::Trigger { unit: v, .. } = &at.kind {
            if v == unit {
                return (second && !enemy, !second);
            }
            second = true;
            enemy |= v.starts_with('B');
        }
    }
    (false, false)
}

fn battle(c: &Content, record: &FloorRecord) -> BattleLog {
    let f = &record.fight;
    let mut actors: Vec<_> = record
        .team
        .iter()
        .zip(&f.stats)
        .map(|(u, s)| ActorLog {
            trigger: u.trigger,
            abilities: u.nodes.iter().map(|n| n.ability).collect(),
            fires: s.triggers,
            peak: 0,
            damage: s.damage,
            useful: vec![],
            links: vec![],
            fork: (-1..u.nodes.len() as i8)
                .any(|p| u.nodes.iter().filter(|n| n.parent == p).count() > 1),
            returned: false,
            echoed: false,
        })
        .collect();
    let mut by_turn = vec![(0, 0); actors.len()];
    let mut receivers = BTreeMap::<usize, usize>::new();
    let mut providers = vec![];
    let mut last = String::new();
    let (mut dropped, mut twins, mut opposing, mut cap) = (0, false, false, false);
    let pos = |s: &str| s.strip_prefix('A')?.parse::<usize>().ok()?.checked_sub(1);
    for e in &f.events {
        match &e.kind {
            EventKind::Trigger { unit, a, .. } => {
                cap |= *a == CAP;
                let Some(i) = pos(unit) else { continue };
                let actor = &mut actors[i];
                let (t, n) = &mut by_turn[i];
                if *t != e.turn {
                    *t = e.turn;
                    *n = 0;
                }
                *n += 1;
                actor.peak = actor.peak.max(*n);
                let (r, s) = returns(f, e, unit);
                actor.returned |= r;
                actor.echoed |= s;
                if let Some(k) = e.cause
                    && let EventKind::Node {
                        unit: src, ability, ..
                    } = &f.events[k].kind
                {
                    actor.links.push(*ability);
                    if src.starts_with('A') {
                        if c.law.probe.single != Single::Off
                            && let Some(j) = pos(src)
                            && j != i
                            && j < record.team.len()
                            && !providers.contains(&j)
                        {
                            providers.push(j);
                        }
                        if let Some(prev) = receivers.insert(k, i) {
                            twins |= prev != i;
                        }
                    } else {
                        opposing = true;
                    }
                }
            }
            EventKind::Node {
                unit,
                ability,
                fizzle,
                a,
                ..
            } => {
                cap |= *a == CAP;
                if !*fizzle
                    && let Some(i) = pos(unit)
                    && !actors[i].useful.contains(ability)
                {
                    actors[i].useful.push(*ability);
                }
            }
            EventKind::Spent { dropped: d } => {
                dropped += d.iter().filter(|v| v.starts_with('A')).count()
            }
            EventKind::Slam { kind, .. } => last.clone_from(kind),
            EventKind::Fatigue { .. } => last = "fatigue".into(),
            _ => (),
        }
    }
    BattleLog {
        won: f.winner,
        turns: f.turns,
        spent: f
            .triggers_per_turn
            .iter()
            .filter(|&&n| n == c.budget)
            .count(),
        dropped,
        cap: cap || f.biggest_hit == CAP,
        hit: f.biggest_hit,
        last,
        mirror: record.team.iter().map(|u| &u.looks).eq(record
            .opponent
            .team
            .iter()
            .map(|u| &u.looks)),
        actors,
        twins,
        opposing,
        buys: record.bought_heroes.clone(),
        offers: (c.law.probe.market != Market::Off).then(|| availability(c, record)),
        lineup: (c.law.probe.single != Single::Off).then(|| record.team.clone()),
        providers: (c.law.probe.single != Single::Off).then_some(providers),
    }
}

fn board(c: &Content, t: &Tower, trace: &RunTrace, floor: usize) -> Option<Board> {
    let record = trace.floors.get(floor - 1)?;
    let mut run = Run::new(c, t, trace.seed);
    let mut alternatives = BTreeMap::new();
    for a in &trace.actions {
        if matches!(a, Action::StartFight) && run.floor == floor {
            let team = run.team;
            let other = team
                .iter()
                .map(|u| {
                    let mut v: Unit = alternatives.remove(&u.id)?;
                    assert_eq!(u.looks, v.looks);
                    for n in &mut v.nodes {
                        let same = u.nodes.iter().find(|x| x.key == n.key).unwrap();
                        assert_eq!(same.ability, n.ability);
                        n.level = same.level;
                    }
                    v.battles = u.battles;
                    v.validate(c).unwrap();
                    Some(v)
                })
                .collect();
            assert!(
                team.iter()
                    .zip(&record.team)
                    .all(|(a, b)| a.nodes == b.nodes && a.trigger == b.trigger)
            );
            return Some(Board { team, other });
        }
        if matches!(a, Action::Seal) {
            let i = run.fusion.as_ref().unwrap().unit;
            let mut alt = run.clone();
            alternatives.remove(&run.at(i).unwrap().id);
            if alt.act(c, t, Action::SwapTrigger).is_ok() {
                alt.act(c, t, Action::Seal).unwrap();
                let u = alt.at(i).unwrap();
                alternatives.insert(u.id, u.clone());
            }
        }
        run.act_with_log(c, t, a.clone(), Log::Result).unwrap();
    }
    unreachable!()
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 6,
        "probe CONTENT TOWER OUT RUNS SEED THREADS [skilled|careful|careless|replay]"
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let n = a[3].parse::<u32>().unwrap();
    let seed = a[4].parse::<u32>().unwrap();
    let threads = a[5].parse::<usize>().unwrap();
    let mode = a.get(6).map(String::as_str).unwrap_or("skilled");
    let mut out = BufWriter::new(fs::File::create(&a[2]).unwrap());
    if mode == "replay" {
        let r = play_run(
            &c,
            &t,
            seed,
            BotConfig::new(Skill::Skilled, Strategy::FreePlay),
        );
        let f = &r.floors[n as usize - 1];
        serde_json::to_writer(out,&serde_json::json!({"team":f.team,"enemy":f.opponent.team,"fight":f.fight,"actions":r.actions})).unwrap();
        return;
    }
    let skill = Skill::parse(mode).unwrap();
    let samples = parallel_map(&(0..n).collect::<Vec<_>>(), threads, |i| {
        let r = play_run(&c, &t, seed + i, BotConfig::new(skill, Strategy::FreePlay));
        Sample {
            seed: r.seed,
            cleared: r.run.won,
            battles: r.floors.iter().map(|f| battle(&c, f)).collect(),
            board: board(&c, &t, &r, 9),
        }
    });
    for sample in samples {
        serde_json::to_writer(&mut out, &sample).unwrap();
        writeln!(out).unwrap();
    }
}

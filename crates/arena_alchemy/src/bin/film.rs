//! Find three complete, replayable tower climbs that read well on film.
//! Use the shipped opponents and legal actions exclusively. No shop or fight
//! RNG state is patched, including when a freeze changes later deals.
use arena_alchemy::{Action::*, *};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Clone, Debug)]
struct Script {
    seed: u32,
    way: Way,
    steps: Vec<Vec<Action>>,
}

fn bot(c: &Content, t: &Tower, i: usize) -> Option<Script> {
    let seed = 1_234_567u32.wrapping_add(i as u32);
    let way = Way::ALL[i % Way::ALL.len()];
    let tr = play_run(
        c,
        t,
        seed,
        BotConfig::new(Skill::Skilled, Strategy::Committed(way)),
    );
    if !tr.run.won || tr.run.losses == 0 || tr.run.losses > 2 {
        return None;
    }
    let steps = tr
        .actions
        .split_inclusive(|a| *a == StartFight)
        .map(|s| s.to_vec())
        .collect();
    Some(Script { seed, way, steps })
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Film {
    seed: u32,
    strategy: Way,
    floors: Vec<Floor>,
    total: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Floor {
    floor: usize,
    gold: u32,
    enemy: Opponent,
    actions: Vec<Action>,
    result: Winner,
    lives: u32,
    turns: u32,
    biggest_hit: u32,
}
const BUY: u32 = 1;
const STACK: u32 = 2;
const FUSE: u32 = 4;
const SWAP: u32 = 8;
const MOVE: u32 = 16;
const ROLL: u32 = 32;
const FREEZE: u32 = 64;
const ORDER: u32 = 128;
const SELL: u32 = 256;
const ALL: u32 = BUY | STACK | FUSE | SWAP | MOVE | ROLL | FREEZE | ORDER | SELL;

fn choice(a: &Action) -> u32 {
    match a {
        Buy { .. } => BUY,
        BuyAndStack { .. } | Stack { .. } => STACK,
        Fuse { .. } | BuyAndFuse { .. } => FUSE,
        SwapTrigger => SWAP,
        MoveAbility { .. } => MOVE,
        Reroll => ROLL,
        Freeze { .. } => FREEZE,
        Reorder { .. } => ORDER,
        Sell { .. } => SELL,
        _ => 0,
    }
}
fn purchase(a: &Action) -> Option<usize> {
    match *a {
        Buy { offer, .. } | BuyAndStack { offer, .. } | BuyAndFuse { offer, .. } => Some(offer),
        _ => None,
    }
}
fn mask(actions: &[Action]) -> u32 {
    actions.iter().fold(0, |m, a| m | choice(a))
}
fn test_fight(c: &Content, r: &Run) -> Fight {
    let mut rng = r.rng;
    fight(c, &r.team, &r.opponent.team, rng.draw(), Log::Result)
}

// Only count a reversal if all other actions remain legal unchanged,
// the enemy and random draws are identical and the fight would be lost.
fn reversal(
    c: &Content,
    t: &Tower,
    start: &Run,
    actions: &[Action],
    battle: &Fight,
) -> Option<usize> {
    if start.floor == 1 || battle.winner != Winner::A {
        return None;
    }
    for (i, a) in actions.iter().enumerate().rev() {
        if !matches!(a, Buy { .. } | Reorder { .. }) {
            continue;
        }
        if actions[i + 1..]
            .iter()
            .any(|a| !matches!(a, Freeze { .. } | StartFight))
        {
            continue;
        }
        let mut r = start.clone();
        for step in &actions[..i] {
            r.act_with_log(c, t, step.clone(), Log::Result).ok()?;
        }
        if !r.team.is_empty() && test_fight(c, &r).winner == Winner::B {
            return Some(i);
        }
    }
    None
}

#[derive(Clone, Debug, Default)]
struct Score {
    choices: u32,
    answers: i32,
    swing: usize,
    variety: u32,
    peak: u32,
    peak_floor: usize,
    records: usize,
    rich: usize,
    quiet: usize,
    close: bool,
    time: i32, // tenths of a second, including the click to start each fight
    quality: i32,
    star: u32, // first-shop node key, stable even when its portrait is fused away
    star_active: i32,
    star_wins: bool,
}
impl Score {
    // Partial films earn credit as they cover choices. Finished films must
    // also pass ready(), so a big hit cannot buy out missing decisions.
    fn rank(&self) -> i32 {
        self.quality
            + 80 * self.choices.count_ones() as i32
            + 110 * self.answers.min(2)
            + 100 * i32::from(self.swing > 0)
            + 45 * self.variety.count_ones() as i32
            + 8 * self.star_active
            + 120 * i32::from(self.star_wins)
            + 12 * self.peak.max(1).ilog10().min(6) as i32
            + 15 * self.records as i32
            + 120 * i32::from(self.peak_floor >= 8 && self.peak >= 2_000)
            + 90 * i32::from(self.close)
            - 55 * (self.rich + self.quiet) as i32
            - self.time / 35
    }
    fn ready(&self) -> bool {
        self.choices == ALL
            && self.answers >= 2
            && self.swing > 0
            && self.variety == 15
            && self.peak >= 2_000
            && self.peak_floor >= 8
            && self.records >= 3
            && self.close
            && self.rich <= 1
            && self.quiet <= 1
            && self.time < 2400
            && self.star_wins
    }
    fn record(
        &mut self,
        c: &Content,
        t: &Tower,
        start: &Run,
        end: &Run,
        actions: &[Action],
        f: &Fight,
    ) -> bool {
        if !(2..=7).contains(&f.turns)
            || actions.len() > 7
            || f.biggest_hit > 50_000_000
            || end.losses > 2
            || start.floor == 1 && f.biggest_hit >= 10
        {
            return false;
        }
        let win = f.winner == Winner::A;
        let left = if end.over {
            end.gold
        } else {
            end.gold - c.gold
        };
        self.rich += usize::from(left > 6);
        self.quiet += usize::from(actions.len() < 3);
        self.quality -= (left.min(15) as i32) * 2;
        self.choices |= mask(actions);
        let triggers = f.triggers_per_turn.iter().sum::<u32>();
        self.time += 12 * actions.len() as i32 + (20 + 5 * triggers as i32).min(140);
        self.quality += if win { 5 } else { -4 };
        self.quality -= 3 * actions.len() as i32 + (f.turns as i32 - 4).abs() * 3;
        if let Some(i) = reversal(c, t, start, actions, f) {
            self.answers += 1;
            if matches!(actions[i], Reorder { .. }) {
                self.quality += 24
            }
        }
        let Some(i) = star(&end.team, self.star) else {
            return false;
        };
        let uid = format!("A{}", i + 1);
        if f.stats[i].triggers > 0 {
            self.star_active += 1;
        }
        let mut chain = 0;
        let mut last_effect = 0;
        let mut best_chain = 0;
        let mut final_peak = 0;
        let mut floor_peak = 0;
        let mut last_blow = false;
        for e in &f.events {
            match &e.kind {
                EventKind::Turn { .. } if win && e.turn > 1 => {
                    let mut count = [0; 2];
                    let mut hp = [0i64; 2];
                    for (id, s) in &e.after {
                        if s.alive {
                            let side = usize::from(id.starts_with('B'));
                            count[side] += 1;
                            hp[side] += i64::from(s.hp) + i64::from(s.sh)
                        }
                    }
                    // Behind on both bodies and effective HP, or outmatched 2:1 on HP.
                    if count[0] < count[1] && hp[0] < hp[1] || hp[1] > 2 * hp[0] {
                        self.swing = start.floor
                    }
                }
                EventKind::Trigger { .. } => {
                    chain = 0;
                    last_effect = e.turn
                }
                EventKind::Node {
                    ability,
                    fizzle: false,
                    unit,
                    ..
                } => {
                    if unit == &uid {
                        best_chain = best_chain.max(chain + 1)
                    }
                    chain += 1;
                    if chain >= 3 {
                        self.variety |= 8
                    }
                    self.variety |= match ability {
                        Ability::Treant | Ability::Reanimate => 1,
                        Ability::Plague => 2,
                        Ability::Shield => 4,
                        _ => 0,
                    }
                }
                EventKind::Summon { .. } => self.variety |= 1,
                EventKind::Death { unit, killer } if unit.starts_with('B') => {
                    // A wave can contain hits from several sources. Use the same
                    // final part as the engine, and require an ability, not Strike.
                    last_blow = killer.as_ref() == Some(&uid)
                        && e.cause.is_some_and(|j| {
                            matches!(&f.events[j].kind, EventKind::Slam { hits, .. }
                            if hits.iter().find(|h| &h.unit == unit)
                                .and_then(|h| h.parts.last())
                                .is_some_and(|p| matches!(p.node, OriginNode::Index(_))))
                        });
                }
                EventKind::Slam { hits, .. } => {
                    for h in hits {
                        for p in &h.parts {
                            let d = p.a * p.c;
                            if d > 1 {
                                last_effect = e.turn
                            }
                            if h.unit.starts_with('B')
                                && p.src.as_ref().is_some_and(|id| id.starts_with('A'))
                            {
                                floor_peak = floor_peak.max(d);
                                if p.src.as_deref() == Some(&uid) {
                                    final_peak = final_peak.max(d)
                                }
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        if floor_peak > self.peak {
            self.peak = floor_peak;
            self.peak_floor = start.floor;
            self.records += 1;
        }
        if self.peak > 5_000_000 || f.turns.saturating_sub(last_effect) > 1 {
            return false;
        }
        if end.over {
            if !end.won || end.losses == 0 || end.team[i].nodes.len() != 3 {
                return false;
            }
            let mut without = end.team.clone();
            without.remove(i);
            self.close = f.survivors[0] == 1 || self.swing == start.floor;
            self.star_wins = best_chain == 3
                && last_blow
                && fight(c, &without, &start.opponent.team, f.seed, Log::Result).winner
                    == Winner::B;
            self.quality += if final_peak == self.peak { 80 } else { 0 };
            self.quality += if f.survivors[0] == 1 { 50 } else { 0 };
            if f.events.last().unwrap().after[&uid].alive {
                self.quality += 35
            }
            self.quality += f.stats[i].damage.max(1).ilog10().min(4) as i32 * 12;
            self.quality += f.biggest_hit.max(1).ilog10().min(4) as i32 * 16;
        }
        true
    }
}
fn star(team: &[Unit], key: u32) -> Option<usize> {
    team.iter()
        .position(|u| u.nodes.iter().any(|n| n.key == key))
}

// Replay the edit through the public screen API, including StartFight.
fn review(c: &Content, t: &Tower, s: &Script, key: u32) -> Option<(Score, Film)> {
    let mut r = Run::new(c, t, s.seed);
    let mut score = Score {
        star: key,
        ..Default::default()
    };
    let mut floors = Vec::new();
    for steps in &s.steps {
        let start = r.clone();
        for a in steps.strip_suffix(&[StartFight])? {
            r.act(c, t, a.clone()).ok()?;
        }
        let f = r.act(c, t, StartFight).ok()??;
        if !score.record(c, t, &start, &r, steps, &f) {
            return None;
        }
        floors.push(Floor {
            floor: start.floor,
            gold: start.gold,
            enemy: start.opponent,
            actions: steps.clone(),
            result: f.winner,
            lives: r.lives,
            turns: f.turns,
            biggest_hit: f.biggest_hit,
        });
    }
    if !r.won {
        return None;
    }
    let total = score.rank();
    Some((
        score,
        Film {
            seed: s.seed,
            strategy: s.way,
            floors,
            total,
        },
    ))
}
#[derive(Clone)]
struct Cut {
    r: Run,
    score: Score,
    steps: Vec<Vec<Action>>,
    held: Option<usize>,
}
fn side(u: &Unit, key: u32) -> Option<Side> {
    u.nodes.iter().find(|n| n.key == key).map(|n| n.dir)
}
fn step(c: &Content, t: &Tower, r: &mut Run, acts: &mut Vec<Action>, a: Action) -> Option<()> {
    if let Reorder { from, to } = a {
        // A newly bought unit could have gone straight to that place.
        r.team
            .get(from.min(to)..=from.max(to))?
            .iter()
            .filter(|u| u.battles > 0)
            .nth(1)?;
    }
    // A rejected prefix edit must never affect the position we continue from.
    if let MoveAbility { unit, key, to } = a {
        let u = r.team.get(unit)?;
        let after = u.move_ability(c, key, to).ok()?;
        if side(u, key) == side(&after, key) {
            return None;
        }
    }
    r.act_with_log(c, t, a.clone(), Log::Result).ok()?;
    acts.push(a);
    Some(())
}
// Try a small edit of the bot's continuation. Protect the opening purchase,
// favour further levels and keep a reserved card only if bought next shop.
fn variant(
    c: &Content,
    t: &Tower,
    cut: &Cut,
    way: Way,
    rng: &mut Rng,
    follow: bool,
) -> Option<(Run, Vec<Action>)> {
    let mut r = cut.r.clone();
    let mut actions = vec![];
    let key = cut.score.star;
    let need = ALL ^ cut.score.choices;
    let mut held = cut.held;
    let leader = star(&r.team, key)?;
    if r.team[leader].nodes.len() < 3 && rng.index(3) != 0 {
        let candidates: Vec<_> = (0..r.team.len())
            .filter(|&j| can_fuse(c, &r.team[leader], &r.team[j]))
            .collect();
        if !candidates.is_empty() {
            let from = candidates[rng.index(candidates.len())];
            let swap = need & SWAP != 0 || rng.index(2) == 0;
            let fuse = if swap {
                Fuse {
                    from: leader,
                    into: from,
                }
            } else {
                Fuse { from, into: leader }
            };
            step(c, t, &mut r, &mut actions, fuse)?;
            if swap && r.fusion.as_ref()?.other.trigger != r.team[r.fusion.as_ref()?.unit].trigger {
                step(c, t, &mut r, &mut actions, SwapTrigger)?;
            }
            step(c, t, &mut r, &mut actions, Seal)?;
        }
    }
    let leader = star(&r.team, key)?;
    if r.team[leader].nodes.len() >= 2 && (rng.index(if need & MOVE != 0 { 2 } else { 7 }) == 0) {
        let moves = sane_move_actions(c, &r.team[leader], leader);
        if !moves.is_empty() {
            let a = moves[rng.index(moves.len())].clone();
            step(c, t, &mut r, &mut actions, a)?;
        }
    }
    if held.is_none()
        && r.gold >= c.cost + c.reroll
        && actions.len() < 5
        && rng.index(if need & ROLL != 0 || r.gold > 9 { 2 } else { 7 }) == 0
    {
        step(c, t, &mut r, &mut actions, Reroll)?;
    }
    let mut sold = false;
    for _ in 0..4 {
        if actions.len() >= 6 || r.gold < c.cost {
            break;
        }
        let mut buys = Vec::new();
        for (offer, o) in r.offers.iter().enumerate() {
            let Some(o) = o else { continue };
            if held.is_some_and(|k| k != offer) {
                continue;
            }
            let w = if way.unit_is_on_way(&o.unit) { 4 } else { 1 };
            buys.extend(std::iter::repeat_n(
                Buy {
                    offer,
                    place: rng.index(r.team.len() + 1),
                },
                w,
            ));
            for (into, u) in r.team.iter().enumerate() {
                if stack(c, u, &o.unit).is_ok() {
                    buys.extend(std::iter::repeat_n(
                        BuyAndStack { offer, into },
                        if (follow && u.nodes.iter().any(|n| n.key == key))
                            || (!follow && into == leader)
                        {
                            16
                        } else {
                            3
                        },
                    ))
                }
            }
        }
        if buys.is_empty() {
            break;
        }
        let mut buy = buys[rng.index(buys.len())].clone();
        if let Buy { offer, .. } = buy
            && r.team.len() == c.team_size
        {
            if actions.len() > 4 || sold {
                break;
            }
            let idx = r
                .team
                .iter()
                .enumerate()
                .filter(|(_, u)| {
                    !u.nodes.iter().any(|n| n.key == key) && u.battles > 0 && u.nodes.len() == 1
                })
                .min_by_key(|(_, u)| u.p + u.hp + if way.unit_is_on_way(u) { 10 } else { 0 })
                .map(|(i, _)| i);
            let Some(unit) = idx else { break };
            step(c, t, &mut r, &mut actions, Sell { unit })?;
            sold = true;
            buy = Buy {
                offer,
                place: rng.index(r.team.len() + 1),
            };
        }
        step(c, t, &mut r, &mut actions, buy)?;
        held = None;
        if r.gold <= 6 && rng.index(4) == 0 {
            break;
        }
    }
    if held.is_some() || matches!(actions.last(), Some(Reroll)) {
        return None;
    }
    if actions.len() < 6
        && r.team.len() > 1
        && rng.index(if need & ORDER != 0 { 2 } else { 5 }) == 0
    {
        let from = rng.index(r.team.len());
        let to = if from == 0 {
            1 + rng.index(r.team.len() - 1)
        } else {
            0
        };
        if r.team[from].battles > 0 {
            step(c, t, &mut r, &mut actions, Reorder { from, to })?;
        }
    }
    if actions.len() < 6 && r.floor < t.floors.len() && need & FREEZE != 0 {
        let mut best = None;
        for (offer, o) in r.offers.iter().enumerate() {
            if let Some(o) = o
                && (way.unit_is_on_way(&o.unit)
                    || stack(c, &r.team[star(&r.team, key)?], &o.unit).is_ok())
            {
                best = Some(offer)
            }
        }
        if let Some(offer) = best {
            step(c, t, &mut r, &mut actions, Freeze { offer })?
        }
    }
    if actions.is_empty() {
        return None;
    }
    Some((r, actions))
}

fn advance(c: &Content, t: &Tower, parent: &Cut, mut r: Run, mut acts: Vec<Action>) -> Option<Cut> {
    if acts.is_empty()
        || acts.iter().any(|a| matches!(a, Reroll))
            && !acts
                .iter()
                .rev()
                .take_while(|a| **a != Reroll)
                .any(|a| purchase(a).is_some())
    {
        return None;
    }
    let mut score = parent.score.clone();
    let held = acts.iter().find_map(|a| {
        if let Freeze { offer } = a {
            Some(*offer)
        } else {
            None
        }
    });
    let f = r.act(c, t, StartFight).ok()??;
    acts.push(StartFight);
    if !score.record(c, t, &parent.r, &r, &acts, &f) {
        return None;
    }
    let mut steps = parent.steps.clone();
    steps.push(acts);
    Some(Cut {
        r,
        steps,
        score,
        held,
    })
}

fn focus(c: &Content, t: &Tower, script: &Script) -> Option<u32> {
    let mut r = Run::new(c, t, script.seed);
    let a = script.steps[0].strip_suffix(&[StartFight])?;
    for act in a {
        r.act(c, t, act.clone()).ok()?;
    }
    Some(
        r.team
            .iter()
            .max_by_key(|u| (script.way.unit_is_on_way(u), u.hp + u.p))?
            .id,
    )
}
fn improve(c: &Content, t: &Tower, script: &Script) -> Option<(Score, Script)> {
    // When a purchase shifts the row, try concentrating stacks on the same
    // hero and, separately, developing the unit that took its place.
    // Vary the length of the preserved opening as well as the search seed.
    [5, 5, 2, 1, 3, 5, 1, 4]
        .into_iter()
        .enumerate()
        .filter_map(|(pass, opening)| search(c, t, script, pass as u32, opening))
        .max_by_key(|(score, _)| (score.ready(), score.rank()))
}
fn search(
    c: &Content,
    t: &Tower,
    script: &Script,
    pass: u32,
    opening: usize,
) -> Option<(Score, Script)> {
    let key = focus(c, t, script)?;
    let mut cur = Cut {
        r: Run::new(c, t, script.seed),
        score: Score {
            star: key,
            ..Default::default()
        },
        steps: vec![],
        held: None,
    };
    // Keep the longest concise opening. Drop an unused freeze by branching
    // *before* it changes the next deal, never by editing the random stream.
    for steps in script.steps.iter().take(opening) {
        let mut shop = cur.r.clone();
        let mut acts = vec![];
        let mut shortened = false;
        let mut it = steps
            .strip_suffix(&[StartFight])?
            .iter()
            .cloned()
            .peekable();
        while let Some(mut a) = it.next() {
            if let (Buy { offer, place }, Some(Stack { from, into })) = (&a, it.peek())
                && place == from
            {
                a = BuyAndStack {
                    offer: *offer,
                    into: into - usize::from(into > from),
                };
                it.next();
            }
            if let Freeze { offer } = &a
                && (!script
                    .steps
                    .get(shop.floor)
                    .into_iter()
                    .flatten()
                    .take_while(|a| **a != Reroll)
                    .any(|a| purchase(a) == Some(*offer))
                    || mask(&acts) & FREEZE != 0)
            {
                shortened = true;
                continue;
            }
            if acts.len() >= 6 || step(c, t, &mut shop, &mut acts, a).is_none() {
                shortened = true;
                break;
            }
        }
        if shop.fusion.is_some()
            || cur.held.is_some_and(|i| {
                !acts
                    .iter()
                    .take_while(|a| **a != Reroll)
                    .any(|a| purchase(a) == Some(i))
            })
        {
            break;
        }
        let Some(next) = advance(c, t, &cur, shop, acts) else {
            break;
        };
        cur = next;
        if shortened {
            break;
        }
    }
    if cur.steps.is_empty() {
        return None;
    }
    // Sample extra champion fights to find a close finish by the opening hero.
    // Use fast combat to shortlist them, then keep four complete histories
    // based on their actual event logs, including comebacks and big hits.
    let follow = pass.is_multiple_of(2);
    let mut rng = Rng(script.seed ^ pass.wrapping_mul(0x9e3779b9));
    let mut beam = vec![cur];
    while !beam[0].r.over {
        let mut choices = vec![];
        for parent in &beam {
            let mut seen = std::collections::BTreeSet::new();
            let mut candidates = vec![];
            let last = parent.r.floor == t.floors.len();
            if last && (parent.r.losses == 0 || parent.score.answers == 0) {
                continue;
            }
            for _ in 0..if last { 180 } else { 60 } {
                let Some((r, acts)) = variant(c, t, parent, script.way, &mut rng, follow) else {
                    continue;
                };
                let sig = serde_json::to_vec(&acts).ok()?;
                if !seen.insert(sig) {
                    continue;
                }
                let f = test_fight(c, &r);

                let won = f.winner == Winner::A;
                if !(2..=7).contains(&f.turns) || !won && (last || r.losses >= 2) {
                    continue;
                }
                let i = star(&r.team, key)?;
                let u = &r.team[i];
                if last
                    && (!script.way.unit_is_on_way(u)
                        || u.nodes.len() != 3
                        || f.stats[i].triggers == 0
                        || f.stats[i].damage == 0
                        || (parent.score.peak < 2_000 || parent.score.peak_floor < 8)
                            && f.biggest_hit < parent.score.peak.max(2_000))
                {
                    continue;
                }
                let mut rating = if won { 32 } else { 0 };
                if r.losses == 0 && !won && r.floor >= 7 {
                    rating += 50
                }
                if acts.len() < 2 || r.gold > 6 {
                    rating -= 35
                }
                if last && f.survivors[0] == 1 {
                    rating += 30
                }
                if r.floor >= 8 && (2_000..=5_000_000).contains(&f.biggest_hit) {
                    rating += 36
                }
                if u.nodes.iter().any(|n| {
                    matches!(
                        n.ability,
                        Ability::Bone | Ability::Shot | Ability::Split | Ability::Ricochet
                    )
                }) {
                    rating += 20
                }
                // Give two passes to every damage source equally. Then seek
                // multipliers that can reach the late peak on a short clock.
                if pass >= 2 && u.nodes.iter().any(|n| n.ability == Ability::Bone) {
                    rating += 20
                }
                if pass >= 2
                    && r.team
                        .iter()
                        .any(|v| v.nodes.iter().any(|n| n.ability == Ability::Treant))
                {
                    rating += 10
                }
                rating += ((mask(&acts) & !parent.score.choices).count_ones() * 16) as i32;
                rating +=
                    u.nodes.len() as i32 * 8 + if script.way.unit_is_on_way(u) { 12 } else { 0 };
                rating += f.stats[i].triggers.min(3) as i32 * 6
                    + f.stats[i].damage.max(1).ilog10().min(4) as i32 * 5;
                rating += f.biggest_hit.max(1).ilog10().min(4) as i32 * 5;
                rating += rng.index(18) as i32;
                if parent.score.answers < 2 && reversal(c, t, &parent.r, &acts, &f).is_some() {
                    rating += 30
                }
                candidates.push((rating, r, acts));
            }
            candidates.sort_by_key(|v| -v.0);
            for (_, r, acts) in candidates.into_iter().take(if last { 20 } else { 4 }) {
                if let Some(next) = advance(c, t, parent, r, acts) {
                    choices.push(next)
                }
            }
        }
        if choices.is_empty() {
            return None;
        }
        choices.sort_by_cached_key(|x| {
            let u = &x.r.team[star(&x.r.team, key).unwrap()];
            (
                !x.score.ready(),
                -(x.score.rank()
                    + u.nodes.len() as i32 * 16
                    + if script.way.unit_is_on_way(u) { 18 } else { 0 }
                    + if x.r.losses == 0 && x.r.floor > 7 {
                        -40
                    } else {
                        0
                    }),
            )
        });
        choices.truncate(4);
        beam = choices;
    }
    let best = beam
        .into_iter()
        .max_by_key(|x| (x.score.ready(), x.score.rank()))?;
    Some((
        best.score,
        Script {
            steps: best.steps,
            ..script.clone()
        },
    ))
}
fn directory() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../alchemy/film")
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let timer = Instant::now();
    let c = Content::default();
    let t = Tower::default();
    let count = std::env::args()
        .nth(1)
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(1100);
    let jobs = (0..count).collect::<Vec<_>>();
    // The coordinator waits while five workers process independent seeds.
    let runs: Vec<_> = parallel_map(&jobs, 5, |&i| bot(&c, &t, i))
        .into_iter()
        .flatten()
        .collect();
    eprintln!(
        "{}/{} skilled climbs won with 1–2 losses in {:.1?}",
        runs.len(),
        count,
        timer.elapsed()
    );
    let mut cuts: Vec<_> = parallel_map(&runs, 5, |s| improve(&c, &t, s))
        .into_iter()
        .flatten()
        .filter(|(score, _)| score.ready())
        .collect();
    cuts.sort_by_cached_key(|(score, _)| std::cmp::Reverse(score.rank()));
    let mut selected = vec![];
    for (score, s) in cuts {
        if selected.iter().any(|f: &Film| f.strategy == s.way) {
            continue;
        }
        let (verified, film) = review(&c, &t, &s, score.star).ok_or("replay failed")?;
        assert!(verified.ready() && score.rank() == film.total);
        println!(
            "{} {:?} seed {} score {} • {}.{}s • {} reversals • swing floor {} • player peak {} on floor {}",
            selected.len() + 1,
            s.way,
            s.seed,
            film.total,
            score.time / 10,
            score.time % 10,
            score.answers,
            score.swing,
            score.peak,
            score.peak_floor
        );
        selected.push(film);
        if selected.len() == 3 {
            break;
        }
    }
    if selected.len() != 3 {
        return Err("fewer than three strategies qualified, rerun with a larger seed count".into());
    }
    let dir = directory();
    std::fs::create_dir_all(&dir)?;
    for (i, film) in selected.iter().enumerate() {
        std::fs::write(
            dir.join(format!("{:02}.json", i + 1)),
            serde_json::to_string_pretty(film)? + "\n",
        )?;
    }
    eprintln!("Wrote three verified replays in {:.1?}", timer.elapsed());
    Ok(())
}

#[test]
fn shipped_films_replay_through_screen_api() {
    let c = Content::default();
    let t = Tower::default();
    let mut ways = std::collections::BTreeSet::new();
    for i in 1..=3 {
        let path = directory().join(format!("{i:02}.json"));
        let film: Film = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(ways.insert(film.strategy));
        let script = Script {
            seed: film.seed,
            way: film.strategy,
            steps: film.floors.iter().map(|f| f.actions.clone()).collect(),
        };
        let key = focus(&c, &t, &script).unwrap();
        let (score, replay) =
            review(&c, &t, &script, key).expect("all recorded actions must be legal");
        assert_eq!(
            film, replay,
            "including all enemies, gold, lives, results and score"
        );
        assert!(score.ready(), "{score:?}");
        assert!((2_000..=5_000_000).contains(&score.peak));
        assert!(score.peak_floor >= 8 && score.records >= 3);
        assert!(film.floors.last().is_some_and(|f| f.result == Winner::A));
        let mut r = Run::new(&c, &t, film.seed);
        let mut held = None;
        let mut surplus = 0;
        let mut quiet = 0;
        for floor in &film.floors {
            let start = r.clone();
            assert_eq!(floor.actions.last(), Some(&StartFight));
            assert!((2..=7).contains(&floor.actions.len()));
            quiet += usize::from(floor.actions.len() == 2);
            for a in &floor.actions {
                match a {
                    StartFight => surplus += usize::from(r.gold > 6),
                    Freeze { offer } => {
                        assert!(held.is_none());
                        held = Some(r.offers[*offer].as_ref().unwrap().unit.id)
                    }
                    MoveAbility { unit, key, .. } => {
                        let was = side(&r.team[*unit], *key).unwrap();
                        let mut after = r.clone();
                        after.act(&c, &t, a.clone()).unwrap();
                        assert_ne!(side(&after.team[*unit], *key), Some(was));
                    }
                    _ => (),
                }
                if let Some(offer) = purchase(a)
                    && held == Some(r.offers[offer].as_ref().unwrap().unit.id)
                {
                    held = None
                }
                if let Some(battle) = r.act(&c, &t, a.clone()).unwrap() {
                    // Omit just the named decision, replaying everything else.
                    if let Some(skip) = reversal(&c, &t, &start, &floor.actions, &battle) {
                        let mut alt = start.clone();
                        for (j, other) in floor.actions.iter().enumerate() {
                            if j == skip {
                                continue;
                            }
                            if let Some(lost) = alt.act(&c, &t, other.clone()).unwrap() {
                                assert_eq!(lost.seed, battle.seed);
                                assert_eq!((battle.winner, lost.winner), (Winner::A, Winner::B))
                            }
                        }
                    }
                }
            }
        }
        assert_eq!((surplus, quiet), (score.rich, score.quiet));
        assert!(held.is_none() && r.won && (1..=2).contains(&r.losses));
        assert_eq!(
            r,
            Run::replay(&c, &t, film.seed, &script.steps.concat()).unwrap()
        );
    }
}

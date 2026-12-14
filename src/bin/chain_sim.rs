//! Matched 4×3 diagnostics. Keep the final-board trial separate from the
//! eight real draws. Run --help for the baseline / candidate protocol.
use Command::*;
use Id::*;
use arena_of_ideas::chains::model::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{BufReader, BufWriter};

const EMPTY: Board = [None; 12];
const N: usize = POLICIES.len();
const DANGER: [u64; 8] = [81021, 81024, 81031, 81053, 81056, 81059, 81071, 81099];

fn result([a, b]: Snapshot) -> usize {
    match a.score.cmp(&b.score) {
        std::cmp::Ordering::Greater => 0,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => 2,
    }
}
fn points(end: Snapshot) -> f64 {
    [1., 0.5, 0.][result(end)]
}

fn layout(board: Board) -> String {
    board
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let c = (*c)?;
            let names = c
                .lines()
                .map(|id| id.def().name)
                .collect::<Vec<_>>()
                .join("+");
            Some(format!(
                "{} {}{} V{}",
                coord(i),
                names,
                c.dir.arrow(),
                c.value
            ))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// Canonical purchases, then free movement. A Sculptor bought second
// directly below the first card is the only distinct purchase trigger.
fn place(s: &Shop, from: usize, to: usize) -> Shop {
    if from == to {
        s.clone()
    } else {
        s.changed(Move(from, to)).unwrap()
    }
}

fn enumerate(shop: &Shop, mut visit: impl FnMut(&Shop)) {
    visit(shop);
    // Only singletons can coincide across pairs (including rounded fusions).
    // Offers, cash and charge no longer matter when we seal this fight.
    let mut seen = HashSet::new();
    let mut single = |s: &Shop, at: usize| {
        let c = s.board[at].unwrap();
        if seen.insert((c.id, c.donor, c.value, c.dir as u8)) {
            for x in 0..12 {
                visit(&place(s, at, x));
            }
        }
    };
    let mut pairs = Vec::new();
    for a in 0..6 {
        for dir in Direction::ALL {
            let one = shop
                .changed(Buy {
                    slot: a,
                    at: 0,
                    dir,
                })
                .unwrap();
            single(&one, 0);
            for b in 0..6 {
                if a == b {
                    continue;
                }
                for at in [1, 4] {
                    if (at == 1 && a > b) || (at == 4 && shop.offers[b] != Some(Sculptor)) {
                        continue;
                    }
                    for dir in Direction::ALL {
                        let pair = one.changed(Buy { slot: b, at, dir }).unwrap();
                        let pair = place(&pair, at, 1);
                        for (receiver, donor) in [(0, 1), (1, 0)] {
                            single(&pair.changed(Infuse { receiver, donor }).unwrap(), receiver);
                            single(&pair.changed(Sell(donor)).unwrap(), receiver);
                            if pair.board[donor].unwrap().id == Teacher {
                                let below = receiver + 4;
                                single(
                                    &place(&pair, donor, below).changed(Sell(below)).unwrap(),
                                    receiver,
                                );
                            }
                        }
                        pairs.push(pair);
                    }
                }
            }
        }
    }
    // Selling before buying again gives an ordinary single. Selling both
    // or a fusion gives empty. Two sales leave only 2g, so no third buy.
    for pair in pairs {
        for x in 0..12 {
            let moved = place(&pair, 0, x);
            let second = if x == 1 { 0 } else { 1 };
            for y in 0..12 {
                if x != y {
                    visit(&place(&moved, second, y));
                }
            }
        }
    }
}
// A reproducible accessibility proxy, not a model of what a person will spot.
// Take the straight entry and optionally Infuse B2 into A2. Deduplicate by
// immediate practice payoff, ignoring names, future growth and empty moves.
fn straight_routes(shop: &Shop, rival: Board) -> Value {
    let mut effects = BTreeMap::new();
    let mut best = 2;
    let mut example = Value::Null;
    for a in 0..6 {
        let buy = |slot, at| Buy {
            slot,
            at,
            dir: Direction::Right,
        };
        let one = shop.changed(buy(a, 4)).unwrap();
        for b in 0..6 {
            if a == b {
                continue;
            }
            let pair = one.changed(buy(b, 5)).unwrap();
            let fused = pair
                .changed(Infuse {
                    receiver: 4,
                    donor: 5,
                })
                .unwrap();
            for s in [&pair, &fused] {
                let board = s.fight_board().unwrap();
                let practice = duel([board, EMPTY], 1).end()[0];
                let key = [
                    practice.score,
                    practice.shield,
                    practice.mana,
                    practice.charge,
                ];
                if practice.score > 0 {
                    effects.entry(key).or_insert_with(|| layout(board));
                }
                let actual = duel([board, rival], 1).end();
                if example.is_null() || result(actual) < best {
                    best = result(actual);
                    example = json!({"board":layout(board),"score":actual.map(|x|x.score)});
                }
            }
        }
    }
    let routes: Vec<_> = effects
        .into_iter()
        .map(|(effect, board)| json!([effect, board]))
        .collect();
    json!({"scoring_routes":routes,"best_result":best,"example":example})
}

fn opening(seed: u64, rival: Board) -> Value {
    let shop = Shop::first(seed);
    let mut wdl = [0usize; 3];
    let mut best = (i64::MIN, 0);
    let mut line = Value::Null;
    let mut loss = Value::Null;
    enumerate(&shop, |s| {
        let end = duel([s.fight_board().unwrap(), rival], 1).end();
        let k = result(end);
        wdl[k] += 1;
        let margin = i64::from(end[0].score) - i64::from(end[1].score);
        let describe = || {
            json!({"shop":layout(s.board),"score":end.map(|s|s.score),
            "blocked":end.map(|s|s.blocked),"shield_left":end.map(|s|s.shield),"mana":end.map(|s|s.mana)})
        };
        let rank = (margin, end[1].blocked + end[0].score);
        if rank > best {
            best = rank;
            line = describe();
        }
        if k == 2 && loss.is_null() && s.board[4].is_some() && s.board[5].is_some() {
            loss = describe();
        }
    });
    let h = ghost(ghost_index(seed, 1));
    json!({"seed":seed,"offers":offers(seed,1),"draw":[h.seed,format!("{:?}",h.policy)],
        "straight":straight_routes(&shop,rival),"rival":layout(rival),"wdl":wdl,"boards":wdl.iter().sum::<usize>(),
        "forced":best.0<0,"best":line,"loss":loss})
}

fn guarantees(first: u64) -> Value {
    let mut paths = HashSet::new();
    for a in roster().iter().filter(|c| c.tier == 1) {
        for b in roster().iter().filter(|c| c.tier == 1 && c.id != a.id) {
            let mut board = EMPTY;
            board[4] = Some(Card::new(a.id, Direction::Right));
            board[5] = Some(Card::new(b.id, Direction::Right));
            if duel([board, EMPTY], 1).end()[0].score > 0 {
                paths.insert((a.id, b.id));
            }
        }
    }
    let mut missing = vec![];
    let mut broken = vec![];
    for seed in first..first + 20000 {
        for r in 1..=8 {
            let ids = offers(seed, r);
            if r == 1
                && !ids
                    .iter()
                    .any(|a| ids.iter().any(|b| paths.contains(&(*a, *b))))
            {
                missing.push(seed);
            }
            if ids
                .iter()
                .enumerate()
                .any(|(i, id)| ids[..i].contains(id) || id.def().tier > r.div_ceil(2))
                || (matches!(r, 1 | 3)
                    && !ids
                        .iter()
                        .any(|id| matches!(id, Spark | Ember | Flint | Scout | Breaker | Thief)))
                || (r == 7 && !ids.iter().any(|id| id.def().tier == 4))
            {
                broken.push((seed, r));
            }
        }
    }
    json!({"first":first,"shops":20000,"missing_scoring_pair":missing,"broken":broken})
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Experiment {
    Rampart,
    Shield,
    Opening,
    Combined,
    Reserve,
    Balance,
    // Round four, in trial order.
    Growth,
    Bank,
    Guard,
    Follow,
    Breach,
    Kindle,
    Pierce,
    Sapling,
    Siege,
    Tinder,
    Sprout,
    Shatter,
    Forge,
    Temper,
    Rooted,
    Direct,
}

impl Experiment {
    fn block(self) -> Block {
        match self {
            Self::Rampart | Self::Shield | Self::Opening | Self::Combined => Block::Second,
            Self::Reserve | Self::Balance => Block::Third,
            _ => Block::Fourth,
        }
    }

    fn guard(self) -> bool {
        self.block() == Block::Fourth && !matches!(self, Self::Growth | Self::Bank)
    }

    fn placement_credit(self, policy: Policy, round: u8) -> Option<fn(&Timeline) -> f64> {
        // Once a second chain opens, unspent Shield can absorb later hits.
        match self {
            Self::Reserve if policy == Policy::Engine && round >= 3 => {
                Some(|t| f64::from(t.end()[0].shield))
            }
            Self::Balance if policy == Policy::Engine && round >= 3 => {
                Some(|t| 0.5 * f64::from(t.end()[0].shield))
            }
            // Practice has no opposing Shield. Count each Breaker hit once
            // more for the amount it could strip in a defensive matchup.
            Self::Breach
            | Self::Siege
            | Self::Tinder
            | Self::Sprout
            | Self::Temper
            | Self::Rooted
            | Self::Shatter
            | Self::Forge
                if policy == Policy::Pressure && round >= 3 =>
            {
                Some(|t| {
                    let removal: u32 = t
                        .ticks
                        .iter()
                        .flat_map(|tick| &tick.events)
                        .filter_map(|e| match e.effect {
                            Effect::Damage(n)
                                if e.side == 0 && e.source.is_some_and(|s| s.id == Breaker) =>
                            {
                                Some(n)
                            }
                            _ => None,
                        })
                        .sum();
                    0.32 * f64::from(t.end()[0].shield) + f64::from(removal)
                })
            }
            // Estimate how much damage the reserve can block from our
            // own pace. Extra Shield above that still has its usual value.
            _ if self.guard()
                && round >= 3
                && matches!(policy, Policy::Rampart | Policy::Engine | Policy::Space) =>
            {
                Some(|t| {
                    let s = t.end()[0];
                    f64::from(s.shield.min(s.score))
                        + 0.32 * f64::from(s.shield.saturating_sub(s.score))
                })
            }
            _ => None,
        }
    }

    fn priority(self, policy: Policy, round: u8, id: Id, board: &Board) -> f64 {
        let has = |id| board.iter().flatten().any(|c| c.has(id));
        match self {
            // After securing a scalable first hit, invest in another turn
            // of damage. Preserve the Shield pilots' defensive openings.
            _ if self.block() == Block::Fourth
                && round == 1
                && !matches!(policy, Policy::Rampart | Policy::Space)
                && [Spark, Ember, Scout].into_iter().any(has)
                && matches!(id, Seed | Blacksmith | Orchard) =>
            {
                15.
            }
            // With a hit secured, bank 3g for three choices next shop
            // instead of filling the growth slot with a second basic hit.
            _ if (self.guard() || matches!(self, Self::Bank))
                && round == 1
                && [Spark, Ember, Scout].into_iter().any(has)
                && (matches!(policy, Policy::Garden | Policy::Pivot | Policy::Pressure)
                    || policy == Policy::Spell
                        && !has(Scout)
                        && matches!(id, Ember | Spark | Flint)) =>
            {
                -100.
            }
            // A stronger Breaker deals more damage AND strips more Shield.
            // Compare a permanent buff from above with growth by Infuse.
            Self::Temper
                if policy == Policy::Pressure
                    && has(Breaker)
                    && id == Blacksmith
                    && !has(Blacksmith) =>
            {
                10.
            }
            Self::Rooted
                if policy == Policy::Pressure
                    && id == Seed
                    && board
                        .iter()
                        .flatten()
                        .any(|c| c.id == Breaker && c.donor.is_none()) =>
            {
                10.
            }
            // Prefer a Shield-breaking hit even over a fresh Spark.
            Self::Shatter | Self::Temper | Self::Rooted | Self::Direct
                if policy == Policy::Pressure && id == Breaker =>
            {
                if has(Breaker) {
                    6.
                } else {
                    1.
                }
            }
            // Pressure can strip more than one layer on the same route.
            Self::Pierce | Self::Siege | Self::Tinder | Self::Sprout | Self::Forge
                if policy == Policy::Pressure && id == Breaker && has(Breaker) =>
            {
                5.
            }
            // Give the first Wildfire a chance to grow with Seed or join
            // an existing repeat route before the board fills.
            _ if policy == Policy::Pivot
                && round > 1
                && id == Wildfire
                && !has(Wildfire)
                && match self {
                    Self::Kindle => has(Seed) || has(Ember),
                    Self::Sapling => has(Seed),
                    Self::Tinder | Self::Shatter | Self::Temper | Self::Rooted | Self::Direct => {
                        has(Ember)
                    }
                    Self::Forge => has(Ember) || (has(Blacksmith) && has(Seed)),
                    Self::Sprout => board
                        .iter()
                        .flatten()
                        .any(|c| c.id == Seed && c.donor.is_none()),
                    _ => false,
                } =>
            {
                11.
            }
            // After securing Shield removal, Pivot can afford a finisher
            // that rewards long chains. Prefer the first Wildfire to a
            // redundant direct hit, but keep the first Ember and Spark.
            _ if self.guard()
                && !matches!(self, Self::Guard)
                && policy == Policy::Pivot
                && id == Wildfire
                && has(Breaker)
                && !has(Wildfire)
                && board.iter().flatten().count() >= 4 =>
            {
                9.
            }
            // Let the Shield build collect Charge from blocks before buying
            // another offensive card. Never seek a duplicate aura.
            Self::Rampart | Self::Combined
                if policy == Policy::Rampart
                    && (3..=6).contains(&round)
                    && id == SunMirror
                    && !has(SunMirror) =>
            {
                6.
            }
            // Give Engine a direct answer to Shield, without displacing
            // the first Well or its supported Charge spender.
            Self::Shield if policy == Policy::Engine && id == Breaker && !has(Breaker) => 6.,
            // Spend one opening purchase on growth or a generator when
            // offered. Keep the second decision with the individual pilot.
            Self::Opening | Self::Combined
                if round == 1
                    && board.iter().all(Option::is_none)
                    && matches!(id, Seed | Orchard | Well | Dynamo) =>
            {
                25.
            }
            _ => 0.,
        }
    }
}

// The separate Mana diagnostic lets Spell secure its first Well before
// ranking other purchases, and decline unsupported spenders. Filtering is
// advice to the pilot only: the Run below sees the full, original shop.
#[derive(Clone, Copy, Default)]
struct Plan {
    production: bool,
    experiment: Option<Experiment>,
    trial: bool,
    mana: bool,
    pass: Option<Id>,
}

fn turn(run: &Run, policy: Policy, plan: Plan) -> Vec<Command> {
    let policy = if plan.trial { policy.trial() } else { policy };
    let mut shop = run.shop.clone();
    let mut commands = vec![];
    if plan.mana && policy == Policy::Spell {
        let owns = |card: Id| run.shop.board.iter().flatten().any(|c| c.has(card));
        if !owns(Well) {
            if shop.offers.contains(&Some(Well)) && shop.board.contains(&None) {
                // Ask the original pilot for its square and arrow too.
                let mut only_well = shop.clone();
                only_well.offers = shop.offers.map(|o| o.filter(|id| *id == Well));
                let cmd = pilot_turn_with_preferences(
                    &only_well,
                    run.seed,
                    policy,
                    run.round,
                    None,
                    |_, _| 0.,
                )
                .commands[0];
                assert!(matches!(cmd, Buy { .. }));
                shop = shop.changed(cmd).unwrap();
                commands.push(cmd);
            } else if !owns(Scout) && !owns(Pact) && !shop.offers.contains(&Some(Scout)) {
                for offer in &mut shop.offers {
                    if matches!(offer, Some(Bolt | Storm | Overdrive | Barrier)) {
                        *offer = None;
                    }
                }
            }
        }
    }
    for offer in &mut shop.offers {
        if offer.is_some() && *offer == plan.pass && (plan.pass != Some(Eclipse) || run.round == 7)
        {
            *offer = None;
        }
    }
    if plan.production {
        return pilot_turn(&shop, run.seed, policy, run.round).commands;
    }
    let credit = plan
        .experiment
        .and_then(|e| e.placement_credit(policy, run.round));
    let turn =
        pilot_turn_with_preferences(&shop, run.seed, policy, run.round, credit, |id, board| {
            plan.experiment
                .map_or(0., |e| e.priority(policy, run.round, id, board))
        });
    commands.extend(turn.commands);
    commands
}

#[derive(Default, Serialize)]
struct Actions {
    bought: BTreeMap<&'static str, usize>,
    fused: BTreeMap<String, usize>,
    no_buy: [usize; 8],
    garden_buys: [BTreeMap<&'static str, usize>; 8],
}

fn play(seed: u64, policy: Policy, plan: Plan, stats: &mut Actions) -> [PilotRound; 8] {
    let mut run = Run::new(seed);
    std::array::from_fn(|r| {
        if r > 0 {
            assert!(run.accept(Continue));
        }
        let commands = turn(&run, policy, plan);
        let mut bought = false;
        for &cmd in &commands {
            match cmd {
                Buy { slot, .. } => {
                    let name = run.shop.offers[slot].unwrap().def().name;
                    *stats.bought.entry(name).or_default() += 1;
                    if policy == Policy::Garden {
                        *stats.garden_buys[r].entry(name).or_default() += 1;
                    }
                    bought = true;
                }
                Infuse { receiver, donor } => {
                    let name = |i: usize| run.shop.board[i].unwrap().id.def().name;
                    *stats
                        .fused
                        .entry(format!("{} + {}", name(receiver), name(donor)))
                        .or_default() += 1;
                }
                _ => {}
            }
            assert!(run.accept(cmd), "{seed} {policy:?} {r} {cmd:?}");
        }
        stats.no_buy[r] += usize::from(!bought);
        let pre_end = run.shop.clone();
        assert!(run.accept(Fight));
        let [us, them] = run.battle.as_ref().unwrap().initial;
        assert_eq!(them.board, opponent(seed, run.round));
        PilotRound {
            commands,
            pre_end,
            board: us.board,
        }
    })
}

// A trial history never learns the rival: no win income or combat carry.
// Thus the identical legal command stream can be scored against fixed
// and regenerated opponents without leaking either into the next shop.
fn rivals(plan: Plan) -> Vec<[Board; 8]> {
    (0..GHOST_COUNT)
        .map(|i| {
            let h = ghost(i);
            if plan.production {
                return h.rounds.each_ref().map(|r| r.board);
            }
            let turns = play(h.seed, h.policy, plan, &mut Actions::default());
            // Compare the independently frozen simulator to the playable
            // command stream, including non-scoring actions and placement.
            if matches!(plan.experiment, Some(Experiment::Shatter)) {
                for (a, b) in turns.iter().zip(&h.rounds) {
                    assert_eq!(a.commands, b.commands);
                    assert_eq!(a.board, b.board);
                }
            }
            turns.map(|r| r.board)
        })
        .collect()
}

fn checked(a: Board, b: Board, round: u8) -> Timeline {
    let t = duel([a, b], round);
    let [x, y] = t.end();
    assert_eq!(duel([b, a], round).end(), [y, x]);
    t
}

fn prepare(shop: &Shop, enemy: Board, rng: u32) -> Board {
    let mut copy = shop.clone();
    for cmd in arrange(shop.board, enemy, 8, rng, 18) {
        copy = copy.changed(cmd).unwrap();
    }
    copy.fight_board().unwrap()
}

#[derive(Default, Serialize)]
struct Round {
    wdl: [usize; 3],
    zero_zero: usize,
    shield_zero_zero: usize,
    skips: BTreeMap<&'static str, usize>,
    #[serde(skip)]
    raw: Vec<u32>,
    #[serde(skip)]
    score: Vec<u32>,
    peak: Option<(u32, u64, String)>,
}

impl Round {
    fn add(&mut self, seed: u64, policy: Policy, t: &Timeline) {
        let end = t.end();
        self.wdl[result(end)] += 1;
        if end.iter().all(|s| s.score == 0) {
            self.zero_zero += 1;
            self.shield_zero_zero += usize::from(end.iter().any(|s| s.blocked > 0));
        }
        if self.peak.as_ref().is_none_or(|peak| end[0].score > peak.0) {
            self.peak = Some((end[0].score, seed, format!("{policy:?}")));
        }
        self.score.push(end[0].score);
        self.raw.push(end[0].score + end[1].blocked);
        for event in t
            .ticks
            .iter()
            .flat_map(|t| &t.events)
            .filter(|e| e.side == 0)
        {
            let reason = match event.effect {
                Effect::MissingMana(_) => "mana",
                Effect::MissingCharge(_) => "charge",
                Effect::NotFirst => "not_first",
                Effect::NotLast => "not_last",
                Effect::NoTarget => "no_target",
                _ => continue,
            };
            *self.skips.entry(reason).or_default() += 1;
        }
    }
    fn report(&mut self) -> Value {
        let mut v = json!(self);
        v["raw_p50_p95_max"] = json!(tails(&mut self.raw));
        v["score_p50_p95_max"] = json!(tails(&mut self.score));
        v
    }
}
fn tails(values: &mut [u32]) -> [u32; 3] {
    values.sort_unstable();
    [50, 95, 100].map(|p| values[(values.len() - 1) * p / 100])
}

// One independent value per shop seed, averaging policies within seed.
// Express match points on a 0..100 scale, including for paired changes.
fn interval(xs: impl Iterator<Item = f64>) -> Value {
    let xs: Vec<_> = xs.collect();
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let se = (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n * (n - 1.))).sqrt();
    json!({"pct":100.*mean,"ci95":[100.*(mean-1.96*se),100.*(mean+1.96*se)]})
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Outcomes {
    games: [[f64; 8]; N],
    blind: [f64; N],
    scout: [f64; N],
    robin: [f64; N],
    #[serde(default)]
    matchups: Option<[[f64; N]; N]>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Sample {
    seed: u64,
    offers: [[Id; 6]; 8],
    draws: [usize; 8],
    rivals: [Board; 8],
    outcomes: Outcomes,
}

#[derive(Default)]
struct Campaign {
    rounds: [Round; 8],
    blind: [usize; 3],
    scout: [usize; 3],
    changed: usize,
    mana_skips: [usize; N],
    samples: Vec<Sample>,
}

impl Campaign {
    fn add(&mut self, mut sample: Sample, players: &[[PilotRound; 8]; N]) {
        let seed = sample.seed;
        let o = &mut sample.outcomes;
        for (i, turns) in players.iter().enumerate() {
            for (r, turn) in turns.iter().enumerate() {
                let t = checked(turn.board, sample.rivals[r], r as u8 + 1);
                self.rounds[r].add(seed, POLICIES[i], &t);
                self.mana_skips[i] += t
                    .ticks
                    .iter()
                    .flat_map(|t| &t.events)
                    .filter(|e| e.side == 0 && matches!(e.effect, Effect::MissingMana(_)))
                    .count();
                o.games[i][r] = points(t.end());
            }
            let champ = sample.rivals[7];
            let rng = seed as u32 * 3109 + i as u32;
            let search = |target| checked(prepare(&turns[7].pre_end, target, rng), champ, 8).end();
            let blind = search(EMPTY);
            let scout = search(champ);
            self.blind[result(blind)] += 1;
            self.scout[result(scout)] += 1;
            self.changed += usize::from(result(blind) != result(scout));
            o.blind[i] = points(blind);
            o.scout[i] = points(scout);
        }
        self.samples.push(sample);
    }
    fn report(&mut self) -> Value {
        let lift = interval(
            self.samples
                .iter()
                .map(|s| avg(s.outcomes.scout) - avg(s.outcomes.blind)),
        );
        let stalls: usize = self.rounds[1..].iter().map(|r| r.zero_zero).sum();
        let runs = self.samples.len() * N;
        let win = self.blind[0] as f64 / runs as f64;
        json!({"runs":runs,"rounds":self.rounds.each_mut().map(Round::report),"mana_skips_by_plan":self.mana_skips,
            "post_opening_stalls":stalls,"stalls_ok":stalls*20<=7*runs,
            "champion":{"blind_wdl":self.blind,"scouted_wdl":self.scout,"changed":self.changed,
            "blind":interval(self.samples.iter().map(|s|avg(s.outcomes.blind))),
            "scouted":interval(self.samples.iter().map(|s|avg(s.outcomes.scout))),
            "lift":lift,"lift_ok":lift["ci95"][0].as_f64().unwrap()>0.,"blind_win_ok":(0.25..=0.65).contains(&win)}})
    }
}
fn avg(xs: [f64; N]) -> f64 {
    xs.iter().sum::<f64>() / N as f64
}

fn compare(now: &[Sample], before: &[Sample]) -> Value {
    let deltas = |metric: fn(&Outcomes) -> [f64; N]| {
        interval(
            now.iter()
                .zip(before)
                .map(|(a, b)| avg(metric(&a.outcomes)) - avg(metric(&b.outcomes))),
        )
    };
    let by_plan = (0..N)
        .map(|i| {
            let pairs = now.iter().zip(before);
            let improvement = pairs
                .clone()
                .find(|(a, b)| a.outcomes.blind[i] > b.outcomes.blind[i]);
            json!({
                "lift":interval(pairs.map(|(a,b)|a.outcomes.blind[i]-b.outcomes.blind[i])),
                "improvement_seed":improvement.map(|(a,_)|a.seed)
            })
        })
        .collect::<Vec<_>>();
    // Older saved samples have only plan totals. Do not invent their pair scores.
    let matchups = before
        .iter()
        .all(|s| s.outcomes.matchups.is_some())
        .then(|| {
            (0..N)
                .map(|i| {
                    (0..N)
                        .map(|j| {
                            interval(now.iter().zip(before).map(|(a, b)| {
                                a.outcomes.matchups.as_ref().unwrap()[i][j]
                                    - b.outcomes.matchups.as_ref().unwrap()[i][j]
                            }))
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        });
    json!({"matchups":matchups,"blind_by_plan":by_plan,"blind":deltas(|o|o.blind),"scouted":deltas(|o|o.scout),
        "rounds":(0..8).map(|r|interval(now.iter().zip(before).map(|(a,b)|
            avg(a.outcomes.games.map(|g|g[r]))-avg(b.outcomes.games.map(|g|g[r]))))).collect::<Vec<_>>(),
        "robin":(0..N).map(|i|interval(now.iter().zip(before).map(|(a,b)|a.outcomes.robin[i]-b.outcomes.robin[i]))).collect::<Vec<_>>()})
}

#[derive(Default)]
struct Robin {
    matrix: [[f64; N]; N],
    scores: Vec<u32>,
    peak: Option<(u32, u64, usize, usize)>,
    kept: usize,
    seen: usize,
}
impl Robin {
    fn add(&mut self, seed: u64, players: &[[PilotRound; 8]; N]) -> Outcomes {
        let mut matrix = [[0.; N]; N];
        if (5..=8).any(|r| offers(seed, r).iter().any(|id| id.def().tier == 4)) {
            self.seen += 1;
        }
        for (i, p) in players.iter().enumerate() {
            let b = p[7].board;
            if b.iter()
                .flatten()
                .any(|c| c.lines().any(|id| id.def().tier == 4))
            {
                self.kept += 1;
            }
            for (j, q) in players[..i].iter().enumerate() {
                let end = checked(b, q[7].board, 8).end();
                let x = points(end);
                self.matrix[i][j] += x;
                self.matrix[j][i] += 1. - x;
                matrix[i][j] = x;
                matrix[j][i] = 1. - x;
                for s in end {
                    self.scores.push(s.score);
                    if self.peak.is_none_or(|peak| s.score > peak.0) {
                        self.peak = Some((s.score, seed, i, j));
                    }
                }
            }
        }
        Outcomes {
            robin: matrix.map(|row| row.iter().sum::<f64>() / (N - 1) as f64),
            matchups: Some(matrix),
            ..Default::default()
        }
    }
    fn report(&mut self, samples: &[Sample]) -> Value {
        let n = samples.len() as f64;
        let matrix = self.matrix.map(|row| row.map(|p| 100. * p / n));
        let rates = matrix.map(|row| row.iter().sum::<f64>() / (N - 1) as f64);
        let dominates = (0..N)
            .filter(|&i| (0..N).all(|j| i == j || matrix[i][j] > 50.))
            .collect::<Vec<_>>();
        let spread =
            rates.iter().copied().fold(0., f64::max) - rates.iter().copied().fold(100., f64::min);
        // Each row is a whole seed. Resample these rows together to retain
        // correlations between matchups sharing the same offers and pilots.
        let seed_points: Vec<_> = samples
            .iter()
            .map(|s| {
                let m = s.outcomes.matchups.as_ref().unwrap();
                (0..N)
                    .flat_map(|i| (i + 1..N).map(move |j| (2. * m[i][j]) as u8))
                    .collect::<Vec<_>>()
            })
            .collect();
        json!({"seed_half_points_upper_triangle":seed_points,"duels":self.scores.len()/2,"matrix_pct":matrix,"points_pct":rates,
            "plans":(0..N).map(|i|interval(samples.iter().map(|s|s.outcomes.robin[i]))).collect::<Vec<_>>(),
            "spread_pp":spread,"ahead_in_every_matchup":dominates,
            "ok":dominates.is_empty() && spread<=20. && rates.iter().all(|r|(40.0..=60.0).contains(r)),
            "score_p50_p95_max":tails(&mut self.scores),"peak_score_seed_plans":self.peak,
            "iv_seen_seeds":self.seen,"iv_kept_boards":self.kept})
    }
}

// Rerun legal shops, including replacement buys and all downstream effects.
// Keep the Champion and blind placement stream fixed. The early scouting
// rule uses only the visible Champion's route, never its actual result.
#[derive(Default)]
struct Probe {
    eligible: usize,
    better: usize,
    worse: usize,
    gains: Vec<f64>,
    example: Option<Value>,
}
impl Probe {
    fn add(&mut self, seed: u64, policy: Policy, base: f64, alternative: f64) {
        self.eligible += 1;
        self.better += usize::from(alternative > base);
        self.worse += usize::from(alternative < base);
        *self.gains.last_mut().unwrap() += alternative - base;
        if alternative > base && self.example.is_none() {
            self.example = Some(json!([seed, format!("{policy:?}"), base, alternative]));
        }
    }
    fn report(&self, plans: usize) -> Value {
        json!({"eligible":self.eligible,"better":self.better,"worse":self.worse,
            "example_seed_plan_before_after":self.example,
            "all_runs_lift":interval(self.gains.iter().map(|p|p/plans as f64))})
    }
}
#[derive(Default)]
struct Probes {
    no_ember: Probe,
    no_wildfire: Probe,
    pass_eclipse: Probe,
    scout_pass: Probe,
}
impl Probes {
    fn add(&mut self, sample: &Sample, players: &[[PilotRound; 8]; N], plan: Plan) {
        let seed = sample.seed;
        let champ = sample.rivals[7];
        let mut visited = HashSet::new();
        let repeats = duel([champ, EMPTY], 8)
            .ticks
            .iter()
            .filter_map(|t| t.actors[0])
            .filter(|i| !visited.insert(*i))
            .count();
        let pass = repeats >= 2;
        self.scout_pass.gains.push(0.);
        for (id, probe) in [
            (Ember, &mut self.no_ember),
            (Wildfire, &mut self.no_wildfire),
            (Eclipse, &mut self.pass_eclipse),
        ] {
            probe.gains.push(0.);
            for (i, p) in players.iter().enumerate() {
                let policy = POLICIES[i];
                if id != Eclipse && policy != Policy::Pivot {
                    continue;
                }
                let bought = p.iter().enumerate().any(|(r, t)| {
                    (id != Eclipse || r == 6)
                        && t.commands
                            .iter()
                            .any(|cmd| matches!(cmd,Buy{slot,..} if sample.offers[r][*slot]==id))
                });
                if !bought {
                    continue;
                }
                let alt = play(
                    seed,
                    policy,
                    Plan {
                        pass: Some(id),
                        ..plan
                    },
                    &mut Actions::default(),
                );
                let b = prepare(&alt[7].pre_end, EMPTY, seed as u32 * 3109 + i as u32);
                let before = sample.outcomes.blind[i];
                let after = points(checked(b, champ, 8).end());
                probe.add(seed, policy, before, after);
                if id == Eclipse && pass {
                    self.scout_pass.add(seed, policy, before, after);
                }
            }
        }
    }
    fn report(&self) -> Value {
        json!({"pivot_decline_ember":self.no_ember.report(1),"pivot_decline_wildfire":self.no_wildfire.report(1),
            "pass_eclipse_r7":self.pass_eclipse.report(N),"pass_eclipse_r7_if_champion_repeats_twice":self.scout_pass.report(N)})
    }
}

fn openings(samples: &[Sample]) -> Value {
    let rows: Vec<_> = samples
        .iter()
        .take(100)
        .map(|s| opening(s.seed, s.rivals[0]))
        .collect();
    let forced: Vec<_> = rows.iter().filter(|v| v["forced"] == true).collect();
    let danger: Vec<_> = rows
        .iter()
        .filter(|v| DANGER.contains(&v["seed"].as_u64().unwrap()))
        .collect();
    let mixed = rows
        .iter()
        .filter(|v| v["wdl"][0] != 0 && v["wdl"][2] != 0)
        .count();
    let summary: Vec<_> = rows.iter().map(|v| json!([v["seed"], v["wdl"]])).collect();
    let routes: Vec<_> = rows
        .iter()
        .zip(samples)
        .map(|(v, s)| {
            json!({
                "seed":s.seed,"offers":s.offers[0],"rival":v["rival"],"straight":v["straight"],
                "pilot_points":s.outcomes.games.map(|g|g[0])
            })
        })
        .collect();
    json!({"routes":routes,"forced":forced,"forced_ok":forced.len()<=5,"danger":danger,"mixed":mixed,"seed_wdl":summary})
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Original,
    Second,
    Third,
    Fourth,
}

impl Block {
    fn starts(self, holdout: bool) -> (u64, u64) {
        match (self, holdout) {
            (Self::Original, false) => (81001, 50001),
            (Self::Original, true) => (91001, 100001),
            (Self::Second, false) => (210001, 220001),
            (Self::Second, true) => (310001, 320001),
            (Self::Fourth, false) => (610001, 620001),
            (Self::Fourth, true) => (710001, 720001),
            (Self::Third, false) => (410001, 420001),
            (Self::Third, true) => (510001, 520001),
        }
    }
}

#[test]
fn all_round_ranges_are_disjoint() {
    // Check bounds only. Do not generate any validation offers here.
    assert_eq!(Block::Third.starts(false), (410001, 420001));
    assert_eq!(Block::Third.starts(true), (510001, 520001));
    assert_eq!(Block::Fourth.starts(false), (610001, 620001));
    assert_eq!(Block::Fourth.starts(true), (710001, 720001));
    let mut ranges = Vec::new();
    for block in [Block::Original, Block::Second, Block::Third, Block::Fourth] {
        for holdout in [false, true] {
            let (games, shops) = block.starts(holdout);
            ranges.extend([games..games + 600, shops..shops + 20000]);
        }
    }
    ranges.sort_by_key(|r| r.start);
    assert!(ranges.windows(2).all(|w| w[0].end <= w[1].start));
}

const HELP: &str =
    "chain_sim [--save FILE | --against FILE] [--trial] [--mana] [--fresh | --round-three | --round-four] [--holdout]
chain_sim --fresh --experiment rampart|shield|opening|combined --against FILE
chain_sim --round-three --experiment reserve|balance --against FILE
chain_sim --round-four --experiment growth|bank|guard|follow|breach|kindle|pierce|sapling|siege|tinder|sprout|shatter|forge|temper|rooted|direct --against FILE
chain_sim --opening SEED [--trial] [--mana] [--experiment NAME]
chain_sim --trace SEED POLICY [--trial] [--mana] [--experiment NAME]
Default uses the live pilots. --reference selects the pre-Shatter pilots.
--fresh, --round-three and --round-four start with their frozen reference.
Default: development 81001..81600, opening shops 50001..70000.
1. Run --trial --save FILE for the frozen rescue baseline. Keep that JSON outside the repo.
2. Run --against FILE for production, or add --trial --mana to try
   Spell securing Well and declining unsupported spenders in this binary.
Fixed boards are diagnostic only. Regenerated draws determine acceptance.
Use --fresh --save FILE as the reference for --fresh --experiment NAME --against FILE.
--fresh selects round two: 210001..210600, opening shops 220001..240000.
--round-three selects 410001..410600, opening shops 420001..440000.
--round-four selects 610001..610600, opening shops 620001..640000.
--holdout switches BOTH samples to validation. Only after candidate freeze.
With --fresh that means 310001..310600 and 320001..340000.
With --round-three that means 510001..510600 and 520001..540000.
With --round-four that means 710001..710600 and 720001..740000.
All reports are JSON. Arrays use policies in the printed order, W/D/L,
and rounds 1..8. Intervals cluster by seed. Round 8 uses standard pilot
moves, Champion arms each add 18 attempts before shop-end effects.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (mut trial, mut mana, mut holdout) = (false, false, false);
    let mut reference = false;
    let mut experiment = None;
    let mut block = Block::Original;
    let (mut save, mut against, mut one) = (None, None, None);
    let mut trace = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--save" => save = Some(args.next().ok_or(HELP)?),
            "--against" => against = Some(args.next().ok_or(HELP)?),
            "--opening" => one = Some(args.next().ok_or(HELP)?.parse::<u64>()?),
            "--trace" => {
                let seed = args.next().ok_or(HELP)?.parse::<u64>()?;
                let name = args.next().ok_or(HELP)?;
                let policy = POLICIES
                    .into_iter()
                    .find(|p| format!("{p:?}") == name)
                    .ok_or(HELP)?;
                trace = Some((seed, policy));
            }
            "--reference" => reference = true,
            "--trial" => trial = true,
            "--mana" => mana = true,
            "--experiment" if experiment.is_none() => {
                let name = args.next().ok_or(HELP)?;
                experiment = Some(
                    Experiment::deserialize(serde::de::value::StrDeserializer::<
                        serde::de::value::Error,
                    >::new(&name))
                    .map_err(|_| HELP)?,
                );
            }
            "--fresh" if block == Block::Original => block = Block::Second,
            "--round-four" if block == Block::Original => block = Block::Fourth,
            "--round-three" if block == Block::Original => block = Block::Third,
            "--holdout" => holdout = true,
            "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(HELP.into()),
        }
    }
    if matches!(block, Block::Third | Block::Fourth) && (trial || mana) {
        return Err(HELP.into());
    }
    if save.is_some() && (against.is_some() || mana) {
        return Err(HELP.into());
    }
    if let Some(e) = experiment
        && (mana
            || trial
            || save.is_some()
            || (one.is_none() && trace.is_none() && (block != e.block() || against.is_none())))
    {
        return Err(HELP.into());
    }
    if reference && (experiment.is_some() || trial || mana || block != Block::Original) {
        return Err(HELP.into());
    }
    let plan = Plan {
        production: !reference
            && block == Block::Original
            && !trial
            && !mana
            && experiment.is_none(),
        experiment,
        trial,
        mana,
        pass: None,
    };
    if let Some((seed, policy)) = trace {
        if block != Block::Original
            || holdout
            || save.is_some()
            || against.is_some()
            || one.is_some()
        {
            return Err(HELP.into());
        }
        let turns = play(seed, policy, plan, &mut Actions::default());
        let pool = rivals(plan);
        let rounds: Vec<_> = turns
            .iter()
            .enumerate()
            .map(|(r, t)| {
                let round = r as u8 + 1;
                let rival = pool[ghost_index(seed, round)][r];
                let end = checked(t.board, rival, round).end();
                json!({"round":round,"offers":offers(seed,round),"commands":t.commands,
                "player":layout(t.board),"rival":layout(rival),"score":end.map(|s|s.score)})
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&rounds)?);
        return Ok(());
    }
    if let Some(seed) = one {
        if block != Block::Original || holdout || save.is_some() || against.is_some() {
            return Err(HELP.into());
        }
        let b = if !plan.production {
            rivals(plan)[ghost_index(seed, 1)][0]
        } else {
            opponent(seed, 1)
        };
        println!("{}", opening(seed, b));
        return Ok(());
    }
    let (first, shops) = block.starts(holdout);
    let baseline: Option<Vec<Sample>> = against
        .map(|path| -> Result<_, Box<dyn std::error::Error>> {
            Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?)
        })
        .transpose()?;
    if let Some(base) = &baseline
        && (base.len() != 600 || base[0].seed != first)
    {
        return Err("baseline must be from the same seed block".into());
    }
    let pool = rivals(plan);
    let mut live = Campaign::default();
    let mut fixed = Campaign::default();
    let mut robin = Robin::default();
    let mut actions = Actions::default();
    let mut probes = Probes::default();
    let mut changed_draws = [0usize; 8];
    for seed in first..first + 600 {
        let players = POLICIES.map(|p| play(seed, p, plan, &mut actions));
        let draws = std::array::from_fn(|r| ghost_index(seed, r as u8 + 1));
        let sample = Sample {
            seed,
            draws,
            offers: std::array::from_fn(|r| offers(seed, r as u8 + 1)),
            rivals: std::array::from_fn(|r| pool[draws[r]][r]),
            outcomes: robin.add(seed, &players),
        };
        if let Some(base) = &baseline {
            let old = &base[(seed - first) as usize];
            assert_eq!(
                (seed, draws, sample.offers),
                (old.seed, old.draws, old.offers),
                "unmatched baseline"
            );
            for (r, n) in changed_draws.iter_mut().enumerate() {
                *n += usize::from(sample.rivals[r] != old.rivals[r]);
            }
            fixed.add(
                Sample {
                    rivals: old.rivals,
                    ..sample.clone()
                },
                &players,
            );
        }
        live.add(sample, &players);
        probes.add(live.samples.last().unwrap(), &players, plan);
    }
    let missing: Vec<_> = roster()
        .iter()
        .filter(|c| !actions.bought.contains_key(c.name))
        .map(|c| c.name)
        .collect();
    let mut report = json!({"first":first,"seeds":600,"trial":trial,"mana":mana,"policies":POLICIES.map(|p|format!("{p:?}")),
        "shops":guarantees(shops),"openings":openings(&live.samples),"regenerated":live.report(),
        "robin":robin.report(&live.samples),"actions":actions,"unbought":missing,"shopping":probes.report()});
    if let Some(e) = experiment {
        report["experiment"] = json!(e);
    }
    if let Some(base) = baseline {
        report["fixed"] = fixed.report();
        report["paired"] = json!({"changed_draws":changed_draws,"player_only":compare(&fixed.samples,&base),
            "opponent_change":compare(&live.samples,&fixed.samples),"combined":compare(&live.samples,&base)});
    }
    if let Some(path) = save {
        let mut writer = BufWriter::new(File::create_new(path)?);
        serde_json::to_writer(&mut writer, &live.samples)?;
        std::io::Write::flush(&mut writer)?;
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

//! Rescue policies from balance/pool/trial.mjs. Keep stable ties, floating
//! point operation order and the draw stream for reproducible comparisons.
use super::*;
use Command::*;
use Id::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Policy {
    Furnace,
    Spell,
    Rampart,
    Trail,
    Garden,
    Rally,
    Space,
    Engine,
    Pressure,
    Pivot,
    /// Retained for frozen JS parity and the simulator's --trial comparison.
    TrialPivot,
}
use Policy::*;
pub const POLICIES: [Policy; 10] = [
    Furnace, Spell, Rampart, Trail, Garden, Rally, Space, Engine, Pressure, Pivot,
];

fn target(id: Id) -> bool {
    matches!(
        id,
        Wildfire
            | Ember
            | Spark
            | Breaker
            | Thief
            | Banner
            | Vine
            | Guardian
            | Hollow
            | Finale
            | Scout
            | Bolt
            | Discharge
    )
}
fn sink(c: Card) -> bool {
    c.lines().any(target)
}
fn count(b: &Board) -> usize {
    b.iter().flatten().count()
}

impl Policy {
    pub fn trial(self) -> Self {
        if self == Pivot { TrialPivot } else { self }
    }

    fn wants(self, r: u8) -> [Id; 8] {
        match self {
            Furnace => [
                Dynamo, Discharge, Capacitor, Echo, Overheat, Nova, Flint, Tribute,
            ],
            Spell => [Bolt, Scout, Well, Thief, Storm, Overdrive, Weaver, Pact],
            Rampart => [
                Monument, Guardian, Barrier, Reckless, Pact, Scout, Breaker, SunMirror,
            ],
            Trail => [Wildfire, Vine, Finale, Fork, Bridge, Roots, Axis, Spark],
            Garden if r > 4 => [
                Hollow, Ember, Squire, Alchemist, Breaker, Blacksmith, Spark, Teacher,
            ],
            Garden => [
                Seed, Orchard, Ember, Squire, Alchemist, Parasite, Teacher, Investor,
            ],
            Rally => [
                Banner, Vine, Blacksmith, Squire, Equalizer, Ember, Eclipse, Abundance,
            ],
            Space => [
                Hollow, Oak, Reckless, Breaker, Ember, Bridge, Blacksmith, Shunt,
            ],
            Engine => [
                Well, Discharge, Barrier, Weaver, Reckless, Pact, Shunt, Monument,
            ],
            Pressure => [Spark, Breaker, Curse, Thief, Ember, Finale, Scout, Flint],
            TrialPivot => [
                Ember, Spark, Seed, Blacksmith, Banner, Wildfire, Breaker, Squire,
            ],
            // Prioritize breaking Shield and improving a flexible scorer over
            // buying both repeating damage lines regardless of the route.
            Pivot => [
                Breaker, Ember, Spark, Seed, Blacksmith, Banner, Sculptor, Squire,
            ],
        }
    }
    fn value(self, n: Id, b: &Board, r: u8) -> f64 {
        let has = |id| b.iter().flatten().any(|c| c.has(id));
        let mut x = self
            .wants(r)
            .iter()
            .position(|&id| id == n)
            .map_or(0., |rank| 10. - rank as f64 * 0.55);
        if matches!(n, Spark | Ember | Flint | Scout | Breaker | Thief) {
            x += 3.;
        }
        if matches!(n, Banner | Wildfire | Guardian | Vine | Hollow) {
            x += 2.;
        }
        if matches!(n, Seed | Blacksmith | Teacher | Orchard | Investor) {
            x += if r <= 4 { 3. } else { -2. };
        }
        if has(n) {
            if matches!(n, Axis | Pact | Echo | Overheat | SunMirror | Tribute) {
                return -99.;
            }
            x -= 5.;
        }
        x += match n {
            Well | Scout if [Overdrive, Barrier, Bolt, Storm].into_iter().any(has) => 4.,
            Flint | Dynamo if has(Discharge) || has(Nova) => 5.,
            Axis if has(Bridge) || has(Wildfire) || has(Finale) => 6.,
            Tribute if has(Discharge) || has(Nova) => 6.,
            Eclipse if has(Ember) || has(Vine) || has(Banner) => 5.,
            Discharge
                if !has(n)
                    && [Dynamo, Flint, Weaver, Tribute, SunMirror]
                        .into_iter()
                        .any(has) =>
            {
                7.
            }
            Reckless if [Guardian, Monument, Barrier, Oak].into_iter().any(has) => 5.,
            Bolt if has(Scout) || has(Well) => 4.,
            Hollow if self == Space && !has(Hollow) => 3.,
            _ => 0.,
        };
        if self == Garden && target(n) && !b.iter().flatten().copied().any(sink) {
            x += 8.;
        }
        if n == Alchemist && has(Orchard) {
            x += 6.;
        }
        if n == Storm && has(Pact) {
            x += 5.;
        }
        if self == Engine {
            if n == Barrier && !has(Well) && !has(Pact) {
                x -= 7.;
            }
            if matches!(n, Discharge | Weaver) && r < 3 && !has(Dynamo) && !has(Flint) {
                x -= 7.;
            }
            if matches!(n, Weaver | Pact) && has(Barrier) {
                x += 10.;
            }
            if n == Reckless && !has(Discharge) {
                x += 4.;
            }
        }
        if self == Trail && n == Sculptor && has(Wildfire) {
            x += 4.;
        }
        x
    }
}

fn best_pair(b: &Board, force: bool) -> Option<Command> {
    let mut best = if force { f64::NEG_INFINITY } else { 2.9 };
    let mut pair = None;
    for (receiver, a) in b.iter().enumerate() {
        let Some(a) = a.filter(|c| c.donor.is_none()) else {
            continue;
        };
        for (donor, z) in b.iter().enumerate() {
            let Some(z) = z.filter(|c| c.donor.is_none()) else {
                continue;
            };
            if receiver == donor {
                continue;
            }
            let score = 2 * u32::from(target(a.id))
                + 2 * u32::from(matches!(
                    z.id,
                    Seed | Squire | Investor | Teacher | Sculptor
                ))
                + 2 * u32::from(a.id == z.id)
                + u32::from(target(z.id));
            let score = f64::from(score)
                - f64::from(a.value.abs_diff(z.value)) * 0.6
                - f64::from(a.id == Teacher || z.id == Teacher);
            if score > best {
                best = score;
                pair = Some(Infuse { receiver, donor });
            }
        }
    }
    pair
}
const ANCHOR: [usize; 12] = [4, 5, 3, 7, 11, 6, 10, 2, 1, 0, 9, 8];
const ARROWS: [usize; 12] = [2, 3, 3, 2, 1, 1, 0, 3, 0, 3, 0, 3];

fn shield_credit(t: &Timeline) -> f64 {
    0.32 * f64::from(t.end()[0].shield)
}

fn merit(board: Board, enemy: Board, round: u8, credit: fn(&Timeline) -> f64) -> f64 {
    let t = duel([board, enemy], round);
    let [s, o] = t.end();
    let visits = t.ticks.iter().filter(|t| t.actors[0].is_some()).count();
    let mut x = f64::from(s.score) - f64::from(o.score) + credit(&t) + 0.08 * visits as f64;
    for (i, c) in board.iter().enumerate() {
        let Some(c) = c else { continue };
        if c.has(Blacksmith) && i < 8 && board[i + 4].is_some_and(sink) {
            x += 2.;
        }
        if c.has(Orchard) && i < 8 && board[i + 4].is_none() {
            x += 1.2;
        }
        if c.has(Alchemist)
            && i >= 8
            && board[i - 8].is_some_and(|c| c.has(Orchard))
            && board[i - 4].is_none()
        {
            x += 4.;
        }
        if c.has(Parasite) && i >= 4 && board[i - 4].is_some_and(|c| c.has(Seed)) {
            x += 2.;
        }
    }
    x
}

/// Trial rearrangement, also used for paired blind and scouted searches on
/// the same pre-end shop. Only accepted moves enter the command stream.
pub fn arrange(b: Board, enemy: Board, round: u8, seed: u32, steps: usize) -> Vec<Command> {
    arrange_with_credit(b, enemy, round, seed, steps, shield_credit)
}

fn arrange_with_credit(
    mut b: Board,
    enemy: Board,
    round: u8,
    mut seed: u32,
    steps: usize,
    credit: fn(&Timeline) -> f64,
) -> Vec<Command> {
    let mut draw = |length: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(seed) * length as u64) >> 32) as usize
    };
    let mut best = merit(b, enemy, round, credit);
    let mut moves = vec![];
    let mut entries = ENTRIES.iter().take(entry_count(round));
    for _ in 0..steps {
        let Some(i) = ANCHOR
            .into_iter()
            .filter(|&i| b[i].is_some())
            .nth(draw(count(&b)))
        else {
            break;
        };
        let t = entries.next().map_or_else(|| draw(12), |entry| entry.0);
        if t == i {
            continue;
        }
        b.swap(i, t);
        let x = merit(b, enemy, round, credit);
        if x >= best {
            best = x;
            moves.push(Move(i, t));
        } else {
            b.swap(i, t);
        }
    }
    moves
}

struct Turn {
    shop: Shop,
    commands: Vec<Command>,
}
impl Turn {
    fn play(&mut self, cmd: Command) {
        self.shop = self.shop.changed(cmd).expect("pilot made an illegal move");
        self.commands.push(cmd);
    }
    fn fuse(&mut self, force: bool) {
        if self.shop.infuse
            && let Some(cmd) = best_pair(&self.shop.board, force)
        {
            self.play(cmd);
        }
    }
    fn buy(&mut self, policy: Policy, round: u8, priority: impl Fn(Id, &Board) -> f64) {
        loop {
            let value = |n, b: &Board| policy.value(n, b, round);
            let mut choice = None;
            let mut best = 0.;
            for (slot, id) in self.shop.offers.iter().enumerate() {
                let Some(id) = id.filter(|id| id.price() <= self.shop.gold) else {
                    continue;
                };
                let x = value(id, &self.shop.board) + priority(id, &self.shop.board);
                if x > best || (choice.is_none() && x == best) {
                    best = x;
                    choice = Some((slot, id));
                }
            }
            let Some((slot, n)) = choice else { break };
            let crowded = |b: &Board| policy == Space && count(b) >= 8;
            if crowded(&self.shop.board) {
                self.fuse(true);
            }
            if crowded(&self.shop.board) && value(n, &self.shop.board) < 6. {
                break;
            }
            if !self.shop.board.contains(&None) {
                self.fuse(true);
            }
            let b = &self.shop.board;
            if !b.contains(&None) || crowded(b) {
                let (i, worth) = b
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| {
                        let c = (*c)?;
                        Some((
                            i,
                            c.lines().map(|id| value(id, b)).sum::<f64>() + f64::from(c.value),
                        ))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                if worth >= value(n, b) {
                    break;
                }
                self.play(Sell(i));
            }
            let at = ANCHOR
                .into_iter()
                .find(|&i| self.shop.board[i].is_none())
                .unwrap();
            self.play(Buy {
                slot,
                at,
                dir: Direction::ALL[ARROWS[at]],
            });
        }
    }
    fn garden(&mut self) {
        let b = &self.shop.board;
        let teacher = b
            .iter()
            .position(|c| c.is_some_and(|c| c.id == Teacher && c.donor.is_none()));
        let target = b[..8].iter().position(|c| c.is_some_and(sink));
        if let (Some(t), Some(i)) = (teacher, target) {
            if t != i + 4 {
                self.play(Move(t, i + 4));
            }
            self.play(Sell(i + 4));
        }
    }
}

#[derive(Clone, Debug)]
pub struct PilotRound {
    pub commands: Vec<Command>,
    pub pre_end: Shop,
    /// Permanent board after Blacksmith, before battle effects and Seed growth.
    pub board: Board,
}
// Frozen round-four pilot. Score only the practice fight against an empty
// board, including potential Shield removal even when there is none to strip.
fn placement_credit(policy: Policy, round: u8) -> Option<fn(&Timeline) -> f64> {
    if round < 3 {
        return None;
    }
    match policy {
        Rampart | Engine | Space => Some(|t| {
            let s = t.end()[0];
            f64::from(s.shield.min(s.score)) + 0.32 * f64::from(s.shield.saturating_sub(s.score))
        }),
        Pressure => Some(|t| {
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
            shield_credit(t) + f64::from(removal)
        }),
        _ => None,
    }
}

fn purchase_priority(policy: Policy, round: u8, id: Id, board: &Board) -> f64 {
    let has = |id| board.iter().flatten().any(|c| c.has(id));
    // Invest after securing a hit. Some plans save the second 3g for
    // shop two if no investment is available. Spell keeps its Mana pair.
    if round == 1 && [Spark, Ember, Scout].into_iter().any(has) {
        if !matches!(policy, Rampart | Space) && matches!(id, Seed | Blacksmith | Orchard) {
            return 15.;
        }
        if matches!(policy, Garden | Pivot | Pressure)
            || policy == Spell && !has(Scout) && matches!(id, Ember | Spark | Flint)
        {
            return -100.;
        }
    }
    if policy == Pressure && id == Breaker {
        return if has(Breaker) { 6. } else { 1. };
    }
    if policy == Pivot && id == Wildfire && !has(Wildfire) {
        if round > 1 && has(Ember) {
            return 11.;
        }
        if has(Breaker) && count(board) >= 4 {
            return 9.;
        }
    }
    0.
}

pub fn pilot_turn(shop: &Shop, seed: u64, policy: Policy, round: u8) -> PilotRound {
    pilot_turn_with_preferences(
        shop,
        seed,
        policy,
        round,
        placement_credit(policy, round),
        |id, b| purchase_priority(policy, round, id, b),
    )
}

/// Simulator preferences affect only our own purchases and blind placements.
/// Keep the same ten attempts, draw stream, legal actions and battle scoring.
pub fn pilot_turn_with_preferences(
    shop: &Shop,
    seed: u64,
    policy: Policy,
    round: u8,
    credit: Option<fn(&Timeline) -> f64>,
    priority: impl Fn(Id, &Board) -> f64,
) -> PilotRound {
    let mut turn = Turn {
        shop: shop.clone(),
        commands: vec![],
    };
    turn.buy(policy, round, priority);
    if policy == Garden {
        turn.garden();
    }
    if count(&turn.shop.board) >= 4 {
        turn.fuse(false);
    }
    let rng = (seed as u32).wrapping_mul(1099).wrapping_add(round.into());
    for cmd in arrange_with_credit(
        turn.shop.board,
        [None; 12],
        round,
        rng,
        10,
        credit.unwrap_or(shield_credit),
    ) {
        turn.play(cmd);
    }
    PilotRound {
        board: turn.shop.fight_board().unwrap(),
        commands: turn.commands,
        pre_end: turn.shop,
    }
}

#[derive(Clone, Debug)]
pub struct History {
    pub seed: u64,
    pub policy: Policy,
    pub rounds: [PilotRound; 8],
}
pub fn pilot_history(seed: u64, policy: Policy) -> History {
    history_with(seed, policy, pilot_turn)
}

fn history_with(
    seed: u64,
    policy: Policy,
    turn_for: impl Fn(&Shop, u64, Policy, u8) -> PilotRound,
) -> History {
    let mut shop = Shop::first(seed);
    let rounds = std::array::from_fn(|i| {
        let round = i as u8 + 1;
        let turn = turn_for(&shop, seed, policy, round);
        if round < 8 {
            shop = turn.pre_end.clone();
            shop.board = after_battle(turn.board).unwrap();
            shop = shop.next(seed, round + 1).unwrap();
        }
        turn
    });
    History {
        seed,
        policy,
        rounds,
    }
}

#[cfg(test)]
pub(super) fn trial_history(seed: u64, policy: Policy) -> History {
    history_with(seed, policy.trial(), |shop, seed, p, r| {
        pilot_turn_with_preferences(shop, seed, p, r, None, |_, _| 0.)
    })
}

//! Choice code receives only public state and opponents from the practice population.
use Ability::*;
use Action::*;
use Trigger::*;
use arena_alchemy::{
    Ability, Action, Affinity, BENCH, Content, Log, Offer, Place, Target, Trigger, Unit, Winner,
    can_fuse, fight, fuse, sell_and_recruit, stack,
};

pub const NAMES: &[&str] = &[
    "simple",
    "careful",
    "rollout",
    "fortress",
    "berserk",
    "grove",
    "plague",
    "gunline",
    "sacrifice",
    "lifeblood",
    "opening",
    "loop",
    "death",
    "strike_shield",
    "summons",
    "feed",
    "steal",
    "rob_siphon",
    "siphon_rob",
    "siphon_cleanse",
    "revive",
    "stats",
    "giant",
    "no_fuse",
    "no_stack",
    // Exploratory follow-up only, excluded from the frozen 25-policy schedule.
    "death_trigger",
    "death_support",
    "roll_first",
    // Second playtest stress policy. Preserve the order of the v2 schedule.
    "ally_death",
];

pub struct Visible<'a> {
    pub floor: usize,
    pub gold: u32,
    pub team: &'a [Unit],
    pub bench: &'a [Option<Unit>],
    pub offers: &'a [Option<Offer>],
}

pub struct Shopper<'a> {
    pub c: &'a Content,
    pub policy: &'a str,
    pub practice: Vec<(&'a [Unit], u32)>,
    pub rolls: u32,
}

// Explicit commitments apply to both buying and deciding which trigger to keep.
// They never refer to a roster, hero name or generator ranking.
fn priority(policy: &str, t: Trigger, a: Ability) -> i32 {
    let (main, support) = match policy {
        "fortress" => (a == Shield, t == Ashield),
        "berserk" => (a == Strength, t == Apower || a == Grow),
        "grove" => (a == Treant, t == Asummon || a == Thorns),
        "plague" => (a == Plague, t == Asummon),
        "gunline" => (
            matches!(a, Shot | Split | Ricochet),
            t == Dealt || a == Expose,
        ),
        "sacrifice" => (a == Bone, a == Reanimate || t == Adeath),
        "lifeblood" => (a == Vitality, t == Ahp || a == Grow),
        "opening" => (t == Start, matches!(a, Shot | Ricochet | Split | Bomb)),
        "loop" => (
            matches!(t, Ashield | Apower | Ahp | Asummon),
            matches!(a, Shield | Strength | Grow | Vitality | Treant),
        ),
        "death" => (t == Edeath, matches!(a, Bomb | Plague | Bone)),
        "ally_death" => (t == Adeath, matches!(a, Treant | Plague | Reanimate | Bone)),
        "death_trigger" => (t == Edeath, false),
        "death_support" => (false, matches!(a, Bomb | Plague | Bone)),
        "roll_first" => (false, false),
        "strike_shield" => (a == Shield, t == Strike),
        "summons" => (matches!(a, Treant | Reanimate | Plague), t == Asummon),
        "feed" => (matches!(a, Shield | Break), t == Eshield),
        "steal" => (matches!(a, Rob | Break), t == Eshield),
        "rob_siphon" | "siphon_rob" => (matches!(a, Rob | Siphon), a == Grow),
        "siphon_cleanse" => (matches!(a, Siphon | Cleanse), t == Ahp || a == Vitality),
        "revive" => (a == Reanimate, a == Bone || t == Adeath),
        _ => (false, false),
    };
    21 * i32::from(main) + 14 * i32::from(support)
}

fn feeds(c: &Content, a: Ability, t: Trigger) -> bool {
    // A summoned or returning body can later die anywhere on the team.
    // This is a shopping hint only, never evidence of a wake.
    if c.rules_version == 3 && t == Adeath && matches!(a, Treant | Reanimate | Plague) {
        return true;
    }
    matches!(
        (a, t),
        (Shield | Rob, Ashield)
            | (Strength | Grow | Rob, Apower)
            | (Vitality | Grow | Rob | Cleanse, Ahp)
            | (Treant | Reanimate | Plague, Asummon)
            | (Plague | Bomb | Expose | Siphon, Edebuff)
            | (Bone, Adeath)
            | (Shot | Split | Ricochet | Bone, Dealt)
    )
}

// Estimate only. The fight trace, never this affinity, establishes an actual effect.
fn target(c: &Content, unit: &Unit, node: usize) -> Target {
    let n = unit.nodes[node];
    if n.parent < 0 {
        return c.triggers[&unit.trigger].sides[&n.dir];
    }
    let parent = &unit.nodes[n.parent as usize];
    let side = c.abilities[&parent.ability].sides[&n.dir];
    if side != Target::Same {
        side
    } else if matches!(parent.ability, Treant | Reanimate) {
        Target::Ally
    } else {
        target(c, unit, n.parent as usize)
    }
}

fn hostile(t: Trigger, x: Target) -> bool {
    match x {
        Target::Source => matches!(t, Taken | Adeath | Esummon | Eshield | Ehp | Adebuff),
        Target::Same => matches!(t, Strike | Dealt | Esummon | Eshield | Ehp | Edebuff),
        _ => x.foe(),
    }
}

#[derive(Default)]
struct Candidates(Vec<(i32, Vec<Action>, Vec<Unit>)>);

impl Candidates {
    fn add(&mut self, shopper: &Shopper, score: i32, actions: Vec<Action>, team: &[Unit]) {
        let limit = if shopper.practice.is_empty() { 1 } else { 5 };
        let idx = self.0.partition_point(|(s, _, _)| *s >= score);
        if idx < limit {
            let team = if shopper.practice.is_empty() {
                vec![]
            } else {
                team.to_vec()
            };
            self.0.insert(idx, (score, actions, team));
            self.0.truncate(limit);
        }
    }

    fn best(self, shopper: &Shopper) -> Vec<Action> {
        if self.0.len() <= 1 || shopper.practice.is_empty() {
            return self
                .0
                .into_iter()
                .next()
                .map(|(_, a, _)| a)
                .unwrap_or_default();
        }
        let mut best = i32::MIN;
        let mut picked = vec![];
        for (prior, actions, team) in self.0 {
            let mut value = 0;
            for &(foe, seed) in &shopper.practice {
                for s in [seed & !1, seed | 1] {
                    let f = fight(shopper.c, &team, foe, s, Log::Result);
                    value += match f.winner {
                        Winner::A => 60,
                        Winner::B => -60,
                        _ => -30,
                    } + (f.survivors[0] as i32 - f.survivors[1] as i32) * 2;
                }
            }
            // Keep some prior for future turns, even against a small sample of practice teams.
            let score = prior + value / (2 * shopper.practice.len() as i32);
            if score > best {
                best = score;
                picked = actions;
            }
        }
        picked
    }
}

impl Shopper<'_> {
    fn unit(&self, u: &Unit, team: &[Unit], pos: usize) -> i32 {
        let body = 2 * u.p as i32 + u.hp as i32;
        if self.policy == "stats" {
            return body + i32::from(pos == 0) * u.hp as i32;
        }
        let t = u.trigger;
        let mut score = body;
        let mut ready = match t {
            Strike => {
                if pos == 0 {
                    10
                } else {
                    3
                }
            }
            Dealt => {
                if pos == 1 {
                    9
                } else if team.len() > 1 {
                    3
                } else {
                    0
                }
            }
            Taken => {
                if pos == 0 && u.hp > 4 {
                    7
                } else {
                    3
                }
            }
            Start => 6,
            Adeath if self.c.rules_version == 3 && team.iter().any(|v| v.id != u.id) => 6,
            Edeath | Adeath => {
                if team.len() > 1 && pos > 0 {
                    6
                } else {
                    1
                }
            }
            Esummon | Eshield | Ehp | Adebuff => 2,
            _ => 0,
        };
        for (j, other) in team.iter().enumerate() {
            if u.id == other.id || matches!(t, Dealt) && j.abs_diff(pos) != 1 {
                continue;
            }
            for (i, n) in other.nodes.iter().enumerate() {
                if feeds(self.c, n.ability, t) {
                    // The recipient must be close. Only a self gift has a known position.
                    let bonus = if t == Edebuff {
                        if hostile(other.trigger, target(self.c, other, i)) { 6 } else { 0 }
                    } else if matches!(t, Ashield | Apower) {
                        let dest = target(self.c, other, i);
                        if n.ability == Rob || dest == Target::Me {
                            if j.abs_diff(pos) == 1 { 6 } else { 0 }
                        } else if hostile(other.trigger, dest) {
                            0
                        } else {
                            2
                        }
                    } else {
                        6
                    };
                    ready = (ready + bonus).min(12);
                }
            }
        }
        for (i, n) in u.nodes.iter().enumerate() {
            let a = n.ability;
            let foe = hostile(t, target(self.c, u, i));
            let misdirected = match self.c.abilities[&a].likes {
                Affinity::Us => foe,
                Affinity::Foe => !foe,
                _ => false,
            };
            let mut effect = ready + (n.level as i32).min(18);
            if matches!(a, Rob | Break | Siphon | Cleanse) || a == Reanimate && t != Adeath {
                effect /= 2;
                if matches!(a, Break | Siphon)
                    && u.nodes.len() > 1
                    && !u.nodes.iter().any(|child| child.parent == i as i8)
                {
                    effect /= 2;
                }
            }
            if team.len() <= 1 && matches!(a, Reanimate | Bone) {
                effect = 0;
            }
            if n.parent >= 0 {
                let parent = u.nodes[n.parent as usize];
                effect += (parent.level as i32).min(8);
                if matches!(parent.ability, Break | Siphon | Bone) {
                    effect += 3;
                }
                if matches!(
                    (self.policy, parent.ability, a),
                    ("rob_siphon", Rob, Siphon) | ("siphon_rob", Siphon, Rob)
                ) && self.c.abilities[&parent.ability].sides[&n.dir] == Target::Same
                {
                    score += 40;
                }
            }
            if self.policy == "strike_shield" && t == Strike && a == Shield && !foe {
                score += 35;
            }
            score += priority(self.policy, t, a);
            score += if self.policy == "feed" && a == Shield && foe {
                effect + 12
            } else if self.policy == "siphon_cleanse" && a == Siphon && !foe {
                effect + 8
            } else if misdirected {
                -effect
            } else {
                effect
            };
        }
        score
    }

    fn board(&self, team: &[Unit]) -> i32 {
        team.iter()
            .enumerate()
            .map(|(i, u)| self.unit(u, team, i))
            .sum()
    }

    fn merge(&self, s: &Visible) -> Vec<Action> {
        let mut choices = Candidates::default();
        let giant = self.policy == "giant";
        let mut team = s.team.to_vec();
        let base = self.board(&team);
        for from in 1..team.len() {
            for into in 0..from {
                if giant && into != 0 {
                    continue;
                }
                let a = &s.team[into];
                let b = &s.team[from];
                let mut consider = |unit: Unit, actions| {
                    let old = std::mem::replace(&mut team[into], unit);
                    let donor = team.remove(from);
                    // Include the best visible replacement on a full board. The actual
                    // purchase remains a separate legal decision after sealing.
                    let fill = if self.c.rules_version == 3 && self.policy == "simple" {
                        s.bench.iter().flatten().next()
                    } else if s.team.len() == self.c.team_size && self.policy != "simple" {
                        s.bench.iter().flatten().next().or_else(|| {
                            s.offers
                                .iter()
                                .flatten()
                                .map(|o| &o.unit)
                                .max_by_key(|u| self.offer_score(u, &team))
                        })
                    } else {
                        None
                    };
                    if let Some(u) = fill {
                        team.push(u.clone());
                    }
                    let score = self.board(&team);
                    choices.add(self, score, actions, &team);
                    if fill.is_some() {
                        team.pop();
                    }
                    team.insert(from, donor);
                    team[into] = old;
                };
                if self.policy != "no_fuse" && can_fuse(self.c, a, b) {
                    for swap in [false, true] {
                        if swap && (a.trigger == b.trigger || self.policy == "simple") {
                            continue;
                        }
                        let trigger = if swap { b.trigger } else { a.trigger };
                        let merged = fuse(self.c, a, b, trigger).unwrap();
                        let mut actions = vec![Fuse { from, into }];
                        if swap {
                            actions.push(SwapTrigger);
                        }
                        actions.push(Seal);
                        consider(merged, actions);
                    }
                }
                if !matches!(self.policy, "no_stack" | "stats")
                    && b.nodes.len() == 1
                    && a.nodes.iter().any(|n| n.ability == b.nodes[0].ability)
                {
                    consider(stack(a, b).unwrap(), vec![Stack { from, into }]);
                }
            }
        }
        if !giant && self.policy != "simple" {
            choices.add(self, base - 8, vec![], &team);
        }
        choices.best(self)
    }

    fn offer_score(&self, u: &Unit, team: &[Unit]) -> i32 {
        let mut score = self.unit(u, team, team.len());
        for v in team {
            let linked = feeds(self.c, u.nodes[0].ability, v.trigger)
                || v.nodes.iter().any(|n| feeds(self.c, n.ability, u.trigger));
            if self.policy == "simple" && linked {
                return 1;
            }
            if linked && self.policy != "stats" {
                score += 4;
            }
        }
        if self.policy == "simple" { 0 } else { score }
    }

    // One irreversible decision at a time. Never simulate Reroll, or inspect a shop after it
    // until the real action has been paid for. A batch ends with Reroll or StartFight.
    pub fn next(&mut self, s: Visible) -> Vec<Action> {
        let c = self.c;
        let reset = c.rules_version == 3;
        let simple = self.policy == "simple";
        let giant = self.policy == "giant";
        let full = s.team.len() == c.team_size;
        let reserve = s.bench.iter().position(Option::is_some);
        let room = !full && (!giant || s.team.len() < 2);
        if !reset
            && room
            && let Some(i) = reserve
        {
            return vec![Reorder {
                from: BENCH + i,
                to: s.team.len(),
            }];
        }
        let replace = reserve.is_some() || s.gold >= c.cost && s.offers.iter().any(Option::is_some);
        if (replace && (full || !simple && s.team.len() >= 2) || giant && s.team.len() == 2)
            && !s.team.is_empty()
        {
            let merge = self.merge(&s);
            if !merge.is_empty() {
                return merge;
            }
        }

        let mut choices = Candidates::default();
        let mut freeze = None;
        let mut carry = None;
        let mut top = i32::MIN;
        let mut team = s.team.to_vec();
        for (offer, o) in s.offers.iter().enumerate() {
            let Some(o) = o else { continue };
            let u = &o.unit;
            let value = self.offer_score(u, s.team);
            if value > top {
                top = value;
                freeze = Some(offer);
            }
            let giant_donor = !giant
                || s.team.is_empty()
                || (s.team[0].nodes.len() < c.max_abilities
                    && s.floor < c.floors
                    && s.team[0].nodes.iter().all(|n| {
                        c.abilities[&n.ability].colour != c.abilities[&u.nodes[0].ability].colour
                    }));
            if reset && s.floor < c.floors {
                let upgrade = !matches!(self.policy, "stats" | "no_stack")
                    && s.team.iter().enumerate().any(|(i, v)| {
                        (!giant || i == 0)
                            && v.nodes.iter().any(|n| n.ability == u.nodes[0].ability)
                    });
                let wanted = priority(self.policy, u.trigger, u.nodes[0].ability) > 0;
                let useful = if simple {
                    value > 0
                } else {
                    value >= 18 || wanted
                };
                if upgrade || giant_donor && useful {
                    let rank = (wanted, upgrade, value);
                    if carry.is_none_or(|(best, _)| rank > best) {
                        carry = Some((rank, offer));
                    }
                }
            }
            if room && giant_donor && s.gold >= c.cost {
                team.push(u.clone());
                choices.add(
                    self,
                    value,
                    vec![Buy {
                        offer,
                        place: s.team.len(),
                    }],
                    &team,
                );
                team.pop();
            }
            if s.gold >= c.stack && !matches!(self.policy, "no_stack" | "stats") {
                for (into, v) in s.team.iter().enumerate() {
                    let node = u.nodes[0];
                    if giant && into != 0 || !v.nodes.iter().any(|n| n.ability == node.ability) {
                        continue;
                    }
                    team[into] = stack(v, u).unwrap();
                    let score = if simple {
                        0
                    } else {
                        self.board(&team) - self.board(s.team)
                            + 4
                            + node.level as i32 * v.nodes.len() as i32
                            + priority(self.policy, v.trigger, node.ability)
                    };
                    choices.add(self, score, vec![BuyAndStack { offer, into }], &team);
                    team[into] = v.clone();
                }
            }
        }
        let can_roll = !simple && self.rolls < 3 && s.gold >= c.reroll + c.stack;
        if can_roll
            && room
            && s.gold >= c.reroll + c.cost
            && (top < 12
                || top < 21 && !s.gold.is_multiple_of(c.cost) && self.rolls == 0
                || self.rolls == 0
                    && !matches!(
                        self.policy,
                        "careful" | "stats" | "giant" | "rollout" | "no_fuse" | "no_stack"
                    )
                    && s.offers.iter().flatten().all(|o| {
                        priority(self.policy, o.unit.trigger, o.unit.nodes[0].ability) == 0
                    }))
        {
            self.rolls += 1;
            return vec![Reroll];
        }
        let chosen = choices.best(self);
        if !chosen.is_empty() {
            return chosen;
        }

        if full
            && !simple
            && !giant
            && let Some(offer) = freeze
        {
            // Complete a bench stack or move a spare into the team. Only fielded units earn a battle.
            if let Some(i) = reserve {
                let spare = s.bench[i].as_ref().unwrap();
                if self.policy != "no_stack"
                    && self.policy != "stats"
                    && spare.nodes.len() == 1
                    && let Some(into) = s
                        .team
                        .iter()
                        .position(|u| u.nodes.iter().any(|n| n.ability == spare.nodes[0].ability))
                {
                    return vec![Stack {
                        from: BENCH + i,
                        into,
                    }];
                }
            }
            let weakest = s
                .team
                .iter()
                .enumerate()
                .filter(|(_, u)| u.nodes.len() == 1)
                .map(|(i, u)| (i, self.unit(u, s.team, i)))
                .min_by_key(|(_, q)| *q);
            if let Some((unit, weak)) = weakest
                && top > weak + 8
                && s.gold + c.sell >= c.cost
            {
                return sell_and_recruit(c, s.bench, unit, offer, unit);
            }
            if s.gold >= c.cost
                && s.floor < c.floors
                && top >= 18
                && let Some(i) = s.bench.iter().position(Option::is_none)
            {
                return vec![Buy {
                    offer,
                    place: BENCH + i,
                }];
            }
        }
        if !reset
            && can_roll
            && (full || s.gold >= c.reroll + c.cost || s.gold == c.stack + c.reroll)
        {
            self.rolls += 1;
            return vec![Reroll];
        }
        let mut finish = vec![];
        if reset {
            // Nothing worth buying on this row. Keep one useful offer through
            // paid rolls. Spare gold can still find a stack or next floor's buy.
            let frozen = s.offers.iter().flatten().any(|o| o.frozen);
            if !frozen && let Some((_, offer)) = carry {
                finish.push(Freeze { offer });
            }
            let price = if matches!(self.policy, "stats" | "no_stack") || s.team.is_empty() {
                c.cost
            } else {
                c.stack
            };
            let can_shop = s.gold >= c.reroll + price;
            let seek_freeze = s.floor < c.floors && !frozen && carry.is_none();
            if s.gold >= c.reroll && (can_shop || seek_freeze) {
                self.rolls += 1;
                finish.push(Reroll);
                return finish;
            }
        } else if !simple
            && s.floor < c.floors
            && top >= 18
            && let Some(offer) = freeze
            && !s.offers[offer].as_ref().unwrap().frozen
        {
            finish.push(Freeze { offer });
        }
        if !simple {
            self.arrange(s, &mut finish);
        }
        finish.push(StartFight);
        finish
    }

    fn arrange(&self, s: Visible, actions: &mut Vec<Action>) {
        let c = self.c;
        let mut team = s.team.to_vec();
        for _ in 0..2 {
            let start = team.clone();
            let mut wires = Candidates::default();
            let base = self.board(&team);
            wires.add(self, base, vec![], &team);
            for (unit, u) in start.iter().enumerate() {
                if self.policy == "stats" {
                    break;
                }
                for n in &u.nodes {
                    let key = n.key;
                    let bare = u.without(c, key).unwrap();
                    let open = bare.open(c).into_iter().map(|a| Place::Arrow {
                        from: a.from,
                        dir: a.dir,
                    });
                    let insert = bare.nodes.iter().map(|x| Place::Before(x.key));
                    for to in open.chain(insert) {
                        let next = u.move_ability(c, key, to).unwrap();
                        if &next == u {
                            continue;
                        }
                        team[unit] = next;
                        let score = self.board(&team);
                        wires.add(self, score, vec![MoveAbility { unit, key, to }], &team);
                    }
                }
                team[unit] = u.clone();
            }
            let wire = wires.best(self);
            if let [MoveAbility { unit, key, to }] = wire.as_slice() {
                team[*unit] = team[*unit].move_ability(c, *key, *to).unwrap();
            }
            if wire.is_empty() {
                break;
            }
            actions.extend(wire);
        }
        if self.policy == "giant" {
            return;
        }
        let mut positions = Candidates::default();
        positions.add(self, self.board(&team), vec![], &team);
        for from in 0..team.len() {
            for to in 0..team.len() {
                if from == to {
                    continue;
                }
                let unit = team.remove(from);
                team.insert(to, unit);
                positions.add(self, self.board(&team), vec![Reorder { from, to }], &team);
                let unit = team.remove(to);
                team.insert(from, unit);
            }
            for (i, u) in s.bench.iter().enumerate() {
                let Some(u) = u else {
                    continue;
                };
                if team.len() < c.team_size {
                    continue;
                }
                let old = std::mem::replace(&mut team[from], u.clone());
                positions.add(
                    self,
                    self.board(&team),
                    vec![Reorder {
                        from: BENCH + i,
                        to: from,
                    }],
                    &team,
                );
                team[from] = old;
            }
        }
        actions.extend(positions.best(self));
    }
}

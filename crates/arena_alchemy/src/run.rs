use crate::*;
use serde::{Deserialize, Serialize};
mod market;
/// Unit places from here on are the bench: `BENCH + slot`. Below it they are the team, from the front.
pub const BENCH: usize = 100;
fn is_zero(n: &u32) -> bool {
    *n == 0
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Buy { offer: usize, place: usize },
    BuyAndStack { offer: usize, into: usize },
    Fuse { from: usize, into: usize },
    Stack { from: usize, into: usize },
    Seal,
    Cancel,
    SwapTrigger,
    MoveAbility { unit: usize, key: u32, to: Place },
    Reorder { from: usize, to: usize },
    Sell { unit: usize },
    Reroll,
    Freeze { offer: usize },
    StartFight,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub unit: Unit,
    pub frozen: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fusion {
    pub unit: usize,
    pub other: Unit,
    pub moved: Vec<u32>,
    before: Box<Run>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub seed: u32,
    pub rng: Rng,
    pub floor: usize,
    pub gold: u32,
    pub lives: u32,
    pub wins: u32,
    pub losses: u32,
    /// Draws that cost no life. Earlier builds included ties in losses.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub draws: u32,
    /// Lives banked on the way up. A win spends one when a life is missing.
    pub spare: u32,
    pub team: Vec<Unit>,
    /// They wait: no fight, no damage, and no fight on their record either.
    #[serde(default)]
    pub bench: Vec<Option<Unit>>,
    pub offers: Vec<Option<Offer>>,
    pub opponent: Opponent,
    pub fusion: Option<Fusion>,
    pub over: bool,
    pub won: bool,
    next_id: u32,
}

impl Run {
    pub fn new(c: &Content, tower: &Tower, seed: u32) -> Self {
        let mut rng = Rng(seed);
        let opponent = tower.pick(1, &mut rng).clone();
        let mut run = Self {
            seed,
            rng,
            floor: 1,
            gold: c.income(1),
            lives: c.lives,
            wins: 0,
            losses: 0,
            draws: 0,
            spare: 0,
            team: vec![],
            bench: vec![None; c.bench],
            offers: vec![],
            opponent,
            fusion: None,
            over: false,
            won: false,
            next_id: 1,
        };
        run.roll(c, true);
        run
    }
    fn roll(&mut self, c: &Content, new_floor: bool) {
        let pool: Vec<_> = c
            .heroes
            .iter()
            .filter(|h| h.tier <= c.tier(self.floor))
            .collect();
        self.offers.resize(c.offer_count(self.floor), None);
        if let Some((colour, mode)) = c.law.probe.shelf {
            self.roll_filtered(c, &pool, new_floor, colour, mode);
            return;
        }
        if !matches!(c.law.probe.market, Market::Off | Market::Plain) {
            self.roll_experiment(c, &pool, new_floor);
            return;
        }
        for slot in &mut self.offers {
            if let Some(o) = slot
                && o.frozen
            {
                o.frozen = !new_floor;
                continue;
            }
            let hero = pool[self.rng.index(pool.len())];
            let id = self.next_id;
            self.next_id += 1;
            *slot = if c
                .law
                .probe
                .decline
                .is_some_and(|pair| pair.contains(&hero.ability))
            {
                None
            } else {
                Some(Offer {
                    unit: make(c, id, hero),
                    frozen: false,
                })
            };
        }
    }
    pub fn validate(&self, c: &Content) -> RulesResult<()> {
        validate_team(c, &self.team)?;
        if self.bench.len() > c.bench {
            return Err("too many bench slots".into());
        }
        if c.rules_version >= 3 {
            let waiting = self.bench.iter().take_while(|slot| slot.is_some()).count();
            if self.bench.len() != c.bench
                || waiting > 0 && self.team.len() != c.team_size
                || self.bench[waiting..].iter().any(Option::is_some)
            {
                return Err("the bench must be compact and only hold overflow".into());
            }
        }
        validate_team(c, &self.opponent.team)?;
        if self.floor == 0
            || self.lives > c.lives
            || self.gold > CAP
            || self.offers.len() != c.offer_count(self.floor)
            || self.draws > 0 && !c.keep_life_on_draw
            || self.wins as u64 + self.losses as u64 + self.draws as u64
                != self.floor as u64 - u64::from(!self.over)
            || self.lives as u64 + self.losses as u64 + self.spare as u64
                != c.lives as u64 + c.lives_banked(self.floor) as u64
            || self.won && !self.over
            || self.lives == 0 && !self.over
        {
            return Err("invalid run counters".into());
        }
        let mut keys: std::collections::BTreeSet<_> = self
            .team
            .iter()
            .flat_map(|u| u.nodes.iter().map(|n| n.key))
            .collect();
        for u in self.bench.iter().flatten() {
            u.validate(c)?;
            if (c.rules_version >= 3 && !u.nodes.iter().any(|n| n.key == u.id))
                || u.nodes.iter().any(|n| !keys.insert(n.key))
            {
                return Err("duplicate or missing key on the bench".into());
            }
        }
        for o in self.offers.iter().flatten() {
            o.unit.validate(c)?;
            if o.unit.nodes.len() != 1 || !keys.insert(o.unit.id) {
                return Err("invalid offer".into());
            }
        }
        if let Some(f) = &self.fusion {
            f.other.validate(c)?;
            if f.before.fusion.is_some() || self.member(f.unit)?.id != f.other.id {
                return Err("invalid open fusion".into());
            }
            f.before.validate(c)?;
        }
        Ok(())
    }
    /// Whoever stands at a place, in the team or on the bench.
    pub fn at(&self, i: usize) -> Option<&Unit> {
        match i.checked_sub(BENCH) {
            Some(slot) => self.bench.get(slot)?.as_ref(),
            None => self.team.get(i),
        }
    }
    /// Everybody who is yours, with their places.
    pub fn members(&self) -> impl Iterator<Item = (usize, &Unit)> {
        let bench = self.bench.iter().enumerate();
        self.team
            .iter()
            .enumerate()
            .chain(bench.filter_map(|(i, u)| Some((BENCH + i, u.as_ref()?))))
    }
    /// The first empty bench slot.
    pub fn bench_room(&self) -> Option<usize> {
        self.bench
            .iter()
            .position(Option::is_none)
            .map(|i| BENCH + i)
    }
    fn member(&self, i: usize) -> RulesResult<&Unit> {
        self.at(i).ok_or_else(|| format!("no unit at place {i}"))
    }
    fn put(&mut self, i: usize, u: Unit) {
        match i.checked_sub(BENCH) {
            Some(slot) => self.bench[slot] = Some(u),
            None => self.team[i] = u,
        }
    }
    fn lift(&mut self, i: usize) -> Unit {
        match i.checked_sub(BENCH) {
            Some(slot) => self.bench[slot].take().unwrap(),
            None => self.team.remove(i),
        }
    }
    /// A sale or merge removes one body. In the second playtest the bench is
    /// a queue, so the first waiting unit immediately joins the rear.
    fn remove_member(&mut self, c: &Content, i: usize) {
        self.lift(i);
        if c.rules_version < 3 {
            return;
        }
        if i >= BENCH {
            self.bench[i - BENCH..].rotate_left(1);
        } else if let Some(unit) = self.bench.first_mut().and_then(Option::take) {
            self.team.push(unit);
            self.bench.rotate_left(1);
        }
    }
    /// A free place where a unit can be set down. In the team those behind step back.
    fn free(&self, c: &Content, i: usize) -> bool {
        match i.checked_sub(BENCH) {
            Some(_) if c.rules_version >= 3 => {
                self.team.len() == c.team_size && self.bench_room() == Some(i)
            }
            Some(slot) => self.bench.get(slot).is_some_and(Option::is_none),
            None => i <= self.team.len() && self.team.len() < c.team_size,
        }
    }
    fn set_down(&mut self, i: usize, u: Unit) {
        match i.checked_sub(BENCH) {
            Some(slot) => self.bench[slot] = Some(u),
            None => self.team.insert(i, u),
        }
    }
    fn offer(&self, i: usize) -> RulesResult<&Unit> {
        self.offers
            .get(i)
            .and_then(|o| o.as_ref())
            .map(|o| &o.unit)
            .ok_or_else(|| format!("no offer at {i}"))
    }
    fn take(&mut self, offer: usize, price: u32) -> RulesResult<Unit> {
        self.offer(offer)?;
        self.gold = self
            .gold
            .checked_sub(price)
            .ok_or("not enough gold to buy")?;
        Ok(self.offers[offer].take().unwrap().unit)
    }
    fn combine(
        &mut self,
        c: &Content,
        from: usize,
        into: usize,
        stacking: bool,
    ) -> RulesResult<()> {
        let (base, drop) = (self.member(into)?, self.member(from)?);
        let (built, open) = if stacking {
            (stack(base, drop)?, None)
        } else {
            let open = Fusion {
                unit: into,
                other: fuse(c, base, drop, drop.trigger)?,
                moved: vec![],
                before: Box::new(self.clone()),
            };
            (fuse(c, base, drop, base.trigger)?, Some(open))
        };
        self.put(into, built);
        self.remove_member(c, from);
        self.fusion = open.map(|mut f| {
            // The host may have shifted, moved from bench to field or
            // advanced to the next free bench slot. Its identity is stable.
            f.unit = self.members().find(|(_, u)| u.id == f.other.id).unwrap().0;
            f
        });
        Ok(())
    }
    pub fn act(
        &mut self,
        c: &Content,
        tower: &Tower,
        action: Action,
    ) -> RulesResult<Option<Fight>> {
        self.act_with_log(c, tower, action, Log::Full)
    }
    pub fn act_with_log(
        &mut self,
        c: &Content,
        tower: &Tower,
        action: Action,
        log: Log,
    ) -> RulesResult<Option<Fight>> {
        use Action::*;
        if self.over {
            return Err("run is over".into());
        }
        if let Some(f) = &self.fusion
            && !(matches!(action, Seal | Cancel | SwapTrigger)
                || matches!(action,MoveAbility{unit,..} if unit==f.unit))
        {
            return Err("seal or cancel the fusion first".into());
        }
        // A run saved before there was a bench.
        self.bench.resize(c.bench, None);
        match action {
            Buy { offer, place } => {
                if !self.free(c, place) {
                    return Err("no room at this place".into());
                }
                let u = self.take(offer, c.cost)?;
                self.set_down(place, u)
            }
            BuyAndStack { offer, into } => {
                let built = stack(self.member(into)?, self.offer(offer)?)?;
                self.take(offer, c.stack)?;
                self.put(into, built)
            }
            Fuse { from, into } => self.combine(c, from, into, false)?,
            Stack { from, into } => self.combine(c, from, into, true)?,
            Seal => {
                self.fusion.take().ok_or("no open fusion")?;
            }
            Cancel => *self = *self.fusion.take().ok_or("no open fusion")?.before,
            SwapTrigger => {
                let f = self.fusion.as_mut().ok_or("no open fusion")?;
                let current = match f.unit.checked_sub(BENCH) {
                    Some(slot) => self.bench[slot].as_mut().unwrap(),
                    None => &mut self.team[f.unit],
                };
                if f.other.trigger == current.trigger {
                    return Err("both triggers are identical".into());
                }
                let next = current.swap(c, &f.other, &f.moved)?;
                f.other = std::mem::replace(current, next);
                f.moved.clear();
            }
            MoveAbility { unit, key, to } => {
                let u = self.member(unit)?.move_ability(c, key, to)?;
                self.put(unit, u);
                if let Some(f) = &mut self.fusion
                    && !f.moved.contains(&key)
                {
                    f.moved.push(key)
                }
            }
            Reorder { from, to } => {
                self.member(from)?;
                if from == to {
                    return Err("choose a different place".into());
                }
                if from < BENCH && to < BENCH {
                    self.member(to)?;
                    let u = self.lift(from);
                    self.set_down(to, u)
                } else if c.rules_version < 3 && self.free(c, to) {
                    let u = self.lift(from);
                    self.set_down(to, u)
                } else {
                    // Somebody is there and there is no room beside them: they trade places.
                    let (u, other) = (self.member(from)?.clone(), self.member(to)?.clone());
                    self.put(to, u);
                    self.put(from, other)
                }
            }
            Sell { unit } => {
                self.member(unit)?;
                self.remove_member(c, unit);
                self.gold = add(self.gold, c.sell)
            }
            Reroll => {
                self.gold = self
                    .gold
                    .checked_sub(c.reroll)
                    .ok_or("not enough gold to reroll")?;
                self.roll(c, false)
            }
            Freeze { offer } => {
                let o = self
                    .offers
                    .get_mut(offer)
                    .and_then(Option::as_mut)
                    .ok_or("no offer to freeze")?;
                o.frozen = !o.frozen
            }
            StartFight => {
                let result = fight(c, &self.team, &self.opponent.team, self.rng.draw(), log);
                for u in &mut self.team {
                    u.battles = add(u.battles, 1)
                }
                if result.winner == Winner::A {
                    self.wins = add(self.wins, 1);
                    if self.spare > 0 && self.lives < c.lives {
                        self.spare -= 1;
                        self.lives += 1
                    }
                } else if result.winner == Winner::Draw && c.keep_life_on_draw {
                    self.draws = add(self.draws, 1)
                } else {
                    self.lives -= 1;
                    self.losses = add(self.losses, 1)
                }
                self.over = self.lives == 0 || self.floor == tower.floors.len();
                self.won = self.over && result.winner == Winner::A;
                if !self.over {
                    self.floor += 1;
                    self.spare += c.lives_banked(self.floor) - c.lives_banked(self.floor - 1);
                    let income = c.income(self.floor);
                    self.gold = if c.rules_version >= 3 {
                        income
                    } else {
                        add(self.gold, income)
                    };
                    self.opponent = tower.pick(self.floor, &mut self.rng).clone();
                    self.roll(c, true)
                }
                return Ok(Some(result));
            }
        }
        Ok(None)
    }
    pub fn legal_actions(&self, c: &Content) -> Vec<Action> {
        use Action::*;
        let mut out = vec![];
        if self.over {
            return out;
        }
        for (unit, u) in self.members() {
            if self.fusion.as_ref().is_some_and(|f| f.unit != unit) {
                continue;
            }
            for n in &u.nodes {
                let bare = u.without(c, n.key).unwrap();
                let mut push = |to| {
                    out.push(MoveAbility {
                        unit,
                        key: n.key,
                        to,
                    })
                };
                for a in bare.open(c) {
                    push(Place::Arrow {
                        from: a.from,
                        dir: a.dir,
                    })
                }
                for x in &bare.nodes {
                    push(Place::Before(x.key))
                }
            }
        }
        if let Some(f) = &self.fusion {
            out.extend([Seal, Cancel]);
            if self
                .at(f.unit)
                .is_some_and(|u| u.trigger != f.other.trigger)
            {
                out.push(SwapTrigger)
            }
            return out;
        }
        let bench = BENCH..BENCH + self.bench.len();
        // Even a player who spent everything and sold the last hero can advance.
        out.push(StartFight);
        if self.gold >= c.reroll {
            out.push(Reroll)
        }
        for (offer, slot) in self.offers.iter().enumerate() {
            let Some(o) = slot else { continue };
            out.push(Freeze { offer });
            if self.gold >= c.cost {
                for place in (0..=self.team.len()).chain(bench.clone()) {
                    if self.free(c, place) {
                        out.push(Buy { offer, place })
                    }
                }
            }
            for (into, a) in self.members() {
                if self.gold >= c.stack && stack(a, &o.unit).is_ok() {
                    out.push(BuyAndStack { offer, into })
                }
            }
        }
        for (from, b) in self.members() {
            out.push(Sell { unit: from });
            for to in (0..=self.team.len()).chain(bench.clone()) {
                let free =
                    c.rules_version < 3 && (from >= BENCH || to >= BENCH) && self.free(c, to);
                if from != to && (free || self.at(to).is_some()) {
                    out.push(Reorder { from, to })
                }
            }
            for (into, a) in self.members() {
                if from == into {
                    continue;
                }
                if can_fuse(c, a, b) {
                    out.push(Fuse { from, into })
                }
                if stack(a, b).is_ok() {
                    out.push(Stack { from, into })
                }
            }
        }
        out
    }
    pub fn replay(c: &Content, tower: &Tower, seed: u32, actions: &[Action]) -> RulesResult<Self> {
        let mut r = Self::new(c, tower, seed);
        for (i, a) in actions.iter().enumerate() {
            r.act_with_log(c, tower, a.clone(), Log::Result)
                .map_err(|e| format!("action {i}: {e}"))?;
        }
        Ok(r)
    }
}

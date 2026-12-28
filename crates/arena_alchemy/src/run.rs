use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Buy { offer: usize, place: usize },
    BuyAndFuse { offer: usize, into: usize },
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
    pub team: Vec<Unit>,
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
            gold: c.gold,
            lives: c.lives,
            wins: 0,
            losses: 0,
            team: vec![],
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
        for slot in &mut self.offers {
            if let Some(o) = slot
                && o.frozen
            {
                o.frozen = !new_floor;
                continue;
            }
            let unit = make(c, self.next_id, pool[self.rng.index(pool.len())]);
            self.next_id += 1;
            *slot = Some(Offer {
                unit,
                frozen: false,
            });
        }
    }
    pub fn validate(&self, c: &Content) -> RulesResult<()> {
        validate_team(c, &self.team)?;
        validate_team(c, &self.opponent.team)?;
        if self.floor == 0
            || self.lives > c.lives
            || self.gold > CAP
            || self.offers.len() != c.offer_count(self.floor)
            || self.wins as u64 + self.losses as u64 != self.floor as u64 - u64::from(!self.over)
            || self.lives != c.lives.saturating_sub(self.losses)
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
    fn member(&self, i: usize) -> RulesResult<&Unit> {
        self.team
            .get(i)
            .ok_or_else(|| format!("no unit at place {i}"))
    }
    fn offer(&self, i: usize) -> RulesResult<&Unit> {
        self.offers
            .get(i)
            .and_then(|o| o.as_ref())
            .map(|o| &o.unit)
            .ok_or_else(|| format!("no offer at {i}"))
    }
    fn take(&mut self, c: &Content, offer: usize) -> RulesResult<Unit> {
        self.offer(offer)?;
        self.gold = self
            .gold
            .checked_sub(c.cost)
            .ok_or("not enough gold to buy")?;
        Ok(self.offers[offer].take().unwrap().unit)
    }
    fn combine(
        &mut self,
        c: &Content,
        offer: Option<usize>,
        from: Option<usize>,
        into: usize,
        stacking: bool,
    ) -> RulesResult<()> {
        let base = self.member(into)?;
        let drop = match offer {
            Some(i) => self.offer(i)?,
            None => self.member(from.unwrap())?,
        };
        let built = if stacking {
            stack(c, base, drop)?
        } else {
            fuse(c, base, drop, base.trigger)?
        };
        let mut open = if stacking {
            None
        } else {
            Some(Fusion {
                unit: into,
                other: fuse(c, base, drop, drop.trigger)?,
                moved: vec![],
                before: Box::new(self.clone()),
            })
        };
        if let Some(i) = offer {
            self.take(c, i)?;
        }
        self.team[into] = built;
        if let Some(i) = from {
            self.team.remove(i);
            if let Some(f) = &mut open
                && i < into
            {
                f.unit -= 1
            }
        }
        self.fusion = open;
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
        match action {
            Buy { offer, place } => {
                if place > self.team.len() || self.team.len() >= c.team_size {
                    return Err("no room at this place".into());
                }
                let u = self.take(c, offer)?;
                self.team.insert(place, u)
            }
            BuyAndFuse { offer, into } => self.combine(c, Some(offer), None, into, false)?,
            BuyAndStack { offer, into } => self.combine(c, Some(offer), None, into, true)?,
            Fuse { from, into } => self.combine(c, None, Some(from), into, false)?,
            Stack { from, into } => self.combine(c, None, Some(from), into, true)?,
            Seal => {
                self.fusion.take().ok_or("no open fusion")?;
            }
            Cancel => *self = *self.fusion.take().ok_or("no open fusion")?.before,
            SwapTrigger => {
                let f = self.fusion.as_mut().ok_or("no open fusion")?;
                let current = &mut self.team[f.unit];
                if f.other.trigger == current.trigger {
                    return Err("both triggers are identical".into());
                }
                let next = current.swap(c, &f.other, &f.moved)?;
                f.other = std::mem::replace(current, next);
                f.moved.clear();
            }
            MoveAbility { unit, key, to } => {
                let u = self.member(unit)?.move_ability(c, key, to)?;
                self.team[unit] = u;
                if let Some(f) = &mut self.fusion
                    && !f.moved.contains(&key)
                {
                    f.moved.push(key)
                }
            }
            Reorder { from, to } => {
                self.member(from)?;
                self.member(to)?;
                if from == to {
                    return Err("choose a different place".into());
                }
                let u = self.team.remove(from);
                self.team.insert(to, u)
            }
            Sell { unit } => {
                self.member(unit)?;
                self.team.remove(unit);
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
                if self.team.is_empty() {
                    return Err("buy a hero first".into());
                }
                let result = fight(c, &self.team, &self.opponent.team, self.rng.draw(), log);
                for u in &mut self.team {
                    u.battles = add(u.battles, 1)
                }
                if result.winner == Winner::A {
                    self.wins = add(self.wins, 1)
                } else {
                    self.lives -= 1;
                    self.losses = add(self.losses, 1)
                }
                self.over = self.lives == 0 || self.floor == tower.floors.len();
                self.won = self.over && result.winner == Winner::A;
                if !self.over {
                    self.floor += 1;
                    self.gold = add(self.gold, c.gold);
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
        for (unit, u) in self.team.iter().enumerate() {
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
            if f.other.trigger != self.team[f.unit].trigger {
                out.push(SwapTrigger)
            }
            return out;
        }
        if !self.team.is_empty() {
            out.push(StartFight)
        }
        if self.gold >= c.reroll {
            out.push(Reroll)
        }
        for (offer, slot) in self.offers.iter().enumerate() {
            let Some(o) = slot else { continue };
            out.push(Freeze { offer });
            if self.gold < c.cost {
                continue;
            }
            if self.team.len() < c.team_size {
                for place in 0..=self.team.len() {
                    out.push(Buy { offer, place })
                }
            }
            for (into, a) in self.team.iter().enumerate() {
                if can_fuse(c, a, &o.unit) {
                    out.push(BuyAndFuse { offer, into })
                }
                if stack(c, a, &o.unit).is_ok() {
                    out.push(BuyAndStack { offer, into })
                }
            }
        }
        for (from, b) in self.team.iter().enumerate() {
            out.push(Sell { unit: from });
            for (into, a) in self.team.iter().enumerate() {
                if from == into {
                    continue;
                }
                out.push(Reorder { from, to: into });
                if can_fuse(c, a, b) {
                    out.push(Fuse { from, into })
                }
                if stack(c, a, b).is_ok() {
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

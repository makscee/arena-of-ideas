//! All shopping decisions live here. No Run, opponent, seed or combat data.
use super::*;
use Ability::*;
use Action::*;
use Goal::*;
use Side::*;
use Trigger::*;

pub struct View<'a> {
    pub floor: usize,
    pub gold: u32,
    pub offers: &'a [Option<Offer>],
    pub team: &'a [Unit],
}

#[derive(Default, Serialize, Deserialize)]
pub struct Access {
    pub offered: [usize; 3],
    pub affordable: [usize; 3],
    pub bought: [usize; 3],
    pub assembled: usize,
    pub fired: usize,
    pub effective: usize,
    pub rolls: usize,
    pub declined: usize,
}

pub fn mark(at: &mut usize, floor: usize) {
    if *at == 0 {
        *at = floor;
    }
}

pub struct Shopper<'a> {
    pub goal: Goal,
    pub keys: [u32; 3],
    pub access: Access,
    pub names: Vec<String>,
    recipes: Vec<&'a Recipe<'a>>,
    skip: Option<&'a str>,
}

fn find(team: &[Unit], key: u32) -> Option<usize> {
    team.iter()
        .position(|u| u.nodes.iter().any(|n| n.key == key))
}

fn value(g: Goal, u: &Unit) -> u32 {
    let n = u.nodes[0];
    let aid = match (g, n.ability, u.trigger) {
        (CleanseSiphon, Vitality | Grow, Start) => 80,
        (ReturnSacrifice | ReturnShield, Strength | Vitality, Start) => 25,
        (_, Vitality | Thorns | Grow | Treant | Shield, Start) => 12,
        (_, _, Start | Taken | Strike) => 6,
        _ => 0,
    };
    u.hp + u.p * 3 + n.level + aid
}

impl<'a> Shopper<'a> {
    pub fn new(goal: Goal, choices: &'a [Recipe<'a>], skip: Option<&'a str>) -> Self {
        Self {
            goal,
            keys: [0; 3],
            access: Access::default(),
            names: vec![String::new(); goal.count()],
            recipes: choices
                .iter()
                .filter(|v| v.iter().all(|h| Some(h.name.as_str()) != skip))
                .collect(),
            skip,
        }
    }

    fn reserved(&self, u: &Unit) -> bool {
        u.nodes.iter().any(|n| self.keys.contains(&n.key))
    }
    pub fn complete(&self) -> bool {
        self.keys[..self.goal.count()].iter().all(|&k| k != 0)
    }

    pub fn shop(&mut self, c: &Content, v: View<'_>) -> Option<Action> {
        let g = self.goal;
        let mut available = vec![];
        let mut fill = vec![];
        let sale = v
            .team
            .iter()
            .enumerate()
            .filter(|(_, u)| !self.reserved(u))
            .min_by_key(|(_, u)| value(g, u))
            .map(|(i, _)| i);
        let full = v.team.len() == c.team_size;
        for (i, o) in v
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, o)| Some((i, o.as_ref()?)))
        {
            let u = &o.unit;
            let name = &u.looks[0];
            if self.skip == Some(name.as_str()) {
                mark(&mut self.access.declined, v.floor);
                continue;
            }
            let mut wanted = false;
            for j in 0..g.count() {
                if self.keys[j] != 0 || !self.recipes.iter().any(|r| r[j].name == *name) {
                    continue;
                }
                wanted = true;
                mark(&mut self.access.offered[j], v.floor);
                if v.gold + if full && sale.is_some() { c.sell } else { 0 } >= c.cost {
                    mark(&mut self.access.affordable[j], v.floor);
                }
                let priority = match (g, u.trigger) {
                    (ReturnSacrifice | ReturnShield, Adeath) => 80,
                    (SiphonSelf | SiphonFork, Dealt) => 70,
                    (
                        CleanseSiphon | CleanseBomb | CleanseExpose | CleansePlague,
                        Taken | Strike,
                    ) => 70,
                    (BreakDamage, Eshield) => 60,
                    _ => 0,
                };
                available.push((priority + value(g, u), i, j, o));
            }
            if !wanted {
                fill.push((value(g, u), i, o));
            }
        }

        if let Some(&(_, offer, j, o)) = available.iter().max_by_key(|p| p.0) {
            if full
                && v.gold + c.sell >= c.cost
                && let Some(unit) = sale
            {
                return Some(Sell { unit });
            }
            if !full && v.gold >= c.cost {
                let name = &o.unit.looks[0];
                self.keys[j] = o.unit.id;
                self.names[j] = name.clone();
                self.recipes.retain(|r| r[j].name == *name);
                mark(&mut self.access.bought[j], v.floor);
                return Some(Buy {
                    offer,
                    place: v.team.len(),
                });
            }
            if let Some((_, offer, _, _)) = available.iter().find(|p| !p.3.frozen) {
                return Some(Freeze { offer: *offer });
            }
        }

        let best = fill.iter().max_by_key(|p| p.0);
        let can_fill = !full && v.gold >= c.cost && best.is_some();
        let essential = v.team.len() < v.floor.min(3);
        if can_fill && (self.complete() || essential || v.gold >= c.cost * 2 + c.reroll) {
            return Some(Buy {
                offer: best.unwrap().1,
                place: v.team.len(),
            });
        }
        // Reroll toward a purchase or a freeze. Do not spend looking for locked tiers.
        let open = self.recipes.iter().any(|r| {
            r.iter()
                .enumerate()
                .any(|(j, h)| self.keys[j] == 0 && h.tier <= c.tier(v.floor))
        });
        if !self.complete() && open && v.gold >= c.reroll && (v.gold > c.cost || full || !can_fill)
        {
            self.access.rolls += 1;
            return Some(Reroll);
        }
        if can_fill {
            return Some(Buy {
                offer: best.unwrap().1,
                place: v.team.len(),
            });
        }
        if v.gold >= c.stack {
            for (_, offer, o) in fill {
                if let Some(into) = v.team.iter().position(|u| stack(u, &o.unit).is_ok()) {
                    return Some(BuyAndStack { offer, into });
                }
            }
        }
        None
    }

    /// The caller executes this whole transaction through the engine before
    /// asking again. The host can only absorb one donor per floor.
    pub fn fusion(&self, c: &Content, team: &[Unit]) -> Vec<Action> {
        let g = self.goal;
        let i = g.core();
        if self.keys[i] == 0 || g.fused() == 1 {
            return vec![];
        }
        let into = find(team, self.keys[i]).unwrap();
        let base = &team[into];
        for j in i + 1..g.count() {
            let Some(from) = find(team, self.keys[j]) else {
                break;
            };
            if from == into {
                continue;
            }
            if !can_fuse(c, base, &team[from]) {
                break;
            }
            let first = self.recipes[0];
            let (keep, _, _) = g.wiring(c, first).unwrap();
            let mut moves = vec![Fuse { from, into }];
            if keep == j && base.trigger != team[from].trigger {
                moves.push(SwapTrigger)
            }
            moves.push(Seal);
            return moves;
        }
        vec![]
    }

    pub fn ready(&self, team: &[Unit]) -> bool {
        let i = self.goal.core();
        self.complete() && team[find(team, self.keys[i]).unwrap()].nodes.len() == self.goal.fused()
    }

    pub fn wire(&self, c: &Content, team: &[Unit]) -> Vec<Action> {
        if !self.ready(team) {
            return vec![];
        }
        let g = self.goal;
        let i = g.core();
        let (keep, root, branch) = g.wiring(c, self.recipes[0]).unwrap();
        let unit = find(team, self.keys[i]).unwrap();
        assert_eq!(team[unit].trigger, self.recipes[0][keep].trigger);
        let mut moves = vec![];
        if g.fused() > 1 {
            let mut u = team[unit].clone();
            for j in i..g.count() {
                let dir = if j == i {
                    root
                } else if j == 2 && g == SiphonFork {
                    Up
                } else {
                    branch
                };
                let from = (j != i).then_some(self.keys[i]);
                let key = self.keys[j];
                let n = u.nodes.iter().find(|n| n.key == key).unwrap();
                if n.dir == dir && (n.parent >= 0).then(|| u.nodes[n.parent as usize].key) == from {
                    continue;
                }
                // Removing a parent promotes its first child to the vacated
                // arrow. Insert before that occupant if necessary.
                let bare = u.without(c, key).unwrap();
                let occupant = bare.nodes.iter().find(|n| {
                    n.dir == dir
                        && (n.parent >= 0).then(|| bare.nodes[n.parent as usize].key) == from
                });
                let to = occupant.map_or(Place::Arrow { from, dir }, |n| Place::Before(n.key));
                u = u.move_ability(c, key, to).unwrap();
                moves.push(MoveAbility { unit, key, to });
            }
            for j in i..g.count() {
                let n = u.nodes.iter().find(|n| n.key == self.keys[j]).unwrap();
                assert_eq!(
                    n.dir,
                    if j == i {
                        root
                    } else if j == 2 && g == SiphonFork {
                        Up
                    } else {
                        branch
                    }
                );
                assert_eq!(
                    (n.parent >= 0).then(|| u.nodes[n.parent as usize].key),
                    (j != i).then_some(self.keys[i])
                );
            }
        }
        let mut aim = |idx: usize, dir| {
            let u = &team[idx];
            if u.nodes[0].dir != dir {
                moves.push(MoveAbility {
                    unit: idx,
                    key: u.nodes[0].key,
                    to: Place::Arrow { from: None, dir },
                })
            }
        };
        match g {
            FeedShield => {
                let t = find(team, self.keys[0]).unwrap();
                aim(t, if team[t].trigger == Dealt { Up } else { Right });
            }
            ShieldHarvest | ShieldAdjacent | GrowBoth | PowerListener | HpListener => {
                aim(find(team, self.keys[0]).unwrap(), Up)
            }
            TreantThorns => aim(find(team, self.keys[1]).unwrap(), Up),
            CleanseSiphon => {
                for (idx, u) in team.iter().enumerate() {
                    if u.trigger == Start && matches!(u.nodes[0].ability, Vitality | Grow) {
                        aim(idx, Left);
                    }
                }
            }
            _ => {}
        }
        moves
    }

    pub fn order(&self, team: &[Unit]) -> Vec<Action> {
        let g = self.goal;
        let mut order: Vec<_> = (0..team.len()).collect();
        order.sort_by_key(|&j| {
            let u = &team[j];
            let score = if self.reserved(u) {
                match (g, u.trigger) {
                    (GrowBoth, Apower) | (ShieldAdjacent | ShieldHarvest, Ashield) => 510,
                    (ReturnSacrifice, Adeath) => 540,
                    (ReturnSacrifice, _) if u.nodes[0].ability == Bone => 750,
                    (_, Strike | Taken) => 900,
                    (_, Dealt | Adeath) => 530,
                    (
                        GrowBoth | ShieldAdjacent | ShieldHarvest | PowerListener | HpListener
                        | Gunline,
                        Start,
                    ) => 850,
                    (PowerListener, Apower) => 510,
                    (ShieldAdjacent | ShieldHarvest, Apower) => 450,
                    (ShieldAdjacent | ShieldHarvest | GrowBoth | PowerListener, Edeath) => 550,
                    _ => 100,
                }
            } else {
                300 + value(g, u).min(100)
            };
            std::cmp::Reverse(score)
        });
        // Leave an attacker or sacrificial body ahead of the first observer.
        if order.len() > 1
            && matches!(team[order[0]].trigger, Dealt | Adeath)
            && let Some(k) = order.iter().position(|&i| !self.reserved(&team[i]))
        {
            order.swap(0, k)
        }
        let mut before: Vec<_> = (0..team.len()).collect();
        let mut moves = vec![];
        for (to, &idx) in order.iter().enumerate() {
            let from = before.iter().position(|&v| v == idx).unwrap();
            if from != to {
                before.remove(from);
                before.insert(to, idx);
                moves.push(Reorder { from, to })
            }
        }
        moves
    }
}

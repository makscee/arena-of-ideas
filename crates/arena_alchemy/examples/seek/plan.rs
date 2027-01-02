//! An order is a short list of shopping roles. Keys below are original shop
//! ids, not positions. Keep the roles intact through moves, fusions and sales.
use super::*;
use Ability::*;
use Goal::*;
use Side::*;
use Trigger::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    TreantThorns,
    ShieldAdjacent,
    ShieldHarvest,
    FeedShield,
    EnemyShield,
    BreakDamage,
    GrowBoth,
    ReturnShield,
    ReturnSacrifice,
    SiphonSelf,
    SiphonFork,
    RobShield,
    RobPower,
    RobHp,
    RobSiphon,
    SiphonRob,
    CleansePlague,
    CleanseBomb,
    CleanseExpose,
    CleanseSiphon,
    PowerListener,
    HpListener,
    PlagueSummon,
    Gunline,
    EnemyDeath,
}

pub const GOALS: &[Goal] = &[
    TreantThorns,
    ShieldAdjacent,
    ShieldHarvest,
    FeedShield,
    EnemyShield,
    BreakDamage,
    GrowBoth,
    ReturnShield,
    ReturnSacrifice,
    SiphonSelf,
    SiphonFork,
    RobShield,
    RobPower,
    RobHp,
    RobSiphon,
    SiphonRob,
    CleansePlague,
    CleanseBomb,
    CleanseExpose,
    CleanseSiphon,
    PowerListener,
    HpListener,
    PlagueSummon,
    Gunline,
    EnemyDeath,
];

fn shot(a: Ability) -> bool {
    matches!(a, Shot | Split | Ricochet)
}

impl Goal {
    pub fn conditional(self) -> bool {
        matches!(
            self,
            EnemyShield
                | BreakDamage
                | SiphonSelf
                | SiphonFork
                | RobShield
                | RobPower
                | RobHp
                | RobSiphon
                | SiphonRob
                | CleansePlague
                | CleanseBomb
                | CleanseExpose
                | CleanseSiphon
        )
    }
    // Screen replays by equipment only, before seeing any combat outcomes.
    pub fn screen(self, team: &[Unit]) -> bool {
        let has = |a| team.iter().flat_map(|u| &u.nodes).any(|n| n.ability == a);
        let hp = has(Grow) || has(Vitality) || has(Rob) || has(Reanimate) || has(Cleanse);
        let shield = has(Shield) || has(Rob);
        let power = has(Grow) || has(Strength) || has(Rob);
        match self {
            EnemyShield | BreakDamage | RobShield => shield,
            RobPower => power,
            SiphonSelf | SiphonFork | RobHp | RobSiphon => hp,
            SiphonRob => hp && (shield || power),
            CleansePlague => has(Plague),
            CleanseBomb => has(Bomb),
            CleanseExpose => has(Expose),
            CleanseSiphon => has(Siphon),
            _ => false,
        }
    }
    pub fn count(self) -> usize {
        match self {
            GrowBoth | SiphonFork | FeedShield | ShieldHarvest => 3,
            EnemyShield | EnemyDeath | RobShield | RobPower | RobHp | CleansePlague
            | CleanseBomb | CleanseExpose | CleanseSiphon => 1,
            _ => 2,
        }
    }
    pub fn core(self) -> usize {
        match self {
            ShieldHarvest | FeedShield => 1,
            _ => 0,
        }
    }
    pub fn fused(self) -> usize {
        match self {
            SiphonFork => 3,
            ShieldHarvest | FeedShield | SiphonSelf | RobSiphon | SiphonRob | BreakDamage
            | ReturnShield => 2,
            _ => 1,
        }
    }
    pub fn accepts(self, role: usize, h: &Hero) -> bool {
        let (a, t) = (h.ability, h.trigger);
        let active = matches!(t, Start | Strike | Taken | Adeath | Dealt);
        let self_buff = matches!(t, Start | Strike | Taken | Adeath | Edeath);
        let hp_listener =
            t == Ahp && matches!(a, Shield | Vitality | Grow | Thorns | Strength | Treant);
        let pow_listener =
            t == Apower && matches!(a, Shield | Vitality | Grow | Thorns | Strength | Treant);
        let summon_listener =
            t == Asummon && matches!(a, Shield | Vitality | Grow | Thorns | Strength | Treant);
        match (self, role) {
            (TreantThorns, 0) => a == Treant && active,
            (TreantThorns, 1) => t == Asummon && a == Thorns,
            (ShieldAdjacent | ShieldHarvest, 0) => a == Shield && (self_buff || t == Apower),
            (ShieldAdjacent, 1) => t == Ashield && a == Shield,
            (ShieldHarvest, 1) => t == Ashield && a == Break,
            (FeedShield, 0) => a == Shield && matches!(t, Start | Strike | Taken | Dealt),
            (FeedShield, 1) | (EnemyShield, 0) => t == Eshield && a == Break,
            (BreakDamage, 0) => a == Break,
            (GrowBoth, 0) => a == Grow && self_buff,
            (GrowBoth, 1) | (PowerListener, 1) => pow_listener,
            (GrowBoth, 2) | (HpListener, 1) => hp_listener,
            (ReturnSacrifice | ReturnShield, 0) => a == Reanimate,
            (ReturnSacrifice, 1) => a == Bone,
            (ReturnShield, 1) => a == Shield,
            (SiphonSelf | SiphonFork | SiphonRob, 0) | (RobSiphon, 1) => a == Siphon,
            (SiphonSelf | SiphonFork, 1) => a == Vitality,
            (RobShield | RobPower | RobHp | RobSiphon, 0) | (SiphonRob, 1) => a == Rob,
            (CleansePlague | CleanseBomb | CleanseExpose | CleanseSiphon, 0) => a == Cleanse,
            (PowerListener, 0) => a == Strength && self_buff,
            (HpListener, 0) => a == Vitality && self_buff,
            (PlagueSummon, 0) => a == Plague && active,
            (PlagueSummon, 1) => summon_listener,
            (Gunline, 0) => shot(a) && matches!(t, Start | Strike | Taken),
            (Gunline, 1) => t == Dealt && shot(a),
            (EnemyDeath, 0) => t == Edeath,
            (SiphonFork | FeedShield | ShieldHarvest, 2) | (BreakDamage, 1) => shot(a),
            _ => false,
        }
    }

    // Decide the keeper and geometry from the purchased cards, never a foe.
    // Shield harvest is deliberate: the giver shields itself, Source on Right
    // consumes that Shield and the second Right sends the shot to the enemy.
    pub fn wiring(self, c: &Content, parts: &[&Hero]) -> Option<(usize, Side, Side)> {
        let i = self.core();
        let host = parts[i];
        let keep = |test: fn(Trigger) -> bool| (i..parts.len()).find(|&j| test(parts[j].trigger));
        if self.fused() > 1 {
            for j in i..parts.len() {
                if parts[i..j].iter().any(|h| {
                    c.abilities[&h.ability].colour == c.abilities[&parts[j].ability].colour
                }) {
                    return None;
                }
            }
        }
        let hostile = |t| match t {
            Dealt | Eshield | Esummon | Ehp => Some(Up),
            Strike | Start | Taken | Adeath => Some(Right),
            _ => None,
        };
        Some(match self {
            ShieldHarvest => (i, Right, Right),
            FeedShield => (i, Up, Up),
            SiphonSelf | SiphonFork => {
                (keep(|t| matches!(t, Dealt | Esummon | Eshield | Ehp))?, Up, Left)
            }
            RobSiphon | SiphonRob | BreakDamage => {
                let j = (i..parts.len()).find(|&j| hostile(parts[j].trigger).is_some())?;
                (j, hostile(parts[j].trigger)?, Up)
            }
            ReturnShield => (i, host.side, Up),
            _ => (i, host.side, Up),
        })
    }
}

/// Each tuple is a compatible set of suppliers. Existence is only used to
/// avoid buying a dead end. Actual assembly must pass through Run::act.
pub type Recipe<'a> = Vec<&'a Hero>;
pub fn options(c: &Content, g: Goal) -> Vec<Recipe<'_>> {
    let mut list = vec![vec![]];
    for role in 0..g.count() {
        let mut next = vec![];
        for h in c.heroes.iter().filter(|h| g.accepts(role, h)) {
            for v in &list {
                let mut v = v.clone();
                v.push(h);
                next.push(v);
            }
        }
        list = next;
    }
    list.retain(|v| g.wiring(c, v).is_some());
    list
}

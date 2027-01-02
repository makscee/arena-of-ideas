use crate::{CAP, RulesResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod trial;

macro_rules! names {
    ($name:ident: $($v:ident),+) => {
        #[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq,PartialOrd,Ord,Hash)]
        #[serde(rename_all="lowercase")]
        pub enum $name { $($v),+ }
        impl $name { pub const ALL: &'static [Self] = &[$(Self::$v),+]; }
    }
}
names!(Ability: Shot,Ricochet,Split,Shield,Reanimate,Treant,Expose,Heal,Vitality,Bone,Bomb,Plague,Strength,Siphon,Rob,Thorns,Blessing,Grow,
    Y0,Y1,Y2,Y3,Y4,Y5,Y6,Y7,Y8,Y9,Y10,Y11,Y12,Y13,Y14,Y15,Y16,Y17,Y18,Y19,Y20,Y21,Y22,Y23,Cleanse,Break);
names!(Trigger: Start,Strike,Dealt,Taken,Asummon,Esummon,Adeath,Edeath,Ashield,Ahp,Apower,Eshield,Ehp,Adebuff,Edebuff,Ehurt,Emark,Eplague,Drink,Anydeath,Arob,
    X0,X1,X2,X3,X4,X5,X6,X7,X8,X9,X10,X11,X12,X13,X14,X15,X16,X17,X18,X19,X20,X21,X22,X23);
names!(Where: Any,Near,Front,Kill);
// Triggers and abilities made of data, for content nobody wrote code for (X and Y above).
names!(Thing: Shield,Power,Hp,Marks,Plague,Thorns,Body);
names!(On: Shield,Power,Hp,Marks,Plague,Thorns,Body,Hurt,Dies,Strikes,Block,Wound,Mend,Shift,Inherit,Denied,Lead);
names!(Who: Me,Near,Front,Opposite,Any);
names!(Whose: Ours,Theirs,Both);
names!(Verb: Give,Take,Hit,Advance,Retreat,Lean,Late,GiveHalf,Adapt,Cover,Defer);
impl Thing {
    pub fn event(self) -> On {
        match self {
            Self::Shield => On::Shield,
            Self::Power => On::Power,
            Self::Hp => On::Hp,
            Self::Marks => On::Marks,
            Self::Plague => On::Plague,
            Self::Thorns => On::Thorns,
            Self::Body => On::Body,
        }
    }
}
/// What a trigger hears, on whom, and what it takes from them. Without `take` it copies.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Hear {
    pub on: On,
    pub who: Who,
    pub whose: Whose,
    #[serde(default)]
    pub take: Option<Thing>,
    /// Acts every so many times it hears it. 0 and 1 are always.
    #[serde(default)]
    pub every: u32,
}
/// One verb of an ability. Taking without a thing takes the biggest there is.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Act {
    pub verb: Verb,
    #[serde(default)]
    pub thing: Option<Thing>,
    /// On the unit that acts. For Cover this selects who receives the hit.
    #[serde(default)]
    pub me: bool,
}
fn whole() -> [u32; 2] {
    [1, 1]
}
names!(Colour: Blue,Pink,Orange,Yellow,Teal,Purple,Green,Brown,Red,Grey,Holy,Dragon);
names!(Affinity: Us,Foe,Any);
/// Counterfactuals for the balance harness. Normal preserves shared, unit-cost play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reaction {
    #[default]
    Normal,
    Half,
    Rising,
    First,
    Strikes,
    Split,
}
names!(SummonAt: Front,Back);
names!(Source: Power,Hp,Damage,Shield,Debuff);
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    #[serde(rename = "U")]
    Up,
    #[serde(rename = "R")]
    Right,
    #[serde(rename = "L")]
    Left,
    #[cfg(test)]
    #[serde(rename = "D")]
    Down,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    #[serde(rename = "self")]
    Me,
    Ally,
    ThatAlly,
    Hurt,
    Front,
    Enemy,
    ThatEnemy,
    Other,
    Same,
    Source,
}
impl Target {
    pub fn word(self) -> &'static str {
        match self {
            Self::Me => "self",
            Self::Ally => "ally",
            Self::Hurt => "hurt",
            Self::ThatAlly => "that-ally",
            Self::Front => "front",
            Self::Enemy => "enemy",
            Self::ThatEnemy => "that-enemy",
            Self::Other => "other",
            Self::Same => "same",
            Self::Source => "source",
        }
    }
    pub fn foe(self) -> bool {
        matches!(
            self,
            Self::Front | Self::Enemy | Self::ThatEnemy | Self::Other
        )
    }
}
pub type Sides = BTreeMap<Side, Target>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TriggerDef {
    pub r#where: Where,
    #[serde(default = "whole")]
    pub mult: [u32; 2],
    pub name: String,
    pub line: String,
    pub source: Option<Source>,
    /// The house it belongs to. Only heroes of that house have it.
    #[serde(default)]
    pub colour: Option<Colour>,
    #[serde(default)]
    pub hear: Option<Hear>,
    pub sides: Sides,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AbilityDef {
    pub name: String,
    pub line: String,
    pub colour: Colour,
    pub likes: Affinity,
    /// What it does, when it is made of data.
    #[serde(default)]
    pub acts: Vec<Act>,
    /// How much one point of the number is worth here.
    #[serde(default = "whole")]
    pub worth: [u32; 2],
    pub sides: Sides,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Hero {
    pub tier: usize,
    pub name: String,
    pub p: u32,
    pub hp: u32,
    pub trigger: Trigger,
    pub side: Side,
    pub ability: Ability,
    pub level: u32,
}
/// Optional routing for otherwise random targets in the simulation. The same
/// node, front, strike and event references keep their usual precedence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    #[default]
    Random,
    Front,
    Near,
    Behind,
    Back,
    Opposite,
    Weak,
}

/// Offline row-generation tests. Plain is the unmodified distribution with
/// the same opportunity logging enabled as the other experiment arms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Market {
    #[default]
    Off,
    Plain,
    Unique,
    Colours,
    Tier,
    Listener,
    Provider,
    Either,
    Missing,
    Fresh,
    /// Only the first new row on floors three to six.
    Early,
    /// On those same floors, fit one offer to a neighbour in the shop.
    Pair,
}

/// The UI already allows these moves. Only broaden offline bot search.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Single {
    #[default]
    Off,
    /// Keep original search and log the same boards as the two other arms.
    Record,
    /// Try the usual side of the field for this ability.
    Usual,
    /// Also consider actions on the opposite side.
    Free,
}
impl Single {
    pub fn explore(self) -> bool {
        matches!(self, Self::Usual | Self::Free)
    }
}

/// Offline counterfactual only. No live content option can select one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Pass,
    Refill,
    SameTier,
}

/// Change one part of a candidate on team A in a paired offline rematch.
/// None of these diagnostics is expressible in a saved game or content file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    RobAsHit,
    OnlyTheftWakes,
    IgnoreSummonedDeaths,
    /// Which deaths team A may hear via Any Death. Low bits are original
    /// allies and enemies, high bits are their summoned bodies.
    DeathSources(u8),
    /// On one contested tenth act, mute its chain. Pay the cost or let
    /// the next waiting actor take it. Never grant an additional action.
    LastSlot {
        turn: u32,
        actor: u8,
        pay: bool,
    },
    SiphonAsHit,
    NoRetaliation,
    GrowthPower,
    GrowthHp,
    /// Keep both stats and restrict only the two signals from team A’s Grow.
    GrowSignals { hp: bool, power: bool },
}

/// Isolated probes for the second content experiment. No live JSON opts in.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Probe {
    /// Matched shop replay only. Keep the node, its level, links and arrow,
    /// but leave out its action on the player's side. Never a content option.
    #[serde(skip)]
    pub omit_node: Option<u32>,
    /// Replay one side of a counter. Bypass abilities sold on heroes with
    /// this original trigger, even after they keep another seal in a fusion.
    #[serde(skip)]
    pub omit_origin: Option<(usize, Trigger)>,
    /// Offline factorial rematches only. Count successful nodes on each unit.
    #[serde(skip)]
    pub count_nodes: bool,
    /// Synthetic one-donor control, for the current unmodified ally listeners.
    /// (starting listener index on team A, allowed source indices as a bit set)
    #[serde(skip)]
    pub limit_sources: Option<(usize, u8)>,
    #[serde(skip)]
    pub shelf: Option<(Colour, Shelf)>,
    /// Offline shopper declines both verbs, including on rerolls. No refill.
    #[serde(skip)]
    pub decline: Option<[Ability; 2]>,
    #[serde(skip)]
    pub mute_colour: Option<Colour>,
    #[serde(skip)]
    pub component: Option<Component>,
    /// Both sides in a separately grown offline comparison. Stats stay intact.
    #[serde(skip)]
    pub suppress_grow_events: bool,
    /// Match authored additions against the native roster in offline trials.
    /// No legacy experiment or live content enables this.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mixed_events: bool,
    pub market: Market,
    pub single: Single,
    /// Log source and listener keys so a replay can follow the same parts.
    pub track: bool,
    /// Cover redirects just the first hit in a batch rather than all of them.
    pub cover_once: bool,
    /// Postpone the entire unshielded part, ignoring Defer's normal limit.
    pub defer_all: bool,
    /// Omit the shop bot's heuristic bonus for possible links. Combat is identical.
    pub no_links: bool,
    /// Let the bot consider all sensible moves instead of the first few.
    pub all_moves: bool,
    pub ally: Aim,
    pub foe: Aim,
    /// A generic child arrow staying on that team goes one rank farther back.
    pub step: bool,
    /// A generic child arrow changing teams keeps its parent's target rank.
    pub across: bool,
    /// Always honour the indicated side even when one event can name either team.
    pub safe: bool,
    /// A hit caused by the listener alone or its own sacrifice cannot wake it.
    pub external: bool,
    /// A listener cannot use its own killing blow to restart on the new front.
    pub pass: bool,
    /// A skipped non-resource event banks its number until the next activation.
    pub bank: bool,
    /// Half the cost of allied Shield and overheal remains.
    pub defend: bool,
    /// A listener cannot take more than this deposit.
    pub deposit: bool,
    /// Limit a matching receipt to its new amount. On a different event the
    /// listener can spend stored additions regardless of the event's size.
    pub receipt: bool,
    /// Take the whole available pool before applying the listener's multiplier.
    pub drain: bool,
    /// If there are no queue slots left, don't take the resources either.
    pub room: bool,
    /// Ignore events smaller than this amount.
    pub minimum: u32,
    /// When both sides have reactions pending, give the next action to the other.
    pub alternate: bool,
    /// Pass the converted strength of the ability to its children.
    pub output: bool,
    /// A node that did nothing sends nothing to its children.
    pub require: bool,
    /// Escalating flat fatigue damage instead of a fraction of max HP.
    pub flat: bool,
    /// Increase front strike damage by this much each turn from the fatigue turn.
    pub frenzy: u32,
}
impl Probe {
    fn off(&self) -> bool {
        // Skipped replay annotations must not make a probe block appear.
        Self {
            omit_node: None,
            omit_origin: None,
            count_nodes: false,
            limit_sources: None,
            shelf: None,
            decline: None,
            mute_colour: None,
            component: None,
            suppress_grow_events: false,
            ..*self
        } == Self::default()
    }
}

/// Rules under test. All off is the game as it is played.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Law {
    #[serde(skip_serializing_if = "Probe::off")]
    pub probe: Probe,
    /// A trigger takes what was added to the unit it happened to. Everybody who hears it gets the whole of it.
    pub pipe: bool,
    /// Bone Cannon adds the HP it was given and Ricochet repeats nothing.
    pub add: bool,
    /// Expose leaves as many marks as its number, not as its level.
    pub marks: bool,
    /// The dead of a Plague do not rise.
    pub still: bool,
    /// Marks add to the next hit and are gone, instead of doubling it.
    pub plain: bool,
    /// A unit may wake itself.
    pub alone: bool,
    /// How many eighths of a thing stay with one of ours when a trigger takes it. The number is the whole of it.
    pub leave: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct Content {
    #[serde(default = "trial::legacy", skip_serializing_if = "trial::is_legacy")]
    pub rules_version: u32,
    #[serde(default)]
    pub law: Law,
    /// By floor, the last one repeats.
    pub gold: Vec<u32>,
    pub cost: u32,
    /// What a hero costs that only raises a level.
    pub stack: u32,
    pub reroll: u32,
    pub sell: u32,
    pub lives: u32,
    /// Omitted by the original towers, where a tie still cost a heart.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_life_on_draw: bool,
    /// Reaching a floor this divides banks a life.
    pub life_every: usize,
    pub floors: usize,
    pub offers: Vec<usize>,
    pub tiers: Vec<usize>,
    pub team_size: usize,
    /// Units that can wait beside the team.
    #[serde(default)]
    pub bench: usize,
    pub max_side: usize,
    pub max_abilities: usize,
    pub unit_triggers_per_turn: u32,
    #[serde(default)]
    pub reaction: Reaction,
    pub summon_at: SummonAt,
    pub budget: u32,
    pub fatigue_turn: u32,
    pub fatigue_percent: u32,
    pub words: BTreeMap<String, String>,
    pub triggers: BTreeMap<Trigger, TriggerDef>,
    pub abilities: BTreeMap<Ability, AbilityDef>,
    pub heroes: Vec<Hero>,
    /// Private to a single replay. Never read from, or written into, roster data.
    #[serde(skip)]
    pub replay_sides: BTreeMap<(u32, i8), Sides>,
}
impl Default for Content {
    fn default() -> Self {
        Self::load(include_str!("../content.json")).expect("embedded content")
    }
}
impl Content {
    pub fn load(json: &str) -> RulesResult<Self> {
        Self::load_for(json, false)
    }

    pub fn load_trial(json: &str) -> RulesResult<Self> {
        Self::load_for(json, true)
    }

    fn load_for(json: &str, trial: bool) -> RulesResult<Self> {
        let c: Self = serde_json::from_str(json).map_err(|e| format!("content: {e}"))?;
        if trial && !matches!(c.rules_version, 2 | 3) {
            return Err("trial requires explicit rules_version 2 or 3".into());
        }
        c.check_fields(json)?;
        c.validate()?;
        Ok(c)
    }
    pub fn hero(&self, name: &str) -> Option<&Hero> {
        self.heroes.iter().find(|h| h.name == name)
    }
    pub fn tier(&self, floor: usize) -> usize {
        self.tiers.partition_point(|&f| f <= floor)
    }
    pub fn income(&self, floor: usize) -> u32 {
        self.gold[(floor - 1).min(self.gold.len() - 1)]
    }
    pub fn lives_banked(&self, floor: usize) -> u32 {
        (floor / self.life_every) as u32
    }
    pub fn offer_count(&self, floor: usize) -> usize {
        self.offers[(floor - 1).min(self.offers.len() - 1)]
    }
    pub fn validate(&self) -> RulesResult<()> {
        if self.keep_life_on_draw && self.rules_version < 3 {
            return Err("older towers charge a life for a draw".into());
        }
        match self.rules_version {
            1 => {}
            2 | 3 => return self.validate_trial(),
            v => return Err(format!("unsupported rules_version {v}")),
        }
        if self.law.probe.mixed_events && self.law.pipe {
            return Err("mixed listeners support only the original copy rules".into());
        }
        if matches!(self.law.probe.ally, Aim::Opposite)
            || matches!(self.law.probe.foe, Aim::Near | Aim::Behind)
        {
            return Err("target rule for the wrong team".into());
        }
        if !(1..=Colour::ALL.len()).contains(&self.max_abilities)
            || self.unit_triggers_per_turn > CAP
        {
            return Err("invalid max_abilities or unit_triggers_per_turn".into());
        }
        if self.reaction == Reaction::Split && self.budget % 2 != 0 {
            return Err("split budget requires an even total".into());
        }
        if self.team_size == 0 || self.team_size > self.max_side || self.max_side > 7 {
            return Err("require 1 <= team_size <= max_side <= 7".into());
        }
        if self.bench > 7 {
            return Err("require bench <= 7".into());
        }
        if self.tiers.first() != Some(&1)
            || !self.tiers.is_sorted()
            || self.offers.is_empty()
            || self.offers.iter().any(|&v| v == 0 || v > CAP as usize)
        {
            return Err("tiers must open from floor 1 in order and offers must be positive".into());
        }
        if self.floors == 0
            || self.floors > CAP as usize
            || self.lives == 0
            || self.fatigue_turn == 0
            || self.fatigue_percent == 0
            || self.budget == 0
            || self.gold.is_empty()
            || self.life_every == 0
            || self.gold.iter().any(|&g| g > CAP)
            || [
                self.cost,
                self.stack,
                self.sell,
                self.reroll,
                self.lives,
                self.fatigue_turn,
                self.fatigue_percent,
                self.budget,
            ]
            .into_iter()
            .any(|n| n > CAP)
        {
            return Err("invalid economy, floors, lives, fatigue or budget".into());
        }
        for word in [
            "self",
            "ally",
            "that-ally",
            "hurt",
            "front",
            "enemy",
            "that-enemy",
            "other",
            "same",
            "skeleton",
            "treant",
        ] {
            if self.words.get(word).is_none_or(|s| s.trim().is_empty()) {
                return Err(format!("missing word {word}"));
            }
        }
        let check = |name: &str, line: &str, sides: &Sides| -> RulesResult<()> {
            if name.trim().is_empty()
                || !(2..=5).contains(&line.split_whitespace().count())
                || !sides.contains_key(&Side::Up)
            {
                return Err(format!("invalid name, line or missing up side for {name}"));
            }
            Ok(())
        };
        for t in Trigger::ALL {
            let Some(d) = self.triggers.get(t) else {
                if self.heroes.iter().any(|h| h.trigger == *t) {
                    return Err(format!("missing trigger {t:?}"));
                }
                continue;
            };
            check(&d.name, &d.line, &d.sides)?;
            let valid = match d.r#where {
                Where::Any => true,
                Where::Near => matches!(
                    t,
                    Trigger::Dealt
                        | Trigger::Adeath
                        | Trigger::Apower
                        | Trigger::Ahp
                        | Trigger::Ashield
                        | Trigger::Asummon
                ),
                Where::Front => matches!(t, Trigger::Edeath | Trigger::Ehurt),
                Where::Kill => *t == Trigger::Edeath,
            };
            if !valid {
                return Err(format!("invalid position for {t:?}"));
            }
            if d.mult[1] == 0 || d.mult.iter().any(|&v| v > CAP) {
                return Err(format!("invalid multiplier for {t:?}"));
            }
            if d.sides
                .values()
                .any(|r| matches!(r, Target::Same | Target::Other | Target::Source))
            {
                return Err(format!("invalid target for {t:?}"));
            }
        }
        for a in Ability::ALL {
            let Some(d) = self.abilities.get(a) else {
                if self.heroes.iter().any(|h| h.ability == *a) {
                    return Err(format!("missing ability {a:?}"));
                }
                continue;
            };
            if matches!(a, Ability::Cleanse | Ability::Break)
                || d.sides.values().any(|t| *t == Target::Source)
            {
                return Err(format!("v2 ability or target in v1: {a:?}"));
            }
            check(&d.name, &d.line, &d.sides)?;
            if d.worth[1] == 0 || d.worth.iter().any(|&v| v > CAP) {
                return Err(format!("invalid worth for {a:?}"));
            }
            if d.acts.iter().any(|act| {
                act.verb == Verb::Adapt
                    && !matches!(
                        act.thing,
                        Some(Thing::Shield | Thing::Power | Thing::Thorns | Thing::Hp)
                    )
            }) {
                return Err(format!("missing friendly effect for {a:?}"));
            }
        }
        self.validate_heroes()
    }

    fn validate_heroes(&self) -> RulesResult<()> {
        let mut names = BTreeSet::new();
        for h in &self.heroes {
            if h.name.is_empty()
                || !names.insert(&h.name)
                || !(1..=self.tiers.len()).contains(&h.tier)
                || !self
                    .triggers
                    .get(&h.trigger)
                    .is_some_and(|t| t.sides.contains_key(&h.side))
                || !self.abilities.contains_key(&h.ability)
                || (self.rules_version >= 2 && (h.name.trim().is_empty() || !self.legal_starter(h)))
                || [h.hp, h.level, h.p].iter().any(|n| !(1..=CAP).contains(n))
            {
                return Err(format!("invalid or duplicate hero {}", h.name));
            }
        }
        if !self.heroes.iter().any(|h| h.tier == 1) {
            return Err("no tier 1 hero".into());
        }
        Ok(())
    }
}

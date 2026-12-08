//! Headless battle engine (mission games#16, slice 3): plain, deterministic Rust, no Bevy.
//!
//! `fight(&you, &enemy)` plays a whole battle and returns a [`Battle`]: the outcome and a
//! structured [`BattleEvent`] trace the board can replay beat by beat. Teams are borrowed and
//! never changed, so they come back intact after the fight.
//!
//! Rules (DESIGN.md, "Battle Rules"):
//! - Each lane holds a stack, bottom → top. Summons drop on **top**. Only the top unit strikes
//!   and takes strikes; every buried unit still fires its triggers.
//! - Start of battle → rounds of alternating left → right lane beats (`You 1 → Enemy 1 → …`),
//!   the first mover flips each round. A top unit strikes the opposite lane, else the nearest
//!   living enemy lane (ties go left), one way.
//! - Lane auras live on a (side, lane) and stay when the lane empties. Team auras cover the whole
//!   row. An aura with charges spends one per use (`1 → 0`) and goes at 0. Adding an aura with
//!   the same name to the same place stacks its charges.
//! - Fatigue starts at Round 9, or after any round in which no HP was lost, and grows by 1 each
//!   round: every top unit takes the current level at the start of the round.
//!
//! Trigger order: within a lane, the first mover's side, then the other; within a side, lane
//! auras, then units bottom → top; team auras after every lane. A death fires the dead unit's
//! `OnDeath` lines, then each living ally's `AllyDeath` lines in that order, then lane-aura and
//! team-aura `AllyDeath` hooks. Triggered lines queue and resolve first in, first out; a queued
//! line whose unit has since died is dropped (its `OnDeath` lines are the exception).
//!
//! Caps that keep any combo finite: [`MAX_CHAIN`] resolutions per step, [`MAX_LINES`] ability
//! lines per unit, and a Draw after [`MAX_ROUNDS`].

use std::collections::VecDeque;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Number of lanes per side (strict 5-lane board).
pub const LANES: usize = 5;

/// Queued resolutions one step (start of battle, a round start, a strike) may run before the
/// rest is dropped with [`BattleEvent::ChainCapped`]. Stops in-step loops such as a copy that
/// re-summons itself on death while an ally keeps damaging the team on every ally death.
pub const MAX_CHAIN: usize = 64;
/// Ability lines one unit can hold. Stops two Mirrors copying each other every round from
/// doubling their lines without end.
pub const MAX_LINES: usize = 8;
/// Fatigue is on from this round, even if every round dealt damage.
pub const FATIGUE_ROUND: u32 = 9;
/// A battle still running after this round is a Draw (endless summon loops).
pub const MAX_ROUNDS: u32 = 30;
/// Starting Battle HP per side in Pure Mode (games#26).
pub const STARTING_BATTLE_HP: i32 = 10;

/// Configuration for a Pure Mode 5-lane battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PureConfig {
    /// Per-fight Battle HP each side starts with (default `10`).
    pub starting_battle_hp: i32,
    /// Optional Battle HP ceiling for `Effect::HealPlayer` (default `Some(10)`).
    /// Set to `None` to allow overhealing past starting HP.
    pub max_battle_hp: Option<i32>,
    /// Round on which escalating anti-stall fatigue begins even if damage occurred (default `9`).
    pub fatigue_round: u32,
    /// Hard round cap after which a still-running fight ends in a Draw (default `30`).
    pub max_rounds: u32,
    /// Optional cap on combined non-strike Battle HP damage per team per combat turn
    /// (default `Some(4)` per DESIGN.md §5).
    #[serde(default = "default_non_strike_cap")]
    pub non_strike_player_dmg_cap: Option<i32>,
}

fn default_non_strike_cap() -> Option<i32> {
    Some(MAX_NON_STRIKE_PLAYER_DMG_PER_TURN)
}

impl Default for PureConfig {
    fn default() -> Self {
        Self {
            starting_battle_hp: STARTING_BATTLE_HP,
            max_battle_hp: Some(STARTING_BATTLE_HP),
            fatigue_round: FATIGUE_ROUND,
            max_rounds: MAX_ROUNDS,
            non_strike_player_dmg_cap: Some(MAX_NON_STRIKE_PLAYER_DMG_PER_TURN),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cards as data
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    You,
    Enemy,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::You => Side::Enemy,
            Side::Enemy => Side::You,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Side::You => "You",
            Side::Enemy => "Enemy",
        }
    }

    fn idx(self) -> usize {
        match self {
            Side::You => 0,
            Side::Enemy => 1,
        }
    }
}

/// Aura-independent Outworld Print Mark combat traits carried on a `UnitSpec` (uncopyable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PrintMarks {
    /// `LEECH`: `+1` Expedition/Battle HP on kill (capped at `max_battle_hp`).
    #[serde(default)]
    pub leech: bool,
    /// `STURDY`: survive lethal damage at `1 HP` once per battle.
    #[serde(default)]
    pub sturdy: bool,
    /// `VOLATILE`: on death, deal `1` damage to opposite enemy (fizzles if absent).
    #[serde(default)]
    pub volatile: bool,
    /// `HONED`: `+1` direct face damage on unopposed face strikes.
    #[serde(default)]
    pub honed: bool,
}

/// One unit as a card describes it. Slice 2's foundation cards map onto this.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitSpec {
    pub name: String,
    pub pwr: i32,
    pub hp: i32,
    /// Strikes per beat (multi-strike). At least 1.
    pub strikes: u32,
    pub abilities: Vec<Ability>,
    /// Rare aura-independent Print Mark combat hooks (uncopyable).
    #[serde(default)]
    pub print_marks: PrintMarks,
}

impl UnitSpec {
    pub fn new(name: impl Into<String>, pwr: i32, hp: i32) -> Self {
        UnitSpec {
            name: name.into(),
            pwr,
            hp,
            strikes: 1,
            abilities: Vec::new(),
            print_marks: PrintMarks::default(),
        }
    }

    /// Adds an ability line: `When trigger: effect`.
    pub fn with(mut self, trigger: Trigger, effect: Effect) -> Self {
        self.abilities.push(Ability {
            trigger,
            effect,
            condition: Condition::Always,
            inherited_from: None,
            rounds: None,
            specific_rounds: None,
            once_per_round: false,
            max_per_round: None,
        });
        self
    }

    pub fn strikes(mut self, n: u32) -> Self {
        self.strikes = n.max(1);
        self
    }

    /// Limits the last line to rounds `first..=last` (`Start of rounds 1–3`).
    pub fn rounds(mut self, first: u32, last: u32) -> Self {
        if let Some(a) = self.abilities.last_mut() {
            a.rounds = Some((first, last));
        }
        self
    }

    /// Limits the last line to two specific rounds (e.g. turns 1 and 3).
    pub fn specific_rounds(mut self, first: u32, second: u32) -> Self {
        if let Some(a) = self.abilities.last_mut() {
            a.specific_rounds = Some([first, second]);
        }
        self
    }

    /// The last line fires at most once per round (Start of battle counts as round 1).
    pub fn once_per_round(mut self) -> Self {
        if let Some(a) = self.abilities.last_mut() {
            a.once_per_round = true;
            a.max_per_round = Some(1);
        }
        self
    }

    /// The last line fires at most `n` times per round (Start of battle counts as round 1).
    pub fn max_per_round(mut self, n: u32) -> Self {
        if let Some(a) = self.abilities.last_mut() {
            a.max_per_round = Some(n);
            a.once_per_round = n == 1;
        }
        self
    }

    /// Gates the last line on a spatial or lane condition (e.g. `Condition::WhileBuried`).
    pub fn when(mut self, condition: Condition) -> Self {
        if let Some(a) = self.abilities.last_mut() {
            a.condition = condition;
        }
        self
    }
}

/// Spatial or board-state gate checked when an ability line resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Condition {
    #[default]
    Always,
    /// Fires only while at least one unit sits above this unit in its lane.
    WhileBuried,
    /// Fires only while this unit is the top card (front striker) of its lane.
    WhileTop,
    /// Fires only while the opposite enemy lane is empty.
    WhileUnopposed,
    /// Fires only while this unit's lane has at least one `◈` Lane Aura.
    WhileLaneHasAura,
}

/// One line of a card's idea.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ability {
    pub trigger: Trigger,
    pub effect: Effect,
    #[serde(default)]
    pub condition: Condition,
    /// Set on a line a unit copied or inherited: the card the line first came from
    /// (shown in cobalt-indigo ink as `↳ Inherited from …`).
    pub inherited_from: Option<String>,
    /// Fires only in rounds `first..=last` (for `StartOfRound` lines).
    pub rounds: Option<(u32, u32)>,
    /// Fires only in two specific rounds (e.g., turns 1 and 3).
    #[serde(default)]
    pub specific_rounds: Option<[u32; 2]>,
    /// Fires at most once per round; Start of battle shares round 1's use.
    pub once_per_round: bool,
    /// Optional explicit per-round fire cap (e.g. `Some(2)` for 2/turn).
    #[serde(default)]
    pub max_per_round: Option<u32>,
}

impl Ability {
    /// Effective per-round cap, if any.
    fn round_cap(&self) -> Option<u32> {
        self.max_per_round
            .or_else(|| self.once_per_round.then_some(1))
    }

    /// A copy idea: it takes another unit's idea, so it can never be copied itself.
    fn is_copy(&self) -> bool {
        matches!(
            self.effect,
            Effect::CopyIdea { .. }
                | Effect::Summon {
                    inherit: Inherit::Any | Inherit::Printed,
                    ..
                }
        )
    }
}

/// A unit's idea as others may copy it under the printed-only rule: its own printed lines,
/// when it has any and none of them is a copy idea. Tokens and copies give nothing.
pub fn printed_idea(lines: &[Ability]) -> &[Ability] {
    let printed = !lines.is_empty()
        && lines
            .iter()
            .all(|a| a.inherited_from.is_none() && !a.is_copy());
    if printed { lines } else { &[] }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    /// Always-active passive attached to an idea (travels when copied or stolen).
    Passive,
    StartOfBattle,
    StartOfRound,
    /// After each of this unit's positive strikes lands on an enemy unit (or any strike in legacy mode).
    /// The struck enemy unit is the subject (none on a direct face strike).
    OnStrike,
    /// After this unit kills an opposing unit with a strike. Subject is the dead enemy.
    OnKill,
    /// After this unit strikes the enemy Battle HP directly on an unopposed lane.
    OnFaceStrike,
    /// After this unit takes > 0 damage from any cause.
    OnTakeDamage,
    /// When this unit dies. The unit itself is the subject; "here" is the lane it died in.
    OnDeath,
    /// When the top unit of my lane dies and I step up from directly below to become the new top.
    /// Subject is the unit that died above me.
    OnStepUp,
    /// When a unit above me in my lane strikes. Subject is the striker.
    AboveStrikes,
    /// When the top unit in the lane immediately to my left (`lane - 1`) strikes. Subject is the striker.
    LeftStrikes,
    /// When the top unit in the lane immediately to my right (`lane + 1`) strikes. Subject is the striker.
    RightStrikes,
    /// When another unit on this unit's side dies. The dead ally is the subject.
    AllyDeath,
    /// When a unit on the other side dies. The dead enemy is the subject.
    EnemyDeath,
    /// When any unit (ally or enemy) dies. Subject is the dead unit.
    AnyDeath,
    /// When a friendly `◈ SHIELD` blocks a strike (my lane if `!team_wide`, any friendly lane if `team_wide`).
    OnShieldBlock { team_wide: bool },
    /// When a `◈ THORNS` in my lane deals retaliation damage. Subject is the struck attacker.
    OnThornsHit,
    /// When any friendly `◈` lane aura fires in my lane.
    OnFriendlyLaneAuraFired,
    /// When `✦ ARMOR` reduces positive strike damage on a friendly unit. Subject is the attacker.
    OnArmorReduce,
}

/// Who an effect lands on, seen from the unit whose line fires.
/// Supports the 4 Pure Mode spatial directions (`left`, `right`, `above`, `below`)
/// plus `opposite enemy`, `my lane`, and `ally` scopes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Me,
    /// The trigger's subject: the struck enemy (`OnStrike`), the dead ally (`AllyDeath`),
    /// the stepping-up predecessor (`OnStepUp`), the adjacent striker, or the unit itself (`OnDeath`).
    Subject,
    /// The enemy top this unit's lane would strike (strictly opposite in Pure Mode;
    /// opposite else nearest ties-left in legacy mode).
    Opposite,
    /// The enemy immediately below the opposite front enemy (`stack[len - 2]`), if any.
    OppositeBelow,
    /// Every living enemy in the opposite lane (bottom → top).
    OppositeLane,
    /// The top ally in the lane immediately to my left (`lane - 1`), if any.
    Left,
    /// The top ally in the lane immediately to my right (`lane + 1`), if any.
    Right,
    /// Every living ally in the lane immediately to my left (`lane - 1`), bottom → top.
    LeftLane,
    /// Every living ally in the lane immediately to my right (`lane + 1`), bottom → top.
    RightLane,
    /// Top allies in my left and right adjacent lanes (left, then right).
    AdjacentTops,
    /// All living allies in my left and right adjacent lanes (left bottom→top, then right bottom→top).
    AdjacentLanes,
    /// The unit directly above me in my lane (`height + 1`), if any.
    Above,
    /// The unit directly below me in my lane (`height - 1`), if any.
    Below,
    /// Every unit above me in my lane (bottom → top).
    AllAbove,
    /// Every unit below me in my lane (bottom → top).
    AllBelow,
    /// The current top unit of my lane (may be me if I am on top).
    TopOfMyLane,
    /// Every living unit in my lane (bottom → top, including me if alive).
    MyLane,
    /// Every living ally in my lane other than me (bottom → top).
    OtherAlliesInMyLane,
    /// Every living ally on my side other than me (lanes 0..5, bottom → top).
    OtherAllies,
    /// Every unit on my side, buried ones too (lanes 0..5, bottom → top).
    MyTeam,
    /// The top unit of every enemy lane (lanes 0..5).
    EnemyTops,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanePlace {
    /// My side of my lane.
    Mine,
    /// The enemy side of my lane (straight across).
    Opposite,
    /// The enemy side of my lane and the lane to its right (`lane + 1`, if in bounds).
    OppositeAndRight,
    /// My side of `lane - 1` (no-op at lane 0).
    Left,
    /// My side of `lane + 1` (no-op at lane 4).
    Right,
    /// My side of both adjacent lanes (`lane - 1` and `lane + 1`, whichever exist).
    Adjacent,
    /// My side of the trigger subject's lane (falls back to my lane if no subject).
    SubjectLane,
    /// The attacking enemy's lane (`subject.side`, `subject.lane`), falling back to opposite lane.
    AttackerLane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeamPlace {
    Mine,
    Theirs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    /// Ability damage: not a strike, so lane and team aura hit hooks don't see it.
    Damage {
        to: Target,
        amount: i32,
    },
    /// Snapshots opposite front enemy and the enemy directly below it before dealing damage to both.
    DamageOppositeAndBelow {
        front: i32,
        below: i32,
    },
    /// Adds PWR and HP (PWR never below 0, HP never below 1).
    Buff {
        to: Target,
        pwr: i32,
        hp: i32,
    },
    /// Direct ability damage to a side's Battle HP (Pure Mode, subject to global 4/turn cap).
    DamagePlayer {
        to: TeamPlace,
        amount: i32,
    },
    /// Direct ability damage to enemy Battle HP scaled by dead allies this battle, capped at `max`.
    DamagePlayerPerDeadAlly {
        per_dead_ally: i32,
        max: i32,
    },
    /// Heals a side's Battle HP (Pure Mode, capped by `PureConfig::max_battle_hp` if set).
    HealPlayer {
        to: TeamPlace,
        amount: i32,
    },
    /// Destroys the ally immediately above me; if destroyed, buffs me by `+pwr` and damages enemy HP.
    DestroyAboveAndEmpower {
        pwr: i32,
        enemy_hp_damage: i32,
    },
    /// Destroys myself immediately (firing my own `OnDeath`).
    DestroySelf,
    /// Performs one immediate extra strike if still alive and fronting my lane.
    StrikeAgain,
    /// Drops a unit onto a stack (`at`). `inherit` also gives it the subject's idea
    /// (my own idea when there is no subject).
    Summon {
        unit: Box<UnitSpec>,
        inherit: Inherit,
        at: SummonAt,
    },
    AddLaneAura {
        aura: AuraSpec,
        place: LanePlace,
    },
    /// Adds `+charges` to existing active friendly `◈` lane auras in target lane(s) (never creates new auras).
    RechargeFriendlyAuras {
        charges: u32,
        place: LanePlace,
        all_lanes: bool,
    },
    AddTeamAura {
        aura: AuraSpec,
        place: TeamPlace,
    },
    /// Passive: while I live, positive enemy face strikes deal `by` less damage (min 1).
    ReduceEnemyFaceStrikes {
        by: i32,
    },
    /// Passive: while I live, `◈ THORNS` in my lane deals damage equal to my live PWR.
    ThornsUsesMyPwr,
    /// Takes the target's idea lines, marked as inherited (`mode` says how).
    CopyIdea {
        from: Target,
        mode: CopyMode,
    },
    /// Battle Mage follow-up: if my bound ally is the trigger subject, deal `amount` opposite.
    BoundLeftStrikeDamageOpposite {
        amount: i32,
    },
}

/// What idea a summon brings along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inherit {
    /// A plain unit.
    No,
    /// Every line of the subject's idea, copies included.
    Any,
    /// The subject's printed idea only ([`printed_idea`]); a plain unit when there is none.
    /// Its Start of battle lines fire at once.
    Printed,
}

/// Which stack (and position) a summon lands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummonAt {
    /// My lane, on top: "in front of me" while I live, or where I fell.
    MyLane,
    /// The lane of the trigger's subject on my side (the dead ally's lane), on top.
    SubjectLane,
    /// The lane immediately to my left (`lane - 1`), on top (no-op at lane 0).
    LeftLane,
    /// The lane immediately to my right (`lane + 1`), on top (no-op at lane 4).
    RightLane,
    /// Directly below me in my lane (inserts underneath me, keeping me above it).
    BelowMe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopyMode {
    /// Adds every target line to mine, up to [`MAX_LINES`].
    Append,
    /// The target's printed idea ([`printed_idea`]) replaces mine, and its Start of battle
    /// lines fire at once. With nothing copyable I keep my own idea.
    ReplacePrinted,
    /// Steals the target's printed idea ([`printed_idea`]), replacing mine and silencing the source
    /// for this battle. With nothing copyable both units keep their own ideas.
    StealPrinted,
    /// Appends the target's printed idea ([`printed_idea`]) to mine while keeping my own idea,
    /// up to `max_gained` gained ideas; optionally binds the source unit for follow-up triggers.
    AppendPrinted { max_gained: u8, bind_source: bool },
}

/// An open-ended aura: a name, optional charges, and what it does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuraSpec {
    pub name: String,
    /// `None` is permanent. `Some(n)` spends one charge each time the aura is used.
    pub charges: Option<u32>,
    pub hooks: Vec<AuraHook>,
    /// Ends when the unit that added it dies ("while I live"). The same aura added again by
    /// another unit merges: it lasts while any of its owners lives, or for good once any
    /// adder gave it without the limit.
    pub while_alive: bool,
    /// Its rallies act at most once per round.
    pub once_per_round: bool,
}

impl AuraSpec {
    pub fn new(name: impl Into<String>, charges: Option<u32>, hooks: Vec<AuraHook>) -> Self {
        AuraSpec {
            name: name.into(),
            charges,
            hooks,
            while_alive: false,
            once_per_round: false,
        }
    }

    pub fn while_alive(mut self) -> Self {
        self.while_alive = true;
        self
    }

    pub fn once_per_round(mut self) -> Self {
        self.once_per_round = true;
        self
    }
}

/// What an aura does to the units it covers (its lane's stack, or its whole row).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuraHook {
    /// Shield: a strike on a covered unit deals no damage.
    Absorb,
    /// A strike on a covered unit deals `by` less, never below `min` (a blocked strike stays 0).
    Reduce { by: i32, min: i32 },
    /// A covered unit's strikes deal `n` more.
    Empower(i32),
    /// A unit striking a covered unit takes `n` damage back.
    Thorns(i32),
    /// When `when` happens, every covered unit gains PWR and HP.
    Rally { when: AuraWhen, pwr: i32, hp: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuraWhen {
    StartOfRound,
    /// A covered unit dies.
    AllyDeath,
}

/// Doubles an [`AuraSpec`]'s numeric magnitudes (charges and hook values) for Awoken cards.
pub fn double_aura_spec(spec: &AuraSpec) -> AuraSpec {
    let mut out = spec.clone();
    if let Some(c) = out.charges {
        out.charges = Some(c.saturating_mul(2));
    }
    for hook in &mut out.hooks {
        match hook {
            AuraHook::Absorb => {}
            AuraHook::Reduce { by, .. } => *by = by.saturating_mul(2),
            AuraHook::Empower(n) => *n = n.saturating_mul(2),
            AuraHook::Thorns(n) => *n = n.saturating_mul(2),
            AuraHook::Rally { pwr, hp, .. } => {
                *pwr = pwr.saturating_mul(2);
                *hp = hp.saturating_mul(2);
            }
        }
    }
    out
}

/// Default HS BG-style Awoken doubling for a [`UnitSpec`]:
/// doubles PWR, HP, and key numeric effect magnitudes (damage, buffs, Player HP damage/heal,
/// aura charges & hook magnitudes, and summoned unit stats), while preserving strike count
/// so multi-strikers double output rather than quadrupling it.
pub fn double_unit_spec(spec: &UnitSpec) -> UnitSpec {
    let mut out = spec.clone();
    out.pwr = out.pwr.saturating_mul(2);
    out.hp = out.hp.saturating_mul(2);
    for a in &mut out.abilities {
        match &mut a.effect {
            Effect::Damage { amount, .. } => *amount = amount.saturating_mul(2),
            Effect::DamageOppositeAndBelow { front, below } => {
                *front = front.saturating_mul(2);
                *below = below.saturating_mul(2);
            }
            Effect::Buff { pwr, hp, .. } => {
                *pwr = pwr.saturating_mul(2);
                *hp = hp.saturating_mul(2);
            }
            Effect::DamagePlayer { amount, .. } => *amount = amount.saturating_mul(2),
            Effect::DamagePlayerPerDeadAlly { per_dead_ally, max } => {
                *per_dead_ally = per_dead_ally.saturating_mul(2);
                *max = max.saturating_mul(2);
            }
            Effect::HealPlayer { amount, .. } => *amount = amount.saturating_mul(2),
            Effect::DestroyAboveAndEmpower {
                pwr,
                enemy_hp_damage,
            } => {
                *pwr = pwr.saturating_mul(2);
                *enemy_hp_damage = enemy_hp_damage.saturating_mul(2);
            }
            Effect::Summon { unit, .. } => {
                **unit = double_unit_spec(unit);
            }
            Effect::AddLaneAura { aura, .. } | Effect::AddTeamAura { aura, .. } => {
                *aura = double_aura_spec(aura);
            }
            Effect::RechargeFriendlyAuras { charges, .. } => {
                *charges = charges.saturating_mul(2);
            }
            Effect::BoundLeftStrikeDamageOpposite { amount } => {
                *amount = amount.saturating_mul(2);
            }
            Effect::CopyIdea { .. }
            | Effect::DestroySelf
            | Effect::StrikeAgain
            | Effect::ReduceEnemyFaceStrikes { .. }
            | Effect::ThornsUsesMyPwr => {}
        }
    }
    out
}

/// What each side brings: one unit per lane, as placed in prep.
pub type Team = [Option<UnitSpec>; LANES];
/// Pure Mode prep team: arbitrary bottom → top unit stacks per lane.
pub type StackedTeam = [Vec<UnitSpec>; LANES];

// ---------------------------------------------------------------------------------------------
// The trace
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct UnitId(pub u32);

/// A unit as it stood when the event happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitRef {
    pub id: UnitId,
    pub side: Side,
    pub lane: usize,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuraScope {
    Lane { side: Side, lane: usize },
    Team { side: Side },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    Strike,
    Ability,
    Thorns,
    Fatigue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Victory,
    Defeat,
    Draw,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleEvent {
    /// A unit from the teams, before anything happens. `height` 0 is the bottom of the stack.
    Placed {
        unit: UnitRef,
        pwr: i32,
        hp: i32,
    },
    RoundStart {
        round: u32,
        first: Side,
    },
    Fatigue {
        round: u32,
        level: i32,
    },
    Strike {
        attacker: UnitRef,
        target: UnitRef,
        damage: i32,
    },
    /// Pure Mode: an unopposed lane strikes the enemy's Battle HP directly (no diagonal attacks).
    FaceStrike {
        attacker: UnitRef,
        defender: Side,
        damage: i32,
        hp_before: i32,
        hp_after: i32,
    },
    /// Pure Mode: anti-stall fatigue hits Battle HP directly.
    FatigueFace {
        side: Side,
        amount: i32,
        hp_before: i32,
        hp_after: i32,
    },
    /// Pure Mode: a card ability damaged a side's Battle HP directly.
    PlayerDamaged {
        side: Side,
        amount: i32,
        hp_before: i32,
        hp_after: i32,
        source: UnitRef,
    },
    /// Pure Mode: a card ability healed a side's Battle HP.
    PlayerHealed {
        side: Side,
        amount: i32,
        hp_before: i32,
        hp_after: i32,
        source: UnitRef,
    },
    /// A lane or team aura took `prevented` damage off a strike.
    Prevented {
        scope: AuraScope,
        aura: String,
        prevented: i32,
    },
    Damaged {
        unit: UnitRef,
        amount: i32,
        hp_before: i32,
        hp_after: i32,
        cause: Cause,
    },
    /// `STURDY` print mark prevented lethal damage once, leaving the unit at `1 HP`.
    SturdySurvived {
        unit: UnitRef,
        cause: Cause,
    },
    Died {
        unit: UnitRef,
        height: usize,
    },
    /// The top card of a lane died and the card directly below stepped up immediately.
    SteppedUp {
        unit: UnitRef,
        replaced: UnitRef,
    },
    /// A unit's idea line fired (`line` indexes its abilities at that moment).
    Triggered {
        unit: UnitRef,
        trigger: Trigger,
        line: usize,
        inherited_from: Option<String>,
    },
    Buffed {
        unit: UnitRef,
        pwr: i32,
        hp: i32,
        pwr_after: i32,
        hp_after: i32,
    },
    Summoned {
        unit: UnitRef,
        height: usize,
        pwr: i32,
        hp: i32,
        /// Where the inherited idea came from, when it inherited one.
        inherited_from: Option<String>,
        /// Exact source unit id for the inherited idea, when known.
        #[serde(default)]
        inherited_from_id: Option<UnitId>,
        /// Strikes per turn (a Pack Leader's Wolf strikes twice).
        strikes: u32,
    },
    AuraAdded {
        scope: AuraScope,
        aura: String,
        charges_before: Option<u32>,
        charges_after: Option<u32>,
    },
    /// An aura was used; a charged one goes `before → after`.
    AuraUsed {
        scope: AuraScope,
        aura: String,
        charges_before: Option<u32>,
        charges_after: Option<u32>,
    },
    /// An aura ran out of charges and left.
    AuraSpent {
        scope: AuraScope,
        aura: String,
    },
    /// A "while I live" aura left with its last owner.
    AuraEnded {
        scope: AuraScope,
        aura: String,
        owner: UnitRef,
    },
    IdeaCopied {
        unit: UnitRef,
        from: String,
        #[serde(default)]
        from_id: Option<UnitId>,
        lines: usize,
    },
    /// A step hit [`MAX_CHAIN`]; its remaining queued lines were dropped.
    ChainCapped {
        round: u32,
        dropped: usize,
    },
    BattleEnd {
        outcome: Outcome,
        round: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub events: Vec<BattleEvent>,
    pub outcome: Outcome,
    /// The last round played (0 when the battle ended at start of battle).
    pub rounds: u32,
    /// Final per-fight Battle HP `[You, Enemy]`.
    pub battle_hp: [i32; 2],
}

impl Battle {
    /// The trace as Beat Log lines.
    pub fn log(&self) -> Vec<String> {
        self.events.iter().map(|e| e.to_string()).collect()
    }
}

// ---------------------------------------------------------------------------------------------
// The board while fighting
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Unit {
    id: UnitId,
    name: String,
    pwr: i32,
    hp: i32,
    strikes: u32,
    abilities: Vec<Ability>,
    /// `(round, count)` each line fired, for per-round capped lines (parallel to `abilities`).
    fired: Vec<Option<(u32, u32)>>,
    /// How many ideas this unit has gained via `CopyMode::AppendPrinted`.
    gained_ideas: u8,
    /// Unit bound at Start of battle (Battle Mage's copied left ally).
    bound_ally: Option<UnitId>,
    /// Uncopyable Print Mark combat hooks.
    print_marks: PrintMarks,
    /// One-shot guard for `STURDY`: starts `spec.print_marks.sturdy`, flips `false` when triggered.
    sturdy_ready: bool,
}

#[derive(Debug, Clone)]
struct Aura {
    name: String,
    charges: Option<u32>,
    hooks: Vec<AuraHook>,
    /// Which side placed this aura (`friendly` = placed by the lane's own side).
    owner_side: Side,
    /// Units keeping a "while I live" aura up; empty for a lasting one.
    owners: Vec<UnitId>,
    once_per_round: bool,
    fired: Option<u32>,
}

#[derive(Debug, Clone, Default)]
struct Row {
    /// Stacks, bottom → top.
    lanes: [Vec<Unit>; LANES],
    lane_auras: [Vec<Aura>; LANES],
    team_auras: Vec<Aura>,
}

impl Row {
    fn alive(&self) -> bool {
        self.lanes.iter().any(|s| !s.is_empty())
    }
}

/// A unit as it was when its line was queued: enough to act after it dies (including
/// its spatial stack neighbors at the moment of death).
#[derive(Debug, Clone)]
struct Snap {
    r: UnitRef,
    abilities: Vec<Ability>,
    was_top: bool,
    below_ids: Vec<UnitId>,
    above_ids: Vec<UnitId>,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // short-lived queue entries; boxing buys nothing here
enum Job {
    Line {
        source: Snap,
        line: usize,
        ability: Ability,
        trigger: Trigger,
        subject: Option<Snap>,
    },
    Rally {
        scope: AuraScope,
        aura: String,
        pwr: i32,
        hp: i32,
    },
    /// `VOLATILE` print mark: on death, deal 1 damage to the opposite enemy unit (fizzles if absent).
    VolatileBurst {
        source: Snap,
    },
    /// `LEECH` print mark: on kill, restore +1 Expedition/Battle HP (capped at `max_battle_hp`).
    LeechHeal {
        side: Side,
        source: UnitRef,
    },
}

/// The enemy lane a striker in `lane` hits: the opposite lane, else the nearest non-empty one,
/// ties going left. `occupied[l]` says whether enemy lane `l` has a unit.
pub fn pick_target(lane: usize, occupied: &[bool; LANES]) -> Option<usize> {
    if occupied[lane] {
        return Some(lane);
    }
    (1..LANES).find_map(|d| {
        let left = lane.checked_sub(d).filter(|&l| occupied[l]);
        let right = Some(lane + d).filter(|&l| l < LANES && occupied[l]);
        left.or(right)
    })
}

/// Maximum combined non-strike Battle HP damage one team can deal per combat turn (DESIGN.md §5).
pub const MAX_NON_STRIKE_PLAYER_DMG_PER_TURN: i32 = 4;

/// A pre-placed consumable or encounter aura installed before Start of Battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InitialAura {
    pub scope: AuraScope,
    pub owner_side: Side,
    pub spec: AuraSpec,
}

/// Per-side configuration for Outworld Extraction battles (asymmetric carry-over HP + Belt/encounter auras).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutworldBattleSetup {
    /// Starting Battle HP `[You, Enemy]`.
    pub battle_hp: [i32; 2],
    /// Optional per-side heal cap `[You, Enemy]`.
    pub max_battle_hp: [Option<i32>; 2],
    /// Pre-placed consumable Belt auras and encounter auras installed before Start of Battle.
    pub initial_auras: Vec<InitialAura>,
    pub fatigue_round: u32,
    pub max_rounds: u32,
    pub non_strike_player_dmg_cap: Option<i32>,
}

impl Default for OutworldBattleSetup {
    fn default() -> Self {
        Self {
            battle_hp: [20, STARTING_BATTLE_HP],
            max_battle_hp: [Some(20), Some(STARTING_BATTLE_HP)],
            initial_auras: Vec::new(),
            fatigue_round: FATIGUE_ROUND,
            max_rounds: MAX_ROUNDS,
            non_strike_player_dmg_cap: Some(MAX_NON_STRIKE_PLAYER_DMG_PER_TURN),
        }
    }
}

struct Sim {
    rows: [Row; 2],
    events: Vec<BattleEvent>,
    queue: VecDeque<Job>,
    next_id: u32,
    round: u32,
    lost_this_round: i32,
    pure_mode: bool,
    battle_hp: [i32; 2],
    max_battle_hp: [Option<i32>; 2],
    fatigue_round: u32,
    max_rounds: u32,
    non_strike_player_dmg_cap: Option<i32>,
    /// Total allies that died on each side during this battle (`[You, Enemy]`).
    dead_allies: [u32; 2],
    /// Non-strike Battle HP damage dealt to each side this combat turn (`[You, Enemy]`).
    non_strike_player_dmg_this_turn: [i32; 2],
    /// True during Start of battle Sub-phase 0 (Copy/Steal) before Sub-phase 1 runs.
    in_start_of_battle_copy_phase: bool,
}

/// Plays a whole battle. Pure: the same teams always give the same trace.
pub fn fight(you: &Team, enemy: &Team) -> Battle {
    let mut sim = Sim {
        rows: [Row::default(), Row::default()],
        events: Vec::new(),
        queue: VecDeque::new(),
        next_id: 0,
        round: 0,
        lost_this_round: 0,
        pure_mode: false,
        battle_hp: [STARTING_BATTLE_HP; 2],
        max_battle_hp: [Some(STARTING_BATTLE_HP); 2],
        fatigue_round: FATIGUE_ROUND,
        max_rounds: MAX_ROUNDS,
        non_strike_player_dmg_cap: None,
        dead_allies: [0; 2],
        non_strike_player_dmg_this_turn: [0; 2],
        in_start_of_battle_copy_phase: false,
    };
    sim.place(you, enemy);
    sim.run()
}

/// Pure Mode 5-lane battle: default 10 Battle HP per side, arbitrary bottom→top lane stacks,
/// unopposed lanes strike enemy Battle HP directly (no diagonal unit attacks).
pub fn fight_pure(you: &StackedTeam, enemy: &StackedTeam) -> Battle {
    fight_pure_with_config(you, enemy, PureConfig::default())
}

/// Pure Mode 5-lane battle with explicit [`PureConfig`] (configurable Battle HP, fatigue, round cap).
pub fn fight_pure_with_config(
    you: &StackedTeam,
    enemy: &StackedTeam,
    config: PureConfig,
) -> Battle {
    let start_hp = config.starting_battle_hp.max(0);
    let max_hp = config.max_battle_hp.map(|m| m.max(start_hp));
    fight_pure_with_setup(
        you,
        enemy,
        OutworldBattleSetup {
            battle_hp: [start_hp, start_hp],
            max_battle_hp: [max_hp, max_hp],
            initial_auras: Vec::new(),
            fatigue_round: config.fatigue_round,
            max_rounds: config.max_rounds,
            non_strike_player_dmg_cap: config.non_strike_player_dmg_cap,
        },
    )
}

/// Outworld Extraction / Pure Mode 5-lane battle with asymmetric carry-over HP and pre-placed
/// consumable Belt / encounter auras.
pub fn fight_pure_with_setup(
    you: &StackedTeam,
    enemy: &StackedTeam,
    setup: OutworldBattleSetup,
) -> Battle {
    let you_hp = setup.battle_hp[0].max(0);
    let enemy_hp = setup.battle_hp[1].max(0);
    let max_battle_hp = [
        setup.max_battle_hp[0].map(|m| m.max(you_hp)),
        setup.max_battle_hp[1].map(|m| m.max(enemy_hp)),
    ];
    let mut sim = Sim {
        rows: [Row::default(), Row::default()],
        events: Vec::new(),
        queue: VecDeque::new(),
        next_id: 0,
        round: 0,
        lost_this_round: 0,
        pure_mode: true,
        battle_hp: [you_hp, enemy_hp],
        max_battle_hp,
        fatigue_round: setup.fatigue_round.max(1),
        max_rounds: setup.max_rounds.max(1),
        non_strike_player_dmg_cap: setup.non_strike_player_dmg_cap,
        dead_allies: [0; 2],
        non_strike_player_dmg_this_turn: [0; 2],
        in_start_of_battle_copy_phase: false,
    };
    sim.place_stacked(you, enemy);
    for a in setup.initial_auras {
        let mut spec = a.spec;
        spec.while_alive = false;
        sim.add_aura(a.scope, spec, a.owner_side, UnitId(u32::MAX));
    }
    sim.run()
}

impl Sim {
    fn place(&mut self, you: &Team, enemy: &Team) {
        for lane in 0..LANES {
            for (side, team) in [(Side::You, you), (Side::Enemy, enemy)] {
                let Some(spec) = &team[lane] else { continue };
                let unit = self.spawn(spec, Vec::new());
                self.events.push(BattleEvent::Placed {
                    unit: self.unit_ref(side, lane, &unit),
                    pwr: unit.pwr,
                    hp: unit.hp,
                });
                self.rows[side.idx()].lanes[lane].push(unit);
            }
        }
    }

    fn place_stacked(&mut self, you: &StackedTeam, enemy: &StackedTeam) {
        for lane in 0..LANES {
            for (side, team) in [(Side::You, you), (Side::Enemy, enemy)] {
                for spec in &team[lane] {
                    let unit = self.spawn(spec, Vec::new());
                    self.events.push(BattleEvent::Placed {
                        unit: self.unit_ref(side, lane, &unit),
                        pwr: unit.pwr,
                        hp: unit.hp,
                    });
                    self.rows[side.idx()].lanes[lane].push(unit);
                }
            }
        }
    }

    fn spawn(&mut self, spec: &UnitSpec, extra: Vec<Ability>) -> Unit {
        let id = UnitId(self.next_id);
        self.next_id += 1;
        let mut abilities = spec.abilities.clone();
        abilities.extend(extra);
        abilities.truncate(MAX_LINES);
        Unit {
            id,
            name: spec.name.clone(),
            pwr: spec.pwr.max(0),
            hp: spec.hp.max(1),
            strikes: spec.strikes.max(1),
            fired: vec![None; abilities.len()],
            abilities,
            gained_ideas: 0,
            bound_ally: None,
            print_marks: spec.print_marks,
            sturdy_ready: spec.print_marks.sturdy,
        }
    }

    fn run(mut self) -> Battle {
        if let Some(outcome) = self.ended() {
            return self.finish(outcome);
        }
        // Start of battle Sub-phase 0: Copy/Steal resolves before Sub-phase 1 setup effects.
        self.start_of_battle_copy_phase(Side::You);
        if let Some(outcome) = self.ended() {
            return self.finish(outcome);
        }
        // Start of battle Sub-phase 1: all non-copy setup effects (including newly copied ones).
        self.board_triggers(Side::You, Trigger::StartOfBattle);
        if let Some(outcome) = self.ended() {
            return self.finish(outcome);
        }

        let mut first = Side::You;
        let mut fatigue = 0;
        let mut stalled = false;
        for round in 1..=self.max_rounds {
            self.round = round;
            self.lost_this_round = 0;
            if round >= 2 {
                self.non_strike_player_dmg_this_turn = [0; 2];
            }
            self.events.push(BattleEvent::RoundStart { round, first });

            if fatigue > 0 || stalled || round >= self.fatigue_round {
                fatigue += 1;
                self.fatigue(fatigue);
                if let Some(outcome) = self.ended() {
                    return self.finish(outcome);
                }
            }

            self.board_triggers(first, Trigger::StartOfRound);
            if let Some(outcome) = self.ended() {
                return self.finish(outcome);
            }

            for lane in 0..LANES {
                for side in [first, first.other()] {
                    self.beat(side, lane);
                    if let Some(outcome) = self.ended() {
                        return self.finish(outcome);
                    }
                }
            }

            stalled = self.lost_this_round == 0;
            first = first.other();
        }
        self.finish(Outcome::Draw)
    }

    fn ended(&self) -> Option<Outcome> {
        if self.pure_mode {
            return match (self.battle_hp[0] <= 0, self.battle_hp[1] <= 0) {
                (false, false) => None,
                (false, true) => Some(Outcome::Victory),
                (true, false) => Some(Outcome::Defeat),
                (true, true) => Some(Outcome::Draw),
            };
        }
        match (self.rows[0].alive(), self.rows[1].alive()) {
            (true, true) => None,
            (true, false) => Some(Outcome::Victory),
            (false, true) => Some(Outcome::Defeat),
            (false, false) => Some(Outcome::Draw),
        }
    }

    fn finish(mut self, outcome: Outcome) -> Battle {
        self.events.push(BattleEvent::BattleEnd {
            outcome,
            round: self.round,
        });
        Battle {
            events: self.events,
            outcome,
            rounds: self.round,
            battle_hp: self.battle_hp,
        }
    }

    // --- lookups -----------------------------------------------------------------------------

    fn unit_ref(&self, side: Side, lane: usize, u: &Unit) -> UnitRef {
        UnitRef {
            id: u.id,
            side,
            lane,
            name: u.name.clone(),
        }
    }

    fn snap(&self, side: Side, lane: usize, u: &Unit) -> Snap {
        let stack = &self.rows[side.idx()].lanes[lane];
        let pos = stack.iter().position(|x| x.id == u.id);
        let (was_top, below_ids, above_ids) = match pos {
            Some(h) => (
                h + 1 == stack.len(),
                stack[..h].iter().map(|x| x.id).collect(),
                stack[h + 1..].iter().map(|x| x.id).collect(),
            ),
            None => (true, Vec::new(), Vec::new()),
        };
        Snap {
            r: self.unit_ref(side, lane, u),
            abilities: u.abilities.clone(),
            was_top,
            below_ids,
            above_ids,
        }
    }

    /// Where a living unit is: (side, lane, height).
    fn find(&self, id: UnitId) -> Option<(Side, usize, usize)> {
        for side in [Side::You, Side::Enemy] {
            for (lane, stack) in self.rows[side.idx()].lanes.iter().enumerate() {
                if let Some(h) = stack.iter().position(|u| u.id == id) {
                    return Some((side, lane, h));
                }
            }
        }
        None
    }

    fn unit(&self, id: UnitId) -> Option<&Unit> {
        let (side, lane, h) = self.find(id)?;
        Some(&self.rows[side.idx()].lanes[lane][h])
    }

    fn unit_mut(&mut self, id: UnitId) -> Option<&mut Unit> {
        let (side, lane, h) = self.find(id)?;
        Some(&mut self.rows[side.idx()].lanes[lane][h])
    }

    fn top(&self, side: Side, lane: usize) -> Option<&Unit> {
        self.rows[side.idx()].lanes[lane].last()
    }

    fn occupied(&self, side: Side) -> [bool; LANES] {
        std::array::from_fn(|l| !self.rows[side.idx()].lanes[l].is_empty())
    }

    /// The enemy top a unit in (`side`, `lane`) would strike.
    /// In Pure Mode, opposite is strictly straight across (no diagonal unit attacks).
    fn opposite(&self, side: Side, lane: usize) -> Option<UnitId> {
        let foe = side.other();
        if self.pure_mode {
            return self.top(foe, lane).map(|u| u.id);
        }
        let l = pick_target(lane, &self.occupied(foe))?;
        self.top(foe, l).map(|u| u.id)
    }

    fn auras_mut(&mut self, scope: AuraScope) -> &mut Vec<Aura> {
        match scope {
            AuraScope::Lane { side, lane } => &mut self.rows[side.idx()].lane_auras[lane],
            AuraScope::Team { side } => &mut self.rows[side.idx()].team_auras,
        }
    }

    fn auras(&self, scope: AuraScope) -> &Vec<Aura> {
        match scope {
            AuraScope::Lane { side, lane } => &self.rows[side.idx()].lane_auras[lane],
            AuraScope::Team { side } => &self.rows[side.idx()].team_auras,
        }
    }

    // --- triggers ----------------------------------------------------------------------------

    /// Start of battle Sub-phase 0: resolves Copy/Steal ideas before Sub-phase 1 setup effects,
    /// removing coin-flip asymmetry (DESIGN.md §5).
    fn start_of_battle_copy_phase(&mut self, first: Side) {
        self.in_start_of_battle_copy_phase = true;
        for lane in 0..LANES {
            for side in [first, first.other()] {
                let units: Vec<Snap> = self.rows[side.idx()].lanes[lane]
                    .iter()
                    .map(|u| self.snap(side, lane, u))
                    .collect();
                for s in units {
                    for (line, ability) in s.abilities.iter().enumerate() {
                        if ability.trigger == Trigger::StartOfBattle
                            && matches!(ability.effect, Effect::CopyIdea { .. })
                        {
                            self.queue.push_back(Job::Line {
                                source: s.clone(),
                                line,
                                ability: ability.clone(),
                                trigger: Trigger::StartOfBattle,
                                subject: None,
                            });
                        }
                    }
                }
            }
        }
        self.resolve();
        self.in_start_of_battle_copy_phase = false;
    }

    /// Queues every line on the board for `trigger` in board order, then resolves the queue.
    fn board_triggers(&mut self, first: Side, trigger: Trigger) {
        for lane in 0..LANES {
            for side in [first, first.other()] {
                if trigger == Trigger::StartOfRound {
                    self.queue_rallies(AuraScope::Lane { side, lane }, AuraWhen::StartOfRound);
                }
                let units: Vec<Snap> = self.rows[side.idx()].lanes[lane]
                    .iter()
                    .map(|u| self.snap(side, lane, u))
                    .collect();
                for s in units {
                    self.queue_lines(&s, trigger, None);
                }
            }
        }
        if trigger == Trigger::StartOfRound {
            for side in [first, first.other()] {
                self.queue_rallies(AuraScope::Team { side }, AuraWhen::StartOfRound);
            }
        }
        self.resolve();
    }

    fn queue_lines(&mut self, source: &Snap, trigger: Trigger, subject: Option<&Snap>) {
        let round = self.round.max(1);
        for (line, ability) in source.abilities.iter().enumerate() {
            if trigger == Trigger::StartOfBattle
                && !self.in_start_of_battle_copy_phase
                && matches!(ability.effect, Effect::CopyIdea { .. })
            {
                // Copy/Steal StartOfBattle lines already ran in Sub-phase 0.
                continue;
            }
            let in_window = ability.rounds.is_none_or(|(a, b)| (a..=b).contains(&round))
                && ability
                    .specific_rounds
                    .is_none_or(|pair| pair.contains(&round));
            if ability.trigger == trigger && in_window {
                self.queue.push_back(Job::Line {
                    source: source.clone(),
                    line,
                    ability: ability.clone(),
                    trigger,
                    subject: subject.cloned(),
                });
            }
        }
    }

    fn queue_rallies(&mut self, scope: AuraScope, when: AuraWhen) {
        let jobs: Vec<Job> = self
            .auras(scope)
            .iter()
            .flat_map(|a| {
                a.hooks.iter().filter_map(move |h| match *h {
                    AuraHook::Rally { when: w, pwr, hp } if w == when => Some(Job::Rally {
                        scope,
                        aura: a.name.clone(),
                        pwr,
                        hp,
                    }),
                    _ => None,
                })
            })
            .collect();
        self.queue.extend(jobs);
    }

    /// Resolves queued lines first in, first out, at most [`MAX_CHAIN`] of them.
    fn resolve(&mut self) {
        let mut done = 0;
        while let Some(job) = self.queue.pop_front() {
            if done == MAX_CHAIN {
                let dropped = self.queue.len() + 1;
                self.queue.clear();
                self.events.push(BattleEvent::ChainCapped {
                    round: self.round,
                    dropped,
                });
                return;
            }
            done += 1;
            match job {
                Job::Line {
                    source,
                    line,
                    ability,
                    trigger,
                    subject,
                } => self.run_line(source, line, ability, trigger, subject),
                Job::Rally {
                    scope,
                    aura,
                    pwr,
                    hp,
                } => self.run_rally(scope, &aura, pwr, hp),
                Job::VolatileBurst { source } => {
                    if let Some(target_id) = self.opposite(source.r.side, source.r.lane) {
                        self.hurt(target_id, 1, Cause::Ability);
                    }
                }
                Job::LeechHeal { side, source } => {
                    self.heal_player(side, 1, source);
                }
            }
        }
    }

    fn condition_met(
        &self,
        cond: Condition,
        live: Option<(Side, usize, usize)>,
        source: &Snap,
        side: Side,
        lane: usize,
    ) -> bool {
        match cond {
            Condition::Always => true,
            Condition::WhileBuried => match live {
                Some((s, l, h)) => h + 1 < self.rows[s.idx()].lanes[l].len(),
                None => !source.was_top,
            },
            Condition::WhileTop => match live {
                Some((s, l, h)) => h + 1 == self.rows[s.idx()].lanes[l].len(),
                None => source.was_top,
            },
            Condition::WhileUnopposed => self.top(side.other(), lane).is_none(),
            Condition::WhileLaneHasAura => !self.rows[side.idx()].lane_auras[lane].is_empty(),
        }
    }

    fn resolve_targets(
        &self,
        to: Target,
        live: Option<(Side, usize, usize)>,
        source: &Snap,
        side: Side,
        lane: usize,
        subject: Option<&Snap>,
    ) -> Vec<UnitId> {
        let stack = &self.rows[side.idx()].lanes[lane];
        match to {
            Target::Me => live.map(|_| source.r.id).into_iter().collect(),
            Target::Subject => subject
                .map(|s| s.r.id)
                .filter(|&id| self.find(id).is_some())
                .into_iter()
                .collect(),
            Target::Opposite => self.opposite(side, lane).into_iter().collect(),
            Target::OppositeBelow => {
                let foe_stack = &self.rows[side.other().idx()].lanes[lane];
                if foe_stack.len() >= 2 {
                    vec![foe_stack[foe_stack.len() - 2].id]
                } else {
                    Vec::new()
                }
            }
            Target::OppositeLane => self.rows[side.other().idx()].lanes[lane]
                .iter()
                .map(|u| u.id)
                .collect(),
            Target::Left => lane
                .checked_sub(1)
                .and_then(|l| self.top(side, l))
                .map(|u| u.id)
                .into_iter()
                .collect(),
            Target::Right => (lane + 1 < LANES)
                .then(|| self.top(side, lane + 1).map(|u| u.id))
                .flatten()
                .into_iter()
                .collect(),
            Target::LeftLane => lane
                .checked_sub(1)
                .map(|l| {
                    self.rows[side.idx()].lanes[l]
                        .iter()
                        .map(|u| u.id)
                        .collect()
                })
                .unwrap_or_default(),
            Target::RightLane => {
                if lane + 1 < LANES {
                    self.rows[side.idx()].lanes[lane + 1]
                        .iter()
                        .map(|u| u.id)
                        .collect()
                } else {
                    Vec::new()
                }
            }
            Target::AdjacentTops => {
                let mut out = Vec::with_capacity(2);
                if let Some(l) = lane.checked_sub(1)
                    && let Some(u) = self.top(side, l)
                {
                    out.push(u.id);
                }
                if lane + 1 < LANES
                    && let Some(u) = self.top(side, lane + 1)
                {
                    out.push(u.id);
                }
                out
            }
            Target::AdjacentLanes => {
                let mut out = Vec::new();
                if let Some(l) = lane.checked_sub(1) {
                    out.extend(self.rows[side.idx()].lanes[l].iter().map(|u| u.id));
                }
                if lane + 1 < LANES {
                    out.extend(self.rows[side.idx()].lanes[lane + 1].iter().map(|u| u.id));
                }
                out
            }
            Target::Above => match live {
                Some((_, _, h)) => stack.get(h + 1).map(|u| u.id).into_iter().collect(),
                None => source
                    .above_ids
                    .iter()
                    .copied()
                    .find(|&id| self.find(id).is_some())
                    .into_iter()
                    .collect(),
            },
            Target::Below => match live {
                Some((_, _, h)) => h
                    .checked_sub(1)
                    .and_then(|i| stack.get(i))
                    .map(|u| u.id)
                    .into_iter()
                    .collect(),
                None => source
                    .below_ids
                    .iter()
                    .rev()
                    .copied()
                    .find(|&id| self.find(id).is_some())
                    .into_iter()
                    .collect(),
            },
            Target::AllAbove => match live {
                Some((_, _, h)) => stack[h + 1..].iter().map(|u| u.id).collect(),
                None => source
                    .above_ids
                    .iter()
                    .copied()
                    .filter(|&id| self.find(id).is_some())
                    .collect(),
            },
            Target::AllBelow => match live {
                Some((_, _, h)) => stack[..h].iter().map(|u| u.id).collect(),
                None => source
                    .below_ids
                    .iter()
                    .copied()
                    .filter(|&id| self.find(id).is_some())
                    .collect(),
            },
            Target::TopOfMyLane => stack.last().map(|u| u.id).into_iter().collect(),
            Target::MyLane => stack.iter().map(|u| u.id).collect(),
            Target::OtherAlliesInMyLane => stack
                .iter()
                .filter(|u| u.id != source.r.id)
                .map(|u| u.id)
                .collect(),
            Target::OtherAllies => self.rows[side.idx()]
                .lanes
                .iter()
                .flatten()
                .filter(|u| u.id != source.r.id)
                .map(|u| u.id)
                .collect(),
            Target::MyTeam => self.rows[side.idx()]
                .lanes
                .iter()
                .flatten()
                .map(|u| u.id)
                .collect(),
            Target::EnemyTops => (0..LANES)
                .filter_map(|l| self.top(side.other(), l).map(|u| u.id))
                .collect(),
        }
    }

    fn run_line(
        &mut self,
        source: Snap,
        line: usize,
        ability: Ability,
        trigger: Trigger,
        subject: Option<Snap>,
    ) {
        // A living source acts from where it stands now; a dead one (OnDeath / OnTakeDamage)
        // acts from where it fell.
        let live = self.find(source.r.id);
        if live.is_none() && !matches!(trigger, Trigger::OnDeath | Trigger::OnTakeDamage) {
            return;
        }
        let (side, lane) = live.map_or((source.r.side, source.r.lane), |(s, l, _)| (s, l));
        if !self.condition_met(ability.condition, live, &source, side, lane) {
            return;
        }
        if live.is_some() {
            let limit_round = self.round.max(1);
            let u = self.unit_mut(source.r.id).expect("live");
            // A line the unit no longer has (its idea was replaced) fizzles.
            if u.abilities.get(line) != Some(&ability) {
                return;
            }
            if let Some(cap) = ability.round_cap() {
                let count = match u.fired[line] {
                    Some((r, n)) if r == limit_round => n,
                    _ => 0,
                };
                if count >= cap {
                    return;
                }
                u.fired[line] = Some((limit_round, count + 1));
            }
        }
        let me = UnitRef {
            side,
            lane,
            ..source.r.clone()
        };
        self.events.push(BattleEvent::Triggered {
            unit: me.clone(),
            trigger,
            line,
            inherited_from: ability.inherited_from.clone(),
        });

        match ability.effect {
            Effect::Damage { to, amount } => {
                let ids = self.resolve_targets(to, live, &source, side, lane, subject.as_ref());
                for id in ids {
                    self.hurt(id, amount, Cause::Ability);
                }
            }
            Effect::DamageOppositeAndBelow { front, below } => {
                let foe_stack = &self.rows[side.other().idx()].lanes[lane];
                let front_id = foe_stack.last().map(|u| u.id);
                let below_id = if foe_stack.len() >= 2 {
                    Some(foe_stack[foe_stack.len() - 2].id)
                } else {
                    None
                };
                if let Some(id) = front_id {
                    self.hurt(id, front, Cause::Ability);
                }
                if let Some(id) = below_id {
                    self.hurt(id, below, Cause::Ability);
                }
            }
            Effect::Buff { to, pwr, hp } => {
                let ids = self.resolve_targets(to, live, &source, side, lane, subject.as_ref());
                for id in ids {
                    self.buff(id, pwr, hp);
                }
            }
            Effect::DamagePlayer { to, amount } => {
                let target_side = match to {
                    TeamPlace::Mine => side,
                    TeamPlace::Theirs => side.other(),
                };
                self.damage_player(target_side, amount, me);
            }
            Effect::DamagePlayerPerDeadAlly { per_dead_ally, max } => {
                let dead = self.dead_allies[side.idx()] as i32;
                let amount = (dead * per_dead_ally).min(max);
                if amount > 0 {
                    self.damage_player(side.other(), amount, me);
                }
            }
            Effect::HealPlayer { to, amount } => {
                let target_side = match to {
                    TeamPlace::Mine => side,
                    TeamPlace::Theirs => side.other(),
                };
                self.heal_player(target_side, amount, me);
            }
            Effect::DestroyAboveAndEmpower {
                pwr,
                enemy_hp_damage,
            } => {
                if let Some((s, l, h)) = self.find(me.id)
                    && h + 1 < self.rows[s.idx()].lanes[l].len()
                {
                    self.die(s, l, h + 1);
                    if self.find(me.id).is_some() {
                        self.buff(me.id, pwr, 0);
                    }
                    if enemy_hp_damage > 0 {
                        self.damage_player(side.other(), enemy_hp_damage, me);
                    }
                }
            }
            Effect::DestroySelf => {
                if let Some((s, l, h)) = self.find(me.id) {
                    self.die(s, l, h);
                }
            }
            Effect::StrikeAgain => {
                if self.ended().is_none() && self.top(side, lane).map(|u| u.id) == Some(me.id) {
                    self.single_strike(side, lane, me.id);
                }
            }
            Effect::Summon { unit, inherit, at } => {
                let from = subject.as_ref().unwrap_or(&source);
                let idea = match inherit {
                    Inherit::No => Vec::new(),
                    Inherit::Any => inherited(&from.abilities, &from.r.name),
                    Inherit::Printed => inherited(printed_idea(&from.abilities), &from.r.name),
                };
                let Some((target_lane, insert_at)) = (match at {
                    SummonAt::MyLane => Some((lane, None)),
                    SummonAt::SubjectLane => {
                        Some((subject.as_ref().map_or(lane, |s| s.r.lane), None))
                    }
                    SummonAt::LeftLane => lane.checked_sub(1).map(|l| (l, None)),
                    SummonAt::RightLane => (lane + 1 < LANES).then_some((lane + 1, None)),
                    SummonAt::BelowMe => {
                        let idx = live.map_or(0, |(_, _, h)| h);
                        Some((lane, Some(idx)))
                    }
                }) else {
                    return;
                };
                let origin = idea.first().and_then(|a| a.inherited_from.clone());
                let new = self.spawn(&unit, idea);
                let stack = &mut self.rows[side.idx()].lanes[target_lane];
                let height = match insert_at {
                    Some(idx) => {
                        let h = idx.min(stack.len());
                        stack.insert(h, new);
                        h
                    }
                    None => {
                        let h = stack.len();
                        stack.push(new);
                        h
                    }
                };
                let spawned_ref = self.unit_ref(
                    side,
                    target_lane,
                    &self.rows[side.idx()].lanes[target_lane][height],
                );
                let (pwr, hp, strikes) = {
                    let u = &self.rows[side.idx()].lanes[target_lane][height];
                    (u.pwr, u.hp, u.strikes)
                };
                let origin_id = origin.as_ref().map(|_| from.r.id);
                self.events.push(BattleEvent::Summoned {
                    unit: spawned_ref,
                    height,
                    pwr,
                    hp,
                    inherited_from: origin,
                    inherited_from_id: origin_id,
                    strikes,
                });
                let snap = self.snap(
                    side,
                    target_lane,
                    &self.rows[side.idx()].lanes[target_lane][height],
                );
                if inherit == Inherit::Printed {
                    self.queue_lines(&snap, Trigger::StartOfBattle, None);
                }
            }
            Effect::AddLaneAura { aura, place } => {
                let scopes = self.resolve_lane_places(side, lane, place, subject.as_ref());
                for scope in scopes {
                    self.add_aura(scope, aura.clone(), side, me.id);
                }
            }
            Effect::RechargeFriendlyAuras {
                charges,
                place,
                all_lanes,
            } => {
                let lanes_to_hit: Vec<usize> = if all_lanes {
                    (0..LANES).collect()
                } else {
                    self.resolve_lane_places(side, lane, place, subject.as_ref())
                        .into_iter()
                        .filter_map(|s| match s {
                            AuraScope::Lane {
                                side: s_side,
                                lane: l,
                            } if s_side == side => Some(l),
                            _ => None,
                        })
                        .collect()
                };
                for target_lane in lanes_to_hit {
                    let scope = AuraScope::Lane {
                        side,
                        lane: target_lane,
                    };
                    let mut updates = Vec::new();
                    for a in &mut self.rows[side.idx()].lane_auras[target_lane] {
                        if a.owner_side == side
                            && let Some(cur) = a.charges
                        {
                            let next = cur.saturating_add(charges);
                            a.charges = Some(next);
                            updates.push((a.name.clone(), Some(cur), Some(next)));
                        }
                    }
                    for (aura_name, before, after) in updates {
                        self.events.push(BattleEvent::AuraAdded {
                            scope,
                            aura: aura_name,
                            charges_before: before,
                            charges_after: after,
                        });
                    }
                }
            }
            Effect::AddTeamAura { aura, place } => {
                let at = match place {
                    TeamPlace::Mine => side,
                    TeamPlace::Theirs => side.other(),
                };
                self.add_aura(AuraScope::Team { side: at }, aura, side, me.id);
            }
            Effect::ReduceEnemyFaceStrikes { .. } | Effect::ThornsUsesMyPwr => {}
            Effect::BoundLeftStrikeDamageOpposite { amount } => {
                let bound = self.unit(me.id).and_then(|u| u.bound_ally);
                if let (Some(bound_id), Some(subj)) = (bound, subject.as_ref())
                    && subj.r.id == bound_id
                    && let Some(target_id) = self.opposite(side, lane)
                {
                    self.hurt(target_id, amount, Cause::Ability);
                }
            }
            Effect::CopyIdea { from, mode } => {
                if live.is_none() {
                    return;
                }
                let from = match from {
                    Target::Subject => subject.clone(),
                    other => self
                        .resolve_targets(other, live, &source, side, lane, subject.as_ref())
                        .first()
                        .and_then(|&id| {
                            let (s, l, h) = self.find(id)?;
                            Some(self.snap(s, l, &self.rows[s.idx()].lanes[l][h]))
                        }),
                };
                let Some(from) = from else { return };
                match mode {
                    CopyMode::ReplacePrinted | CopyMode::StealPrinted => {
                        let copied = inherited(printed_idea(&from.abilities), &from.r.name);
                        if copied.is_empty() {
                            return;
                        }
                        if mode == CopyMode::StealPrinted
                            && let Some(victim) = self.unit_mut(from.r.id)
                        {
                            victim.abilities.clear();
                            victim.fired.clear();
                        }
                        let lines = copied.len().min(MAX_LINES);
                        let Some(u) = self.unit_mut(me.id) else {
                            return;
                        };
                        u.abilities = copied.into_iter().take(lines).collect();
                        u.fired = vec![None; lines];
                        let snap = self.snap(side, lane, self.unit(me.id).expect("live"));
                        self.events.push(BattleEvent::IdeaCopied {
                            unit: me,
                            from: from.r.name,
                            from_id: Some(from.r.id),
                            lines,
                        });
                        if !self.in_start_of_battle_copy_phase {
                            self.queue_lines(&snap, Trigger::StartOfBattle, None);
                        }
                    }
                    CopyMode::AppendPrinted {
                        max_gained,
                        bind_source,
                    } => {
                        let already = self.unit(me.id).map_or(u8::MAX, |u| u.gained_ideas);
                        if already >= max_gained {
                            return;
                        }
                        let copied = inherited(printed_idea(&from.abilities), &from.r.name);
                        if copied.is_empty() {
                            return;
                        }
                        let Some(u) = self.unit_mut(me.id) else {
                            return;
                        };
                        let start_idx = u.abilities.len();
                        let room = MAX_LINES.saturating_sub(start_idx);
                        let lines = copied.len().min(room);
                        if lines == 0 {
                            return;
                        }
                        u.abilities.extend(copied.into_iter().take(lines));
                        u.fired.resize(u.abilities.len(), None);
                        u.gained_ideas = u.gained_ideas.saturating_add(1);
                        if bind_source {
                            u.bound_ally = Some(from.r.id);
                        }
                        let snap = self.snap(side, lane, self.unit(me.id).expect("live"));
                        self.events.push(BattleEvent::IdeaCopied {
                            unit: me,
                            from: from.r.name,
                            from_id: Some(from.r.id),
                            lines,
                        });
                        if !self.in_start_of_battle_copy_phase {
                            for idx in start_idx..start_idx + lines {
                                if let Some(ab) = snap.abilities.get(idx)
                                    && ab.trigger == Trigger::StartOfBattle
                                {
                                    self.queue.push_back(Job::Line {
                                        source: snap.clone(),
                                        line: idx,
                                        ability: ab.clone(),
                                        trigger: Trigger::StartOfBattle,
                                        subject: None,
                                    });
                                }
                            }
                        }
                    }
                    CopyMode::Append => {
                        let copied = inherited(&from.abilities, &from.r.name);
                        let Some(u) = self.unit_mut(me.id) else {
                            return;
                        };
                        let room = MAX_LINES.saturating_sub(u.abilities.len());
                        let lines = copied.len().min(room);
                        u.abilities.extend(copied.into_iter().take(lines));
                        u.fired.resize(u.abilities.len(), None);
                        self.events.push(BattleEvent::IdeaCopied {
                            unit: me,
                            from: from.r.name,
                            from_id: Some(from.r.id),
                            lines,
                        });
                    }
                }
            }
        }
    }

    fn resolve_lane_places(
        &self,
        side: Side,
        lane: usize,
        place: LanePlace,
        subject: Option<&Snap>,
    ) -> Vec<AuraScope> {
        match place {
            LanePlace::Mine => vec![AuraScope::Lane { side, lane }],
            LanePlace::Opposite => vec![AuraScope::Lane {
                side: side.other(),
                lane,
            }],
            LanePlace::OppositeAndRight => {
                let foe = side.other();
                let mut out = vec![AuraScope::Lane { side: foe, lane }];
                if lane + 1 < LANES {
                    out.push(AuraScope::Lane {
                        side: foe,
                        lane: lane + 1,
                    });
                }
                out
            }
            LanePlace::Left => lane
                .checked_sub(1)
                .map(|l| AuraScope::Lane { side, lane: l })
                .into_iter()
                .collect(),
            LanePlace::Right => (lane + 1 < LANES)
                .then_some(AuraScope::Lane {
                    side,
                    lane: lane + 1,
                })
                .into_iter()
                .collect(),
            LanePlace::Adjacent => {
                let mut out = Vec::with_capacity(2);
                if let Some(l) = lane.checked_sub(1) {
                    out.push(AuraScope::Lane { side, lane: l });
                }
                if lane + 1 < LANES {
                    out.push(AuraScope::Lane {
                        side,
                        lane: lane + 1,
                    });
                }
                out
            }
            LanePlace::SubjectLane => {
                let l = subject.as_ref().map_or(lane, |s| s.r.lane);
                vec![AuraScope::Lane { side, lane: l }]
            }
            LanePlace::AttackerLane => match subject {
                Some(s) => vec![AuraScope::Lane {
                    side: s.r.side,
                    lane: s.r.lane,
                }],
                None => vec![AuraScope::Lane {
                    side: side.other(),
                    lane,
                }],
            },
        }
    }

    fn run_rally(&mut self, scope: AuraScope, aura: &str, pwr: i32, hp: i32) {
        if !self.auras(scope).iter().any(|a| a.name == aura) {
            return;
        }
        let ids: Vec<UnitId> = match scope {
            AuraScope::Lane { side, lane } => self.rows[side.idx()].lanes[lane]
                .iter()
                .map(|u| u.id)
                .collect(),
            AuraScope::Team { side } => self.rows[side.idx()]
                .lanes
                .iter()
                .flatten()
                .map(|u| u.id)
                .collect(),
        };
        // A rally on an empty lane waits for a unit instead of wasting a charge.
        if ids.is_empty() {
            return;
        }
        let round = self.round.max(1);
        let a = self
            .auras_mut(scope)
            .iter_mut()
            .find(|a| a.name == aura)
            .expect("checked above");
        if a.once_per_round {
            if a.fired == Some(round) {
                return;
            }
            a.fired = Some(round);
        }
        self.use_aura(scope, aura);
        for id in ids {
            self.buff(id, pwr, hp);
        }
    }

    // --- auras -------------------------------------------------------------------------------

    /// Adds an aura, or merges it into the same-named one already there: charges stack, a
    /// permanent aura stays one aura (two Captains give one Armor), stronger hooks win, owners pool.
    fn add_aura(&mut self, scope: AuraScope, spec: AuraSpec, owner_side: Side, by: UnitId) {
        let auras = self.auras_mut(scope);
        let (before, after) = match auras.iter_mut().find(|a| a.name == spec.name) {
            Some(a) => {
                let before = a.charges;
                a.charges = match (a.charges, spec.charges) {
                    (Some(x), Some(y)) => Some(x + y),
                    _ => None,
                };
                for (existing, incoming) in a.hooks.iter_mut().zip(spec.hooks.iter()) {
                    match (existing, incoming) {
                        (
                            AuraHook::Reduce { by: b1, min: m1 },
                            AuraHook::Reduce { by: b2, min: m2 },
                        ) => {
                            *b1 = (*b1).max(*b2);
                            *m1 = (*m1).min(*m2);
                        }
                        (AuraHook::Empower(n1), AuraHook::Empower(n2)) => *n1 = (*n1).max(*n2),
                        (AuraHook::Thorns(n1), AuraHook::Thorns(n2)) => *n1 = (*n1).max(*n2),
                        (
                            AuraHook::Rally {
                                when: w1,
                                pwr: p1,
                                hp: h1,
                            },
                            AuraHook::Rally {
                                when: w2,
                                pwr: p2,
                                hp: h2,
                            },
                        ) if w1 == w2 => {
                            *p1 = (*p1).max(*p2);
                            *h1 = (*h1).max(*h2);
                        }
                        _ => {}
                    }
                }
                if !spec.while_alive {
                    a.owners.clear();
                } else if !a.owners.is_empty() && !a.owners.contains(&by) {
                    a.owners.push(by);
                }
                (before, a.charges)
            }
            None => {
                auras.push(Aura {
                    name: spec.name.clone(),
                    charges: spec.charges,
                    hooks: spec.hooks,
                    owner_side,
                    owners: if spec.while_alive {
                        vec![by]
                    } else {
                        Vec::new()
                    },
                    once_per_round: spec.once_per_round,
                    fired: None,
                });
                (Some(0).filter(|_| spec.charges.is_some()), spec.charges)
            }
        };
        self.events.push(BattleEvent::AuraAdded {
            scope,
            aura: spec.name,
            charges_before: before,
            charges_after: after,
        });
    }

    /// Spends one charge of a charged aura (`1 → 0`), removing it at 0.
    fn use_aura(&mut self, scope: AuraScope, name: &str) {
        let (before, after, spent, owner_side) = {
            let auras = self.auras_mut(scope);
            let Some(i) = auras.iter().position(|a| a.name == name) else {
                return;
            };
            let owner_side = auras[i].owner_side;
            let before = auras[i].charges;
            let after = before.map(|c| c.saturating_sub(1));
            auras[i].charges = after;
            let spent = after == Some(0);
            if spent {
                auras.remove(i);
            }
            (before, after, spent, owner_side)
        };
        self.events.push(BattleEvent::AuraUsed {
            scope,
            aura: name.to_string(),
            charges_before: before,
            charges_after: after,
        });
        if spent {
            self.events.push(BattleEvent::AuraSpent {
                scope,
                aura: name.to_string(),
            });
        }
        // Friendly lane aura fired hook (e.g., Grovekeeper): only fires for auras placed by this side.
        if let AuraScope::Lane { side, lane } = scope
            && owner_side == side
        {
            let units: Vec<Snap> = self.rows[side.idx()].lanes[lane]
                .iter()
                .map(|u| self.snap(side, lane, u))
                .collect();
            for u in units {
                self.queue_lines(&u, Trigger::OnFriendlyLaneAuraFired, None);
            }
        }
    }

    /// The scopes covering a unit in (side, lane): its lane's auras, then its team's.
    fn cover(side: Side, lane: usize) -> [AuraScope; 2] {
        [AuraScope::Lane { side, lane }, AuraScope::Team { side }]
    }

    // --- damage and death ---------------------------------------------------------------------

    fn buff(&mut self, id: UnitId, pwr: i32, hp: i32) {
        let Some((side, lane, _)) = self.find(id) else {
            return;
        };
        let u = self.unit_mut(id).expect("found");
        u.pwr = (u.pwr + pwr).max(0);
        u.hp = (u.hp + hp).max(1);
        let (pwr_after, hp_after) = (u.pwr, u.hp);
        let unit = self.unit_ref(side, lane, self.unit(id).expect("found"));
        self.events.push(BattleEvent::Buffed {
            unit,
            pwr,
            hp,
            pwr_after,
            hp_after,
        });
    }

    fn damage_player(&mut self, side: Side, amount: i32, source: UnitRef) {
        let mut amount = amount.max(0);
        if amount == 0 {
            return;
        }
        if let Some(cap) = self.non_strike_player_dmg_cap {
            let cap_left = (cap - self.non_strike_player_dmg_this_turn[side.idx()]).max(0);
            amount = amount.min(cap_left);
            if amount == 0 {
                return;
            }
            self.non_strike_player_dmg_this_turn[side.idx()] += amount;
        }
        let hp_before = self.battle_hp[side.idx()];
        let hp_after = (hp_before - amount).max(0);
        self.battle_hp[side.idx()] = hp_after;
        self.lost_this_round += hp_before - hp_after;
        self.events.push(BattleEvent::PlayerDamaged {
            side,
            amount,
            hp_before,
            hp_after,
            source,
        });
    }

    fn heal_player(&mut self, side: Side, amount: i32, source: UnitRef) {
        let amount = amount.max(0);
        if amount == 0 {
            return;
        }
        // Lethal settles before queued healing (DESIGN.md §5).
        if self.pure_mode && self.ended().is_some() {
            return;
        }
        let hp_before = self.battle_hp[side.idx()];
        if hp_before <= 0 {
            return;
        }
        let mut hp_after = hp_before + amount;
        if let Some(cap) = self.max_battle_hp[side.idx()] {
            hp_after = hp_after.min(cap);
        }
        self.battle_hp[side.idx()] = hp_after;
        self.events.push(BattleEvent::PlayerHealed {
            side,
            amount: hp_after - hp_before,
            hp_before,
            hp_after,
            source,
        });
    }

    fn hurt(&mut self, id: UnitId, amount: i32, cause: Cause) {
        let Some((side, lane, height)) = self.find(id) else {
            return;
        };
        let amount = amount.max(0);
        let u = &mut self.rows[side.idx()].lanes[lane][height];
        let hp_before = u.hp;
        let raw_after = (u.hp - amount).max(0);
        let sturdy_saved = amount > 0 && raw_after == 0 && u.sturdy_ready;
        if sturdy_saved {
            u.sturdy_ready = false;
            u.hp = 1;
        } else {
            u.hp = raw_after;
        }
        let hp_after = u.hp;
        let dealt = hp_before - hp_after;
        self.lost_this_round += dealt;
        let snap = self.snap(side, lane, &self.rows[side.idx()].lanes[lane][height]);
        self.events.push(BattleEvent::Damaged {
            unit: snap.r.clone(),
            amount,
            hp_before,
            hp_after,
            cause,
        });
        if sturdy_saved {
            self.events.push(BattleEvent::SturdySurvived {
                unit: snap.r.clone(),
                cause,
            });
        }
        if dealt > 0 {
            self.queue_lines(&snap, Trigger::OnTakeDamage, Some(&snap));
        }
        if hp_after == 0 {
            self.die(side, lane, height);
        }
    }

    fn die(&mut self, side: Side, lane: usize, height: usize) {
        let stack = &self.rows[side.idx()].lanes[lane];
        let was_top = height + 1 == stack.len();
        let below_ids: Vec<UnitId> = stack[..height].iter().map(|u| u.id).collect();
        let above_ids: Vec<UnitId> = stack[height + 1..].iter().map(|u| u.id).collect();
        let dead = self.rows[side.idx()].lanes[lane].remove(height);
        self.dead_allies[side.idx()] = self.dead_allies[side.idx()].saturating_add(1);
        let snap = Snap {
            r: self.unit_ref(side, lane, &dead),
            abilities: dead.abilities.clone(),
            was_top,
            below_ids,
            above_ids,
        };
        self.events.push(BattleEvent::Died {
            unit: snap.r.clone(),
            height,
        });
        self.end_owned_auras(&snap.r);
        self.queue_lines(&snap, Trigger::OnDeath, Some(&snap));
        if dead.print_marks.volatile {
            self.queue.push_back(Job::VolatileBurst {
                source: snap.clone(),
            });
        }

        // If the top card died, the card directly below steps up immediately.
        if was_top && let Some(new_top) = self.rows[side.idx()].lanes[lane].last() {
            let stepped = self.snap(side, lane, new_top);
            self.events.push(BattleEvent::SteppedUp {
                unit: stepped.r.clone(),
                replaced: snap.r.clone(),
            });
            self.queue_lines(&stepped, Trigger::OnStepUp, Some(&snap));
        }

        let allies: Vec<Snap> = (0..LANES)
            .flat_map(|l| self.rows[side.idx()].lanes[l].iter().map(move |u| (l, u)))
            .map(|(l, u)| self.snap(side, l, u))
            .collect();
        for ally in allies {
            self.queue_lines(&ally, Trigger::AllyDeath, Some(&snap));
            self.queue_lines(&ally, Trigger::AnyDeath, Some(&snap));
        }
        for scope in Self::cover(side, lane) {
            self.queue_rallies(scope, AuraWhen::AllyDeath);
        }
        let foes: Vec<Snap> = (0..LANES)
            .flat_map(|l| {
                self.rows[side.other().idx()].lanes[l]
                    .iter()
                    .map(move |u| (l, u))
            })
            .map(|(l, u)| self.snap(side.other(), l, u))
            .collect();
        for foe in foes {
            self.queue_lines(&foe, Trigger::EnemyDeath, Some(&snap));
            self.queue_lines(&foe, Trigger::AnyDeath, Some(&snap));
        }
    }

    /// Ends the "while I live" auras whose last owner just died.
    fn end_owned_auras(&mut self, dead: &UnitRef) {
        let mut scopes = vec![
            AuraScope::Team { side: Side::You },
            AuraScope::Team { side: Side::Enemy },
        ];
        for side in [Side::You, Side::Enemy] {
            scopes.extend((0..LANES).map(|lane| AuraScope::Lane { side, lane }));
        }
        for scope in scopes {
            let mut ended = Vec::new();
            self.auras_mut(scope).retain_mut(|a| {
                if !a.owners.contains(&dead.id) {
                    return true;
                }
                a.owners.retain(|&o| o != dead.id);
                if a.owners.is_empty() {
                    ended.push(a.name.clone());
                    return false;
                }
                true
            });
            for aura in ended {
                self.events.push(BattleEvent::AuraEnded {
                    scope,
                    aura,
                    owner: dead.clone(),
                });
            }
        }
    }

    fn fatigue(&mut self, level: i32) {
        self.events.push(BattleEvent::Fatigue {
            round: self.round,
            level,
        });
        let tops: Vec<UnitId> = (0..LANES)
            .flat_map(|l| [Side::You, Side::Enemy].map(|s| self.top(s, l).map(|u| u.id)))
            .flatten()
            .collect();
        for id in tops {
            self.hurt(id, level, Cause::Fatigue);
        }
        if self.pure_mode {
            for side in [Side::You, Side::Enemy] {
                let hp_before = self.battle_hp[side.idx()];
                let hp_after = (hp_before - level).max(0);
                self.battle_hp[side.idx()] = hp_after;
                self.lost_this_round += hp_before - hp_after;
                self.events.push(BattleEvent::FatigueFace {
                    side,
                    amount: level,
                    hp_before,
                    hp_after,
                });
            }
        }
        self.resolve();
    }

    // --- a beat ------------------------------------------------------------------------------

    /// The top unit of (side, lane) takes its strikes. Each strike resolves its triggers
    /// before the next.
    fn beat(&mut self, side: Side, lane: usize) {
        let Some(attacker) = self.top(side, lane) else {
            return;
        };
        let (id, strikes) = (attacker.id, attacker.strikes);
        for _ in 0..strikes {
            // Stop if it died or something was summoned on top of it.
            if self.top(side, lane).map(|u| u.id) != Some(id) {
                return;
            }
            if !self.single_strike(side, lane, id) {
                return;
            }
            self.resolve();
            if self.ended().is_some() {
                return;
            }
        }
    }

    /// Runs one strike from `(side, lane)` unit `id` (shared by `beat` and `Effect::StrikeAgain`).
    fn single_strike(&mut self, side: Side, lane: usize, id: UnitId) -> bool {
        if self.pure_mode {
            // 0-PWR units (e.g., Dragon Egg 0/2) do not attempt strikes unless empowered above 0.
            let raw_pwr = self.unit(id).map_or(0, |u| u.pwr);
            let pos_empower: i32 = Self::cover(side, lane)
                .into_iter()
                .flat_map(|scope| self.auras(scope).iter())
                .flat_map(|a| a.hooks.iter())
                .filter_map(|h| match *h {
                    AuraHook::Empower(n) if n > 0 => Some(n),
                    _ => None,
                })
                .sum();
            if raw_pwr + pos_empower <= 0 {
                return false;
            }
            if let Some(target_id) = self.top(side.other(), lane).map(|u| u.id) {
                self.strike(side, lane, id, target_id);
            } else {
                self.face_strike(side, lane, id);
            }
            true
        } else {
            let Some(target_id) = self.opposite(side, lane) else {
                return false;
            };
            self.strike(side, lane, id, target_id);
            true
        }
    }

    /// Queues neighbor/above strike-attempt reactions (`AboveStrikes`, `LeftStrikes`, `RightStrikes`).
    fn queue_strike_attempt_reactions(&mut self, side: Side, lane: usize, striker_snap: &Snap) {
        // Buried units below the striker in its lane hear AboveStrikes (bottom → top).
        let below: Vec<Snap> = self.rows[side.idx()].lanes[lane]
            .iter()
            .filter(|u| u.id != striker_snap.r.id)
            .map(|u| self.snap(side, lane, u))
            .collect();
        for u in below {
            self.queue_lines(&u, Trigger::AboveStrikes, Some(striker_snap));
        }
        // Units in lane - 1 hear RightStrikes (striker is immediately to their right).
        if let Some(left_lane) = lane.checked_sub(1) {
            let neighbors: Vec<Snap> = self.rows[side.idx()].lanes[left_lane]
                .iter()
                .map(|u| self.snap(side, left_lane, u))
                .collect();
            for u in neighbors {
                self.queue_lines(&u, Trigger::RightStrikes, Some(striker_snap));
            }
        }
        // Units in lane + 1 hear LeftStrikes (striker is immediately to their left).
        if lane + 1 < LANES {
            let right_lane = lane + 1;
            let neighbors: Vec<Snap> = self.rows[side.idx()].lanes[right_lane]
                .iter()
                .map(|u| self.snap(side, right_lane, u))
                .collect();
            for u in neighbors {
                self.queue_lines(&u, Trigger::LeftStrikes, Some(striker_snap));
            }
        }
    }

    fn apply_attacker_empowers(&mut self, side: Side, lane: usize, mut damage: i32) -> i32 {
        for scope in Self::cover(side, lane) {
            let used: Vec<(String, i32)> = self
                .auras(scope)
                .iter()
                .filter_map(|a| {
                    let n: i32 = a
                        .hooks
                        .iter()
                        .map(|h| if let AuraHook::Empower(n) = h { *n } else { 0 })
                        .sum();
                    (n != 0).then(|| (a.name.clone(), n))
                })
                .collect();
            for (name, n) in used {
                damage += n;
                self.use_aura(scope, &name);
            }
        }
        damage.max(0)
    }

    /// Triggers `◈ THORNS` on `(def_side, def_lane)` against `attacker_id` (works even on empty lanes!).
    /// Respects Awoken Druid's `ThornsUsesMyPwr` passive and fires `OnThornsHit` reactions.
    fn trigger_thorns(&mut self, attacker_id: UnitId, striker_snap: &Snap, def_side: Side, def_lane: usize) {
        let mut total_thorns = 0i32;
        let lane_thorns_pwr: Option<i32> = self.rows[def_side.idx()].lanes[def_lane]
            .iter()
            .filter(|u| {
                u.abilities
                    .iter()
                    .any(|a| matches!(a.effect, Effect::ThornsUsesMyPwr))
            })
            .map(|u| u.pwr)
            .max();

        for scope in Self::cover(def_side, def_lane) {
            let names: Vec<String> = self.auras(scope).iter().map(|a| a.name.clone()).collect();
            for name in names {
                let Some(a) = self.auras(scope).iter().find(|a| a.name == name) else {
                    continue;
                };
                let base_t: i32 = a
                    .hooks
                    .iter()
                    .filter_map(|h| match *h {
                        AuraHook::Thorns(n) => Some(n),
                        _ => None,
                    })
                    .sum();
                if base_t > 0 {
                    let dmg = match (scope, lane_thorns_pwr) {
                        (AuraScope::Lane { .. }, Some(p)) => p.max(0),
                        _ => base_t,
                    };
                    total_thorns += dmg;
                    self.use_aura(scope, &name);
                }
            }
        }
        if total_thorns > 0 {
            self.hurt(attacker_id, total_thorns, Cause::Thorns);
            let lane_units: Vec<Snap> = self.rows[def_side.idx()].lanes[def_lane]
                .iter()
                .map(|u| self.snap(def_side, def_lane, u))
                .collect();
            for u in lane_units {
                self.queue_lines(&u, Trigger::OnThornsHit, Some(striker_snap));
            }
        }
    }

    fn face_strike(&mut self, side: Side, lane: usize, id: UnitId) {
        let foe = side.other();
        let striker_unit = self.unit(id).expect("attacker");
        let striker_honed = striker_unit.print_marks.honed;
        let striker_snap = self.snap(side, lane, striker_unit);
        // 1. Strike-attempt reactions (Bannerman, Battle Mage's bound ally, AboveStrikes).
        self.queue_strike_attempt_reactions(side, lane, &striker_snap);
        // 2. Attacker empowers / ◈ HEX (−2 dmg, min 0).
        let base_pwr = self.unit(id).map_or(0, |u| u.pwr);
        let mut damage = self.apply_attacker_empowers(side, lane, base_pwr);
        // 3. ◈ THORNS retaliates even on empty lanes!
        self.trigger_thorns(id, &striker_snap, foe, lane);

        if damage == 0 {
            return;
        }
        // `HONED` print mark: +1 direct face damage on positive unopposed face strikes.
        if striker_honed {
            damage += 1;
        }
        // 4. Awoken Captain / Runeguard passive: positive enemy face strikes deal `by` less (min 1).
        let face_reduce: i32 = self.rows[foe.idx()]
            .lanes
            .iter()
            .flatten()
            .flat_map(|u| u.abilities.iter())
            .filter_map(|a| match a.effect {
                Effect::ReduceEnemyFaceStrikes { by } => Some(by),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        if face_reduce > 0 {
            damage = (damage - face_reduce).max(1);
        }

        let hp_before = self.battle_hp[foe.idx()];
        let hp_after = (hp_before - damage).max(0);
        self.battle_hp[foe.idx()] = hp_after;
        self.lost_this_round += hp_before - hp_after;
        self.events.push(BattleEvent::FaceStrike {
            attacker: striker_snap.r.clone(),
            defender: foe,
            damage,
            hp_before,
            hp_after,
        });
        if let Some((s, l, h)) = self.find(striker_snap.r.id) {
            let live_striker = self.snap(s, l, &self.rows[s.idx()].lanes[l][h]);
            self.queue_lines(&live_striker, Trigger::OnFaceStrike, None);
        }
    }

    fn strike(&mut self, side: Side, lane: usize, id: UnitId, target_id: UnitId) {
        let (_, t_lane, _) = self.find(target_id).expect("target is on the board");
        let foe = side.other();
        let striker_unit = self.unit(id).expect("attacker");
        let striker_leech = striker_unit.print_marks.leech;
        let striker_snap = self.snap(side, lane, striker_unit);

        // 1. Strike-attempt reactions (Bannerman, Battle Mage's bound ally, AboveStrikes).
        self.queue_strike_attempt_reactions(side, lane, &striker_snap);

        // 2. Attacker's empowering / Hex auras.
        let base_pwr = self.unit(id).expect("attacker").pwr;
        let mut damage = self.apply_attacker_empowers(side, lane, base_pwr);

        let target = self.unit_ref(foe, t_lane, self.unit(target_id).expect("target"));
        self.events.push(BattleEvent::Strike {
            attacker: striker_snap.r.clone(),
            target: target.clone(),
            damage,
        });

        // 3. ◈ THORNS retaliates on any incoming strike (attacker death cancels remaining strikes).
        self.trigger_thorns(id, &striker_snap, foe, t_lane);

        // 4. Defender's Shield & Armor auras (0-damage strikes spend no Shield and fire no block/Armor).
        if damage > 0 {
            for scope in Self::cover(foe, t_lane) {
                let names: Vec<String> = self.auras(scope).iter().map(|a| a.name.clone()).collect();
                for name in names {
                    let Some(a) = self.auras(scope).iter().find(|a| a.name == name) else {
                        continue;
                    };
                    let before = damage;
                    let mut used = false;
                    let mut shield_blocked = false;
                    let mut armor_reduced = false;
                    for hook in a.hooks.clone() {
                        match hook {
                            AuraHook::Absorb if damage > 0 => {
                                damage = 0;
                                used = true;
                                shield_blocked = true;
                            }
                            AuraHook::Reduce { by, min } if damage > min => {
                                damage = (damage - by).max(min);
                                used = true;
                                armor_reduced = true;
                            }
                            _ => {}
                        }
                    }
                    if before > damage {
                        self.events.push(BattleEvent::Prevented {
                            scope,
                            aura: name.clone(),
                            prevented: before - damage,
                        });
                    }
                    if used {
                        self.use_aura(scope, &name);
                    }
                    if shield_blocked {
                        let lane_units: Vec<Snap> = self.rows[foe.idx()].lanes[t_lane]
                            .iter()
                            .map(|u| self.snap(foe, t_lane, u))
                            .collect();
                        for u in lane_units {
                            self.queue_lines(
                                &u,
                                Trigger::OnShieldBlock { team_wide: false },
                                Some(&striker_snap),
                            );
                        }
                        let team_units: Vec<Snap> = (0..LANES)
                            .flat_map(|l| {
                                self.rows[foe.idx()].lanes[l]
                                    .iter()
                                    .map(move |u| (l, u))
                            })
                            .map(|(l, u)| self.snap(foe, l, u))
                            .collect();
                        for u in team_units {
                            self.queue_lines(
                                &u,
                                Trigger::OnShieldBlock { team_wide: true },
                                Some(&striker_snap),
                            );
                        }
                    }
                    if armor_reduced {
                        let team_units: Vec<Snap> = (0..LANES)
                            .flat_map(|l| {
                                self.rows[foe.idx()].lanes[l]
                                    .iter()
                                    .map(move |u| (l, u))
                            })
                            .map(|(l, u)| self.snap(foe, l, u))
                            .collect();
                        for u in team_units {
                            self.queue_lines(&u, Trigger::OnArmorReduce, Some(&striker_snap));
                        }
                    }
                }
            }
        }

        let target_was_alive = self.find(target_id).is_some();
        self.hurt(target_id, damage, Cause::Strike);
        let target_killed = target_was_alive && self.find(target_id).is_none();

        let subject = self
            .find(target_id)
            .map(|(s, l, h)| self.snap(s, l, &self.rows[s.idx()].lanes[l][h]))
            .unwrap_or(Snap {
                r: target,
                abilities: Vec::new(),
                was_top: true,
                below_ids: Vec::new(),
                above_ids: Vec::new(),
            });

        // 5. Unit-strike & On-kill triggers (only on positive landed strike damage in Pure Mode).
        if (!self.pure_mode || damage > 0)
            && let Some((s, l, h)) = self.find(striker_snap.r.id)
        {
            let live_striker = self.snap(s, l, &self.rows[s.idx()].lanes[l][h]);
            self.queue_lines(&live_striker, Trigger::OnStrike, Some(&subject));
            if damage > 0 && target_killed {
                self.queue_lines(&live_striker, Trigger::OnKill, Some(&subject));
                if striker_leech {
                    self.queue.push_back(Job::LeechHeal {
                        side,
                        source: live_striker.r.clone(),
                    });
                }
            }
        } else if damage > 0 && target_killed && striker_leech {
            // Even if Thorns killed the striker on the same beat, its killing blow still triggers LEECH.
            self.queue.push_back(Job::LeechHeal {
                side,
                source: striker_snap.r.clone(),
            });
        }
    }
}

/// `lines` marked as inherited from `from` (a line keeps the card it first came from).
#[doc(hidden)]
pub fn inherited(lines: &[Ability], from: &str) -> Vec<Ability> {
    lines
        .iter()
        .map(|a| Ability {
            inherited_from: a.inherited_from.clone().or_else(|| Some(from.to_string())),
            ..a.clone()
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Beat Log lines
// ---------------------------------------------------------------------------------------------

impl fmt::Display for UnitRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.side.label(), self.lane + 1, self.name)
    }
}

impl fmt::Display for AuraScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuraScope::Lane { side, lane } => write!(f, "{} lane {}", side.label(), lane + 1),
            AuraScope::Team { side } => write!(f, "{} team", side.label()),
        }
    }
}

fn charges(c: Option<u32>) -> String {
    c.map_or("∞".to_string(), |n| n.to_string())
}

impl fmt::Display for BattleEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use BattleEvent::*;
        match self {
            Placed { unit, pwr, hp } => write!(f, "{unit} takes the field {pwr}/{hp}"),
            RoundStart { round, first } => {
                write!(f, "— Round {round} · {} first —", first.label())
            }
            Fatigue { level, .. } => write!(f, "Fatigue {level}: every top unit takes {level}"),
            Strike {
                attacker,
                target,
                damage,
            } => write!(f, "{attacker} strikes {target} for {damage}"),
            FaceStrike {
                attacker,
                defender,
                damage,
                hp_before,
                hp_after,
            } => write!(
                f,
                "{attacker} strikes {} HP for {damage} ({hp_before} → {hp_after})",
                defender.label()
            ),
            FatigueFace {
                side,
                amount,
                hp_before,
                hp_after,
            } => write!(
                f,
                "Fatigue hits {} HP for {amount} ({hp_before} → {hp_after})",
                side.label()
            ),
            PlayerDamaged {
                side,
                amount,
                hp_before,
                hp_after,
                source,
            } => write!(
                f,
                "{source} deals {amount} damage to {} HP ({hp_before} → {hp_after})",
                side.label()
            ),
            PlayerHealed {
                side,
                amount,
                hp_before,
                hp_after,
                source,
            } => write!(
                f,
                "{source} heals {} HP by {amount} ({hp_before} → {hp_after})",
                side.label()
            ),
            Prevented {
                scope,
                aura,
                prevented,
            } => write!(f, "{aura} on {scope} stops {prevented}"),
            Damaged {
                unit,
                amount,
                hp_before,
                hp_after,
                cause,
            } => write!(
                f,
                "{unit} takes {amount} ({cause:?}): HP {hp_before} → {hp_after}"
            ),
            SturdySurvived { unit, cause } => {
                write!(f, "{unit} survives lethal ({cause:?}) at 1 HP (STURDY)")
            }
            Died { unit, .. } => write!(f, "{unit} dies"),
            SteppedUp { unit, replaced } => {
                write!(f, "{unit} steps up after {} falls", replaced.name)
            }
            Triggered {
                unit,
                trigger,
                line,
                inherited_from,
            } => {
                write!(f, "{unit}: {trigger:?} (line {})", line + 1)?;
                match inherited_from {
                    Some(from) => write!(f, " ↳ from {from}"),
                    None => Ok(()),
                }
            }
            Buffed {
                unit,
                pwr_after,
                hp_after,
                ..
            } => write!(f, "{unit} is now {pwr_after}/{hp_after}"),
            Summoned {
                unit,
                height,
                pwr,
                hp,
                inherited_from,
                strikes,
                ..
            } => {
                write!(
                    f,
                    "{unit} {pwr}/{hp} is summoned on top (stack {})",
                    height + 1
                )?;
                if *strikes > 1 {
                    write!(f, ", strikes {strikes}×")?;
                }
                match inherited_from {
                    Some(from) => write!(f, " with {from}'s idea"),
                    None => Ok(()),
                }
            }
            AuraAdded {
                scope,
                aura,
                charges_before,
                charges_after,
            } => write!(
                f,
                "{aura} added to {scope}: ×{} → ×{}",
                charges(*charges_before),
                charges(*charges_after)
            ),
            AuraUsed {
                scope,
                aura,
                charges_before,
                charges_after,
            } => match (charges_before, charges_after) {
                (Some(b), Some(a)) => write!(f, "{aura} on {scope}: {b} → {a}"),
                _ => write!(f, "{aura} on {scope} acts"),
            },
            AuraSpent { scope, aura } => write!(f, "{aura} on {scope} is spent"),
            AuraEnded { scope, aura, owner } => {
                write!(f, "{aura} on {scope} ends with {}", owner.name)
            }
            IdeaCopied {
                unit, from, lines, ..
            } => {
                write!(f, "{unit} copies {lines} line(s) of {from}'s idea")
            }
            ChainCapped { dropped, .. } => {
                write!(f, "Chain limit: {dropped} more trigger(s) fizzle")
            }
            BattleEnd { outcome, round } => write!(f, "{outcome:?} after round {round}"),
        }
    }
}

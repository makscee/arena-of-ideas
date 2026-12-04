//! Pure Mode 12-round run rules, economy, shop, Tier Budget, stub Awaken/Fusion/Discover,
//! locked 24h Daily Champion, blind R1–R11 ghosts, and Top-3 Contenders stub (games#26 / #27).
//!
//! Pure Rust, no Bevy — unit-tested directly and consumed by `board.rs` / `hud.rs`.

use crate::{
    battle::{self, AuraSpec, Effect, StackedTeam, UnitSpec},
    cards::{
        Ability, AuraId, CardColor, CardDef, Effect as CardEffect, Limit, Tier, Trigger,
        foundation_cards,
    },
    layout::LANES,
};

pub const MAX_ROUNDS: u32 = 12;
pub const STARTING_RUN_LIVES: u8 = 3;
pub const STARTING_BATTLE_HP: i32 = battle::STARTING_BATTLE_HP;
pub const MAX_HAND: usize = 10;
pub const SHOP_SLOTS: usize = 5;
pub const BUY_COST: u32 = 3;
pub const SELL_VALUE: u32 = 1;
pub const REROLL_COST: u32 = 1;

/// HS BG-style gold curve: 4g on Round 1, +1g/round up to 10g on Rounds 7–12.
pub fn round_gold(round: u32) -> u32 {
    (3 + round.clamp(1, MAX_ROUNDS)).min(10)
}

/// Round-scaling Tier Budget: 2★ on Round 1, +1★/round up to 12★ on Rounds 11–12.
pub fn tier_budget(round: u32) -> u32 {
    (round.clamp(1, MAX_ROUNDS) + 1).min(12)
}

/// Automatic Shop Tier unlocks by round: T1 R1–R2, T2 R3–R5, T3 R6–R8, T4 R9–R12.
pub fn unlocked_shop_tier(round: u32) -> u8 {
    match round.clamp(1, MAX_ROUNDS) {
        1..=2 => 1,
        3..=5 => 2,
        6..=8 => 3,
        _ => 4,
    }
}

/// Next `(tier, unlock_round)` milestone, if any remains.
pub fn next_shop_tier_unlock(round: u32) -> Option<(u8, u32)> {
    match round {
        0..=2 => Some((2, 3)),
        3..=5 => Some((3, 6)),
        6..=8 => Some((4, 9)),
        _ => None,
    }
}

pub fn tier_num(tier: Tier) -> u8 {
    match tier {
        Tier::One => 1,
        Tier::Two => 2,
        Tier::Three => 3,
    }
}

pub fn tier_roman(n: u8) -> &'static str {
    match n {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        _ => "?",
    }
}

/// Base Tier Budget cost (`★`) of a card. Awoken cards keep their base Tier cost.
pub fn tier_cost(tier: Tier) -> u32 {
    u32::from(tier_num(tier))
}

/// Pure Mode's stub card catalog: the 12 foundation cards untouched (`0..12`), plus one
/// Tier II stub dual-color fusion (`Knight × Archer → Vanguard Bow`) so T1×T1→T2 fusion
/// works in the Round 1–12 walk alongside the two Tier III foundation fusions.
pub fn pure_card_defs() -> Vec<CardDef> {
    let mut defs = foundation_cards();
    defs.push(CardDef {
        name: "Vanguard Bow",
        tier: Tier::Two,
        primary: CardColor::Gold,
        secondary: Some(CardColor::Crimson),
        lineage: Some("KNIGHT × ARCHER"),
        idea_text: "[t:Start of battle:] Add [la:Shield ×2] to my lane and deal [d:2 damage] to the opposite enemy.",
        abilities: const {
            &[
                Ability {
                    trigger: Trigger::StartOfBattle,
                    limit: Limit::Unlimited,
                    effect: CardEffect::AddLaneAura {
                        aura: AuraId::Shield,
                        charges: 2,
                    },
                },
                Ability {
                    trigger: Trigger::StartOfBattle,
                    limit: Limit::Unlimited,
                    effect: CardEffect::DamageOppositeEnemy { amount: 2 },
                },
            ]
        },
        pwr: 3,
        hp: 4,
        author: "by @maks (stub)",
        recipe_id: "knight",
        paper_seed: 24.1,
    });
    defs
}

/// Highest base (non-fusion) tier currently present in the card pool.
pub fn max_shop_pool_tier(defs: &[CardDef]) -> u8 {
    defs.iter()
        .filter(|d| !d.is_combined())
        .map(|d| tier_num(d.tier))
        .max()
        .unwrap_or(1)
}

/// Effective Shop Tier for rolling offers (automatic unlock capped by available base pool).
pub fn effective_shop_tier(defs: &[CardDef], round: u32) -> u8 {
    unlocked_shop_tier(round).min(max_shop_pool_tier(defs))
}

/// Indices into `defs` that are eligible for the shop at `round`.
/// Dual-color fusions are Fusion-only and never appear raw in the shop.
pub fn shop_pool_indices(defs: &[CardDef], round: u32) -> Vec<usize> {
    let cap = effective_shop_tier(defs, round);
    defs.iter()
        .enumerate()
        .filter(|(_, d)| !d.is_combined() && tier_num(d.tier) <= cap)
        .map(|(i, _)| i)
        .collect()
}

/// Converts a card def into an engine `UnitSpec`, doubling key stats & effect numbers when Awoken.
pub fn unit_spec_for(def: &CardDef, awoken: bool) -> UnitSpec {
    let mut spec = def.unit_spec();
    if !awoken {
        return spec;
    }
    spec.name = format!("★ {}", spec.name);
    spec.pwr *= 2;
    spec.hp *= 2;
    for a in &mut spec.abilities {
        match &mut a.effect {
            Effect::Damage { amount, .. } => *amount *= 2,
            Effect::Buff { pwr, hp, .. } => {
                *pwr *= 2;
                *hp *= 2;
            }
            Effect::AddLaneAura {
                aura: AuraSpec { charges: Some(c), .. },
                ..
            } => *c *= 2,
            Effect::Summon { unit, .. } => {
                unit.pwr *= 2;
                unit.hp *= 2;
            }
            _ => {}
        }
    }
    spec
}

// ---------------------------------------------------------------------------
// Curated stub Fusion graph
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FusionRecipe {
    pub parent_a: &'static str,
    pub parent_b: &'static str,
    pub result: &'static str,
    /// `max(parent_a.tier, parent_b.tier) + 1`.
    pub result_tier: u8,
}

pub const CURATED_FUSIONS: [FusionRecipe; 3] = [
    FusionRecipe {
        parent_a: "Knight",
        parent_b: "Archer",
        result: "Vanguard Bow",
        result_tier: 2,
    },
    FusionRecipe {
        parent_a: "Beastmaster",
        parent_b: "Dual Wielder",
        result: "Pack Leader",
        result_tier: 3,
    },
    FusionRecipe {
        parent_a: "Mimic",
        parent_b: "Necromancer",
        result: "Lich",
        result_tier: 3,
    },
];

pub fn lookup_fusion(a: &str, b: &str) -> Option<&'static FusionRecipe> {
    CURATED_FUSIONS.iter().find(|r| {
        (r.parent_a == a && r.parent_b == b) || (r.parent_a == b && r.parent_b == a)
    })
}

/// Known fusion partners for `name`: returns `(partner_name, result_name)`.
pub fn fusion_partners_for(name: &str) -> Vec<(&'static str, &'static str)> {
    CURATED_FUSIONS
        .iter()
        .filter_map(|r| {
            if r.parent_a == name {
                Some((r.parent_b, r.result))
            } else if r.parent_b == name {
                Some((r.parent_a, r.result))
            } else {
                None
            }
        })
        .collect()
}

/// Fusion tier rule: `max(tier_a, tier_b) + 1`.
#[allow(dead_code)] // verified in unit tests & consumed by Slice 3 engine
pub fn fusion_tier(a: Tier, b: Tier) -> u8 {
    tier_num(a).max(tier_num(b)) + 1
}

// ---------------------------------------------------------------------------
// Shop offers, Discover 1-of-3, and Undiscovered-pair Pitch hook
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShopOffer {
    pub def_idx: usize,
    pub sold: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoverReason {
    Awaken {
        card_name: String,
        from_tier: u8,
    },
    Fusion {
        card_name: String,
        fusion_tier: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverPrompt {
    pub reason: DiscoverReason,
    /// Target tier (`T+1` on Awaken, `F` on Fusion).
    pub target_tier: u8,
    /// Actual pool-capped tier rolled from.
    pub rolled_tier: u8,
    pub choices: [usize; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchPrompt {
    pub parent_a: String,
    pub parent_b: String,
    pub pitched: bool,
}

fn next_u64(state: &mut u64) -> u64 {
    let mut x = (*state).max(0x9e37_79b9_7f4a_7c15);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

/// Rolls `SHOP_SLOTS` shop offerings for `round` deterministically.
pub fn roll_shop(defs: &[CardDef], round: u32, rng: &mut u64) -> Vec<ShopOffer> {
    let pool = shop_pool_indices(defs, round);
    if pool.is_empty() {
        return Vec::new();
    }
    let mut offers = Vec::with_capacity(SHOP_SLOTS);
    for _ in 0..SHOP_SLOTS {
        let pick = pool[(next_u64(rng) as usize) % pool.len()];
        offers.push(ShopOffer {
            def_idx: pick,
            sold: false,
        });
    }
    offers
}

/// Builds a Discover 1-of-3 reward prompt for `target_tier`, capped at available base pool.
pub fn build_discover(
    defs: &[CardDef],
    reason: DiscoverReason,
    target_tier: u8,
    rng: &mut u64,
) -> DiscoverPrompt {
    let pool_cap = max_shop_pool_tier(defs);
    let rolled_tier = target_tier.clamp(1, pool_cap);
    let mut exact: Vec<usize> = defs
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.is_combined() && tier_num(d.tier) == rolled_tier)
        .map(|(i, _)| i)
        .collect();
    if exact.len() < 3 {
        for (i, d) in defs.iter().enumerate() {
            if !d.is_combined() && !exact.contains(&i) {
                exact.push(i);
            }
        }
    }
    // Fisher-Yates shuffle prefix of 3 distinct choices.
    let mut choices = [0usize; 3];
    for (slot, dst) in choices.iter_mut().enumerate() {
        let rem = exact.len().saturating_sub(slot);
        if rem > 0 {
            let pick = slot + (next_u64(rng) as usize) % rem;
            exact.swap(slot, pick);
            *dst = exact[slot];
        }
    }
    DiscoverPrompt {
        reason,
        target_tier,
        rolled_tier,
        choices,
    }
}

// ---------------------------------------------------------------------------
// Locked 24h Daily Champion, Blind R1–R11 Ghosts & Top-3 Contenders Stub
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostUnit {
    pub def_idx: usize,
    pub awoken: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostBoard {
    pub name: String,
    pub subtitle: String,
    pub round: u32,
    /// Bottom → top stacks per lane.
    pub lanes: [Vec<GhostUnit>; LANES],
}

impl GhostBoard {
    #[allow(dead_code)] // verified in unit tests & HUD
    pub fn budget_used(&self, defs: &[CardDef]) -> u32 {
        self.lanes
            .iter()
            .flatten()
            .map(|u| tier_cost(defs[u.def_idx].tier))
            .sum()
    }

    pub fn to_stacked_team(&self, defs: &[CardDef]) -> StackedTeam {
        std::array::from_fn(|l| {
            self.lanes[l]
                .iter()
                .map(|u| unit_spec_for(&defs[u.def_idx], u.awoken))
                .collect()
        })
    }
}

fn def_idx_by_name(defs: &[CardDef], name: &str) -> usize {
    defs.iter()
        .position(|d| d.name == name)
        .unwrap_or(0)
}

fn gu(defs: &[CardDef], name: &str, awoken: bool) -> GhostUnit {
    GhostUnit {
        def_idx: def_idx_by_name(defs, name),
        awoken,
    }
}

/// Locked 24h Daily Champion snapshot (inspectable from Round 1, faced on Round 12).
/// Budget = 12★ (`1+3 + 2 + 2+3 + 1 = 12★`). Leaves Lane 5 open as a readable counter angle.
pub fn daily_champion(defs: &[CardDef]) -> GhostBoard {
    GhostBoard {
        name: "Archon Mira".into(),
        subtitle: "Today's Champion · Locked 24h · Round 12 Crown Fight".into(),
        round: MAX_ROUNDS,
        lanes: [
            // Bottom -> Top: Awoken Knight (1★) shielded below Pack Leader (3★)
            vec![gu(defs, "Knight", true), gu(defs, "Pack Leader", false)],
            // Awoken Captain (2★)
            vec![gu(defs, "Captain", true)],
            // Bottom -> Top: Necromancer (2★) protected below Lich (3★)
            vec![gu(defs, "Necromancer", false), gu(defs, "Lich", false)],
            // Awoken Archer (1★)
            vec![gu(defs, "Archer", true)],
            // Open lane — inspectable counter opportunity!
            vec![],
        ],
    }
}

/// Deterministic blind same-round ghost for Rounds 1–11 (and Today's Champion on Round 12).
pub fn opponent_for_round(defs: &[CardDef], round: u32) -> GhostBoard {
    let r = round.clamp(1, MAX_ROUNDS);
    if r == MAX_ROUNDS {
        return daily_champion(defs);
    }
    let (name, lanes): (&str, [Vec<(&str, bool)>; LANES]) = match r {
        1 => (
            "Ghost · Squire Orin",
            [vec![("Knight", false)], vec![], vec![("Archer", false)], vec![], vec![]],
        ),
        2 => (
            "Ghost · Scout Vex",
            [
                vec![("Knight", false)],
                vec![("Dragon Egg", false)],
                vec![],
                vec![("Dual Wielder", false)],
                vec![],
            ],
        ),
        3 => (
            "Ghost · Warden Talia",
            [
                vec![("Knight", false), ("Dual Wielder", false)],
                vec![],
                vec![("Captain", false)],
                vec![],
                vec![],
            ],
        ),
        4 => (
            "Ghost · Houndmaster",
            [
                vec![("Dragon Egg", false), ("Beastmaster", false)],
                vec![],
                vec![("Archer", false)],
                vec![("Knight", false)],
                vec![],
            ],
        ),
        5 => (
            "Ghost · Crypt Keeper",
            [
                vec![("Knight", false)],
                vec![("Necromancer", false)],
                vec![("Reaper", false)],
                vec![],
                vec![("Dual Wielder", false)],
            ],
        ),
        6 => (
            "Ghost · Mirror Mage",
            [
                vec![("Knight", true), ("Archer", false)],
                vec![("Mimic", false)],
                vec![("Captain", false)],
                vec![("Dragon Egg", false)],
                vec![],
            ],
        ),
        7 => (
            "Ghost · Dusk Legion",
            [
                vec![("Knight", false), ("Captain", false)],
                vec![("Reaper", false)],
                vec![("Necromancer", false)],
                vec![("Dual Wielder", true)],
                vec![],
            ],
        ),
        8 => (
            "Ghost · Alpha Caller",
            [
                vec![("Dragon Egg", false), ("Beastmaster", true)],
                vec![("Vanguard Bow", false)],
                vec![("Captain", false)],
                vec![("Apprentice", false)],
                vec![],
            ],
        ),
        9 => (
            "Ghost · Iron Reliquary",
            [
                vec![("Knight", true), ("Pack Leader", false)],
                vec![("Captain", false)],
                vec![("Necromancer", false)],
                vec![("Archer", true)],
                vec![("Dragon Egg", false)],
            ],
        ),
        10 => (
            "Ghost · Pale Choir",
            [
                vec![("Knight", true), ("Vanguard Bow", false)],
                vec![("Reaper", true)],
                vec![("Necromancer", false), ("Lich", false)],
                vec![("Dual Wielder", true)],
                vec![],
            ],
        ),
        _ => (
            "Ghost · Gatekeeper Sol",
            [
                vec![("Knight", true), ("Pack Leader", false)],
                vec![("Captain", true)],
                vec![("Necromancer", false), ("Lich", false)],
                vec![("Archer", true)],
                vec![],
            ],
        ),
    };
    GhostBoard {
        name: name.into(),
        subtitle: format!("Blind Round {r} Ghost · {}★ Budget", tier_budget(r)),
        round: r,
        lanes: lanes.map(|lane| lane.into_iter().map(|(n, aw)| gu(defs, n, aw)).collect()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContenderEntry {
    pub rank: usize,
    pub name: String,
    pub summary: String,
    pub score: String,
    pub is_you: bool,
}

/// Stub Top-3 Contenders standings (live once Today's Champion is beaten on Round 12).
pub fn top3_contenders(
    champion_beaten: bool,
    your_board_summary: &str,
    your_lives: u8,
) -> Vec<ContenderEntry> {
    if champion_beaten {
        vec![
            ContenderEntry {
                rank: 1,
                name: "You (New Contender!)".into(),
                summary: your_board_summary.into(),
                score: format!("Crown Cleared · {your_lives} Lives"),
                is_you: true,
            },
            ContenderEntry {
                rank: 2,
                name: "Archon Mira (Outgoing Champion)".into(),
                summary: "Pack Leader / Captain / Lich / Archer".into(),
                score: "12★ Crown · 24h Reign".into(),
                is_you: false,
            },
            ContenderEntry {
                rank: 3,
                name: "Warden Kael".into(),
                summary: "Vanguard Bow / Reaper / Beastmaster".into(),
                score: "11★ Contender · 82% Sim".into(),
                is_you: false,
            },
        ]
    } else {
        vec![
            ContenderEntry {
                rank: 1,
                name: "Archon Mira (Today's Champion)".into(),
                summary: "Inspectable from Round 1 · Beat on R12 to unlock live Top 3".into(),
                score: "Locked 24h".into(),
                is_you: false,
            },
            ContenderEntry {
                rank: 2,
                name: "Contender Slot #2 (Hidden)".into(),
                summary: "Revealed once Today's Champion falls".into(),
                score: "—".into(),
                is_you: false,
            },
            ContenderEntry {
                rank: 3,
                name: "Contender Slot #3 (Hidden)".into(),
                summary: "Revealed once Today's Champion falls".into(),
                score: "—".into(),
                is_you: false,
            },
        ]
    }
}

/// Pure Mode run-level state owned by `Board`.
#[derive(Debug, Clone)]
pub struct PureRun {
    pub active: bool,
    pub round: u32,
    pub gold: u32,
    pub frozen: bool,
    pub shop: Vec<ShopOffer>,
    pub rng: u64,
    pub champion_open: bool,
    pub top3_open: bool,
    pub champion_beaten: bool,
    pub run_over: bool,
    pub discover: Option<DiscoverPrompt>,
    pub pitch: Option<PitchPrompt>,
    pub pitches_logged: Vec<(String, String)>,
    pub battle_hp: [i32; 2],
    pub your_victory_summary: String,
}

impl PureRun {
    pub fn new(defs: &[CardDef], seed: u64) -> Self {
        let mut rng = seed.max(1);
        let shop = roll_shop(defs, 1, &mut rng);
        Self {
            active: true,
            round: 1,
            gold: round_gold(1),
            frozen: false,
            shop,
            rng,
            champion_open: false,
            top3_open: false,
            champion_beaten: false,
            run_over: false,
            discover: None,
            pitch: None,
            pitches_logged: Vec::new(),
            battle_hp: [STARTING_BATTLE_HP; 2],
            your_victory_summary: String::new(),
        }
    }

    pub fn budget(&self) -> u32 {
        tier_budget(self.round)
    }

    pub fn unlocked_tier(&self) -> u8 {
        unlocked_shop_tier(self.round)
    }

    pub fn effective_tier(&self, defs: &[CardDef]) -> u8 {
        effective_shop_tier(defs, self.round)
    }

    pub fn reroll(&mut self, defs: &[CardDef]) -> bool {
        if self.gold < REROLL_COST {
            return false;
        }
        self.gold -= REROLL_COST;
        self.frozen = false;
        self.shop = roll_shop(defs, self.round, &mut self.rng);
        true
    }

    pub fn toggle_freeze(&mut self) {
        self.frozen = !self.frozen;
    }

    /// Advances to `round + 1`, climbs gold & Tier Budget, refreshes shop respecting Freeze.
    pub fn advance_round(&mut self, defs: &[CardDef]) -> bool {
        if self.round >= MAX_ROUNDS {
            return false;
        }
        self.round += 1;
        self.gold = round_gold(self.round);
        self.battle_hp = [STARTING_BATTLE_HP; 2];
        if self.frozen {
            self.frozen = false;
        } else {
            self.shop = roll_shop(defs, self.round, &mut self.rng);
        }
        true
    }

    /// Jumps directly to `round` (used by CLI scripted verification).
    pub fn jump_to_round(&mut self, defs: &[CardDef], round: u32) {
        self.round = round.clamp(1, MAX_ROUNDS);
        self.gold = round_gold(self.round);
        self.frozen = false;
        self.battle_hp = [STARTING_BATTLE_HP; 2];
        self.shop = roll_shop(defs, self.round, &mut self.rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn economy_and_budget_curves_match_spec() {
        assert_eq!(round_gold(1), 4);
        assert_eq!(round_gold(2), 5);
        assert_eq!(round_gold(6), 9);
        assert_eq!(round_gold(7), 10);
        assert_eq!(round_gold(12), 10);

        assert_eq!(tier_budget(1), 2);
        assert_eq!(tier_budget(2), 3);
        assert_eq!(tier_budget(10), 11);
        assert_eq!(tier_budget(11), 12);
        assert_eq!(tier_budget(12), 12);

        assert_eq!(unlocked_shop_tier(1), 1);
        assert_eq!(unlocked_shop_tier(2), 1);
        assert_eq!(unlocked_shop_tier(3), 2);
        assert_eq!(unlocked_shop_tier(5), 2);
        assert_eq!(unlocked_shop_tier(6), 3);
        assert_eq!(unlocked_shop_tier(9), 4);
        assert_eq!(unlocked_shop_tier(12), 4);
    }

    #[test]
    fn shop_never_sells_dual_color_fusions_and_respects_freeze() {
        let defs = pure_card_defs();
        let mut run = PureRun::new(&defs, 42);
        assert_eq!(run.round, 1);
        assert_eq!(run.gold, 4);
        assert_eq!(run.budget(), 2);
        assert_eq!(run.shop.len(), SHOP_SLOTS);
        for offer in &run.shop {
            assert!(!defs[offer.def_idx].is_combined());
            assert_eq!(tier_num(defs[offer.def_idx].tier), 1);
        }

        // Freeze preserves shop across round advance.
        let frozen_shop = run.shop.clone();
        run.toggle_freeze();
        assert!(run.frozen);
        assert!(run.advance_round(&defs));
        assert_eq!(run.round, 2);
        assert_eq!(run.gold, 5);
        assert_eq!(run.budget(), 3);
        assert!(!run.frozen);
        assert_eq!(run.shop, frozen_shop);

        // Round 3 unlocks Tier II in the shop.
        assert!(run.advance_round(&defs));
        assert_eq!(run.round, 3);
        assert_eq!(run.unlocked_tier(), 2);
        let pool_r3 = shop_pool_indices(&defs, 3);
        assert!(pool_r3.iter().all(|&i| !defs[i].is_combined()));
        assert!(pool_r3.iter().any(|&i| defs[i].tier == Tier::Two));
    }

    #[test]
    fn curated_fusions_follow_max_plus_one_and_partner_hints() {
        let defs = pure_card_defs();
        for r in CURATED_FUSIONS {
            let a = defs.iter().find(|d| d.name == r.parent_a).unwrap();
            let b = defs.iter().find(|d| d.name == r.parent_b).unwrap();
            let res = defs.iter().find(|d| d.name == r.result).unwrap();
            assert_eq!(fusion_tier(a.tier, b.tier), r.result_tier);
            assert_eq!(tier_num(res.tier), r.result_tier);
            assert!(res.is_combined());
            assert_eq!(lookup_fusion(r.parent_a, r.parent_b), Some(&r));
            assert_eq!(lookup_fusion(r.parent_b, r.parent_a), Some(&r));
        }
        assert!(lookup_fusion("Knight", "Dragon Egg").is_none());
        assert_eq!(fusion_partners_for("Knight"), vec![("Archer", "Vanguard Bow")]);
    }

    #[test]
    fn awoken_doubles_stats_and_keeps_base_tier_cost() {
        let defs = pure_card_defs();
        let knight = defs.iter().find(|d| d.name == "Knight").unwrap();
        let normal = unit_spec_for(knight, false);
        let awoken = unit_spec_for(knight, true);
        assert_eq!(awoken.pwr, normal.pwr * 2);
        assert_eq!(awoken.hp, normal.hp * 2);
        assert_eq!(tier_cost(knight.tier), 1);
    }

    #[test]
    fn daily_champion_and_blind_ghosts_respect_tier_budget() {
        let defs = pure_card_defs();
        let champ = daily_champion(&defs);
        assert_eq!(champ.budget_used(&defs), 12);
        for r in 1..=MAX_ROUNDS {
            let g = opponent_for_round(&defs, r);
            assert!(
                g.budget_used(&defs) <= tier_budget(r),
                "round {r} ghost budget {} > {}",
                g.budget_used(&defs),
                tier_budget(r)
            );
            let battle = battle::fight_pure(&g.to_stacked_team(&defs), &champ.to_stacked_team(&defs));
            assert!(!battle.events.is_empty());
        }
    }

    #[test]
    fn discover_returns_three_distinct_base_cards() {
        let defs = pure_card_defs();
        let mut rng = 777;
        let d = build_discover(
            &defs,
            DiscoverReason::Awaken {
                card_name: "Knight".into(),
                from_tier: 1,
            },
            2,
            &mut rng,
        );
        assert_eq!(d.rolled_tier, 2);
        assert_ne!(d.choices[0], d.choices[1]);
        assert_ne!(d.choices[1], d.choices[2]);
        assert_ne!(d.choices[0], d.choices[2]);
        for idx in d.choices {
            assert!(!defs[idx].is_combined());
            assert_eq!(tier_num(defs[idx].tier), 2);
        }
    }

    #[test]
    fn pure_combat_unopposed_lane_strikes_battle_hp_directly_no_diagonal() {
        use crate::battle::{BattleEvent, Outcome, Side, StackedTeam, fight_pure};
        let defs = pure_card_defs();
        let dw = defs.iter().find(|d| d.name == "Dual Wielder").unwrap(); // 2/2, strikes twice
        let knight = defs.iter().find(|d| d.name == "Knight").unwrap(); // 1/2
        let mut you: StackedTeam = Default::default();
        let mut enemy: StackedTeam = Default::default();
        // You in Lane 0 (unopposed), Enemy in Lane 4 (unopposed): must NOT attack diagonally!
        you[0].push(unit_spec_for(dw, false));
        enemy[4].push(unit_spec_for(knight, false));
        let b = fight_pure(&you, &enemy);
        assert_eq!(b.outcome, Outcome::Victory);
        assert!(
            !b.events.iter().any(|e| matches!(e, BattleEvent::Strike { .. })),
            "unopposed lanes must never strike diagonally"
        );
        let face_hits_on_enemy: Vec<i32> = b
            .events
            .iter()
            .filter_map(|e| match e {
                BattleEvent::FaceStrike {
                    defender: Side::Enemy,
                    hp_after,
                    ..
                } => Some(*hp_after),
                _ => None,
            })
            .collect();
        assert_eq!(face_hits_on_enemy.last().copied(), Some(0));
    }

    #[test]
    fn pure_combat_stacked_units_step_up_when_top_dies_and_buried_triggers() {
        use crate::battle::{BattleEvent, Side, StackedTeam, fight_pure};
        let defs = pure_card_defs();
        let knight = defs.iter().find(|d| d.name == "Knight").unwrap(); // 1/2, Shield x2
        let archer = defs.iter().find(|d| d.name == "Archer").unwrap(); // 2/2
        let dw = defs.iter().find(|d| d.name == "Dual Wielder").unwrap(); // 2/2 x2
        let mut you: StackedTeam = Default::default();
        let mut enemy: StackedTeam = Default::default();
        // Bottom = Knight (protected, still triggers StartOfBattle Shield x2!), Top = Archer (strikes/tanks first).
        you[0].push(unit_spec_for(knight, false));
        you[0].push(unit_spec_for(archer, false));
        enemy[0].push(unit_spec_for(dw, true)); // Awoken 4/4 x2
        let b = fight_pure(&you, &enemy);
        // Buried Knight's StartOfBattle Shield x2 must have fired!
        assert!(b.events.iter().any(|e| matches!(
            e,
            BattleEvent::AuraAdded {
                scope: crate::battle::AuraScope::Lane { side: Side::You, lane: 0 },
                aura,
                charges_after: Some(2),
                ..
            } if aura == "Shield"
        )));
        // Only the top card (Archer) takes the first non-blocked strike, then Knight steps up after Archer dies.
        let first_damaged = b.events.iter().find_map(|e| match e {
            BattleEvent::Damaged { unit, .. } if unit.side == Side::You => Some(unit.name.as_str()),
            _ => None,
        });
        assert_eq!(first_damaged, Some("Archer"));
    }

    #[test]
    fn pure_combat_zero_pwr_stall_ends_via_fatigue_at_zero_battle_hp() {
        use crate::battle::{BattleEvent, Outcome, StackedTeam, fight_pure};
        let mut you: StackedTeam = Default::default();
        let mut enemy: StackedTeam = Default::default();
        you[0].push(UnitSpec::new("Wall", 0, 20));
        enemy[0].push(UnitSpec::new("Wall", 0, 20));
        let b = fight_pure(&you, &enemy);
        assert_eq!(b.outcome, Outcome::Draw);
        assert!(b
            .events
            .iter()
            .any(|e| matches!(e, BattleEvent::FatigueFace { hp_after: 0, .. })));
    }
}

//! Ability Chains shared domain interfaces and reference Walk implementation
//! (`DESIGN.md#ability-chains--2026-12-24`, `makscee/games#153`, `#154`).
//!
//! Modules are intentionally separated along Wave-2 slice boundaries so Slices 2–7
//! (`#156`–`#161`) can build in parallel on stable types:
//! - [`roster`]: 4-tier (`14/10/9/7`) unit schema, 10 abilities, casting conditions,
//!   fielded upgrades, and strict separation of verification fixtures vs production roster.
//! - [`fusion`]: exact hero stacking, triple eligibility, independent body/condition
//!   and chain-order fusion, fielded upgrade retention, and per-donor copy counts.
//! - [`shop`]: uniform draw with replacement (no weighting, family slot, or free rerolls),
//!   tunable economy, and verification-only Walk fixture constructor.
//! - [`combat`]: causal continuation events (participants on both sides, lethal & absorbed
//!   contact, delayed Skeleton strikes, multi-hit, fielded upgrades, causal repeat guard).
//! - [`tower`]: no-Ghost 10-floor Tower (floors 1–2 climb-only with player teams, bosses
//!   eligible from floor 3), run persistence, and deterministic battle replay records.
//! - [`timeline`]: compiles `ChainBattleLog` into `BattleTimeline` with explicit causal beats
//!   and traces for WebGL2 playback and automated verification.

#[cfg(not(target_arch = "wasm32"))]
pub mod bot;
pub mod combat;
pub mod fusion;
pub mod roster;
pub mod shop;
pub mod timeline;
pub mod tower;
#[cfg(test)]
mod fusion_shop_tests;
#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
pub use bot::{
    ChainSeedConfig, ChainSeedReport, ChainStrategy, ChainStrategyStats, OpeningPolicy,
    OpeningPolicySummary, OpeningRunRecord, PolicyHeadToHead, analyze_openings, seed_chains_tower,
};

pub use combat::{
    CausalEventRecord, ChainBattleLog, ChainRound, ChainWave, ContinuationEvent,
    ContinuationKind, Participants, simulate_chains, simulate_chains_with_side_seeds,
};
pub use fusion::{
    AbilityLink, BodyChoice, ChainFusionChoice, ChainFusionPreview, ChainOrder, ChainUnit,
    OrderPreview,
};
pub use roster::{
    AbilityColor, CastingCondition, ChainHero, ChainRoster, ConditionTarget, ConditionTrigger,
    TIER_QUOTAS, TeamUpgrade, production_roster, walk_fixture_roster,
};
pub use shop::{ChainEconomy, ChainOffer, ChainShop, ChainShopAction};
pub use timeline::{
    CHAIN_PRESETS, ChainShowcasePreset, ChainTimelineReport, build_chain_preset,
    check_chains_invariants, compile_chain_timeline, simulate_and_check_preset,
};
pub use tower::{
    ChainBattleRecord, ChainFight, ChainFloor, ChainRun, ChainSeedEntry, ChainSeedFloor,
    ChainTower, ChainTowerSeed, DEFAULT_SEED_HEIGHT, FLOOR_BOSS_MIN, validate_chain_team,
};

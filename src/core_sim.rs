//! Headless Monte Carlo & Multi-Bot Simulation Harness for the Core Autobattler (`makscee/games#47`).
//!
//! Deterministically simulates:
//! 1. Full 12-round sprints across 8 distinct bot archetypes (seeded via SplitMix64), tracking
//!    first-attempt Round 12 Champion win rates separately from eventual clears.
//! 2. Paired same-seed Counterplay A/B trials (`BlindControl` vs `ChampCounter` on identical
//!    shop seeds & Champion assignments) to isolate true counter-building value.
//! 3. Seat-swapped cross-archetype PvP snapshot league captured from pre-fight `BattleStart`
//!    specs (excluding `Random` from card/color/fusion balance metrics; tracking both full
//!    catalog color membership and dominant-color `>= 3` unit boards).
//! 4. Equal-tier, seat-swapped 380-pair base-card graft stress probe with mean/stddev outlier
//!    detection and per-card mean graft strength.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::cards::CardColor;
use crate::core_cards::{CoreCatalog, TeamAuraKind, UnitAuraKind};
use crate::core_combat::{
    CombatEvent, CombatOutcome, CombatUnitSpec, FATIGUE_START_TURN, MAX_COMBAT_TURNS,
    fight_queue_clash,
};
use crate::core_run::{
    CORE_BOARD_SLOTS, CORE_BUY_COST, CORE_HAND_SLOTS, CORE_MAX_ROUNDS, CORE_REROLL_COST,
    CoreRunState, CoreRunStatus, CoreUnit, FusionCrest, SplitMix64,
};

// ---------------------------------------------------------------------------
// Bot Archetypes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BotArchetype {
    Random,
    Greedy,
    GraftPivot,
    ShopScaler,
    ShieldReflect,
    DeathSwarm,
    StrikeSniper,
    ChampCounter,
}

impl BotArchetype {
    pub const ALL: [Self; 8] = [
        Self::Random,
        Self::Greedy,
        Self::GraftPivot,
        Self::ShopScaler,
        Self::ShieldReflect,
        Self::DeathSwarm,
        Self::StrikeSniper,
        Self::ChampCounter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Random => "Random",
            Self::Greedy => "GreedyStats",
            Self::GraftPivot => "GraftPivot",
            Self::ShopScaler => "ShopScaler",
            Self::ShieldReflect => "ShieldReflect",
            Self::DeathSwarm => "DeathSwarm",
            Self::StrikeSniper => "StrikeSniper",
            Self::ChampCounter => "ChampCounter",
        }
    }

    pub fn is_generic_skill_bot(self) -> bool {
        !matches!(self, Self::Random | Self::ChampCounter)
    }
}

// ---------------------------------------------------------------------------
// Configuration & Telemetry Output Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SimConfig {
    pub runs: usize,
    pub seed: u64,
    /// Number of seat-swapped PvP matchup pairs sampled per checkpoint round (R3, R6, R9, R12).
    pub pvp_matches_per_round: usize,
    /// Paired same-seed A/B runs per Champion (BlindControl vs ChampCounter).
    pub paired_ab_per_champion: usize,
    /// Run the equal-tier seat-swapped 380-pair graft stress probe.
    pub run_graft_probe: bool,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            runs: 400,
            seed: 0xA4E0_0047,
            pvp_matches_per_round: 400,
            paired_ab_per_champion: 200,
            run_graft_probe: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArchetypeStats {
    pub archetype: String,
    pub runs: usize,
    pub champion_clears: usize,
    pub clear_rate: f64,
    pub r12_reached: usize,
    pub r12_reach_rate: f64,
    pub r12_first_win_rate: f64,
    pub r12_eventual_win_rate: f64,
    pub avg_rounds_reached: f64,
    pub avg_wins: f64,
    pub pvp_battles: usize,
    pub pvp_win_rate: f64,
    pub true_ungraft_pivots: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CardTelemetry {
    pub id: String,
    pub name: String,
    pub color: String,
    pub tier: u8,
    pub is_fusion: bool,
    pub runs_picked: usize,
    pub pick_rate: f64,
    pub shop_offers: usize,
    pub shop_buys: usize,
    pub offer_to_buy_rate: f64,
    pub sprint_battles: usize,
    pub sprint_win_rate: f64,
    pub pvp_battles: usize,
    pub pvp_win_rate: f64,
    pub median_first_round: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ColorTelemetry {
    pub color: String,
    pub unit_appearances: usize,
    pub pick_share: f64,
    pub sprint_battles: usize,
    pub sprint_win_rate: f64,
    pub pvp_battles: usize,
    pub pvp_win_rate: f64,
    pub dominant_pvp_battles: usize,
    pub dominant_pvp_win_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChampionTelemetry {
    pub id: String,
    pub title: String,
    pub total_runs: usize,
    pub total_clears: usize,
    pub overall_clear_rate: f64,
    pub generic_runs: usize,
    pub generic_clear_rate: f64,
    pub counter_runs: usize,
    pub counter_clear_rate: f64,
    pub counterability_delta: f64,
    pub generic_r12_first_win_rate: f64,
    pub counter_r12_first_win_rate: f64,
    pub r12_first_counter_delta: f64,
    /// Same-seed A/B: blind control vs ChampCounter on identical shop seeds (all seeds & common R12).
    pub ab_blind_r12_reach_rate: f64,
    pub ab_counter_r12_reach_rate: f64,
    pub ab_blind_first_win_rate: f64,
    pub ab_counter_first_win_rate: f64,
    pub ab_first_delta: f64,
    pub ab_common_r12_pairs: usize,
    pub ab_common_blind_first_win_rate: f64,
    pub ab_common_counter_first_win_rate: f64,
    pub ab_common_first_delta: f64,
    pub ab_discordant_counter_only: usize,
    pub ab_discordant_blind_only: usize,
    pub ab_mcnemar_p: f64,
    pub ab_ordering_delta: f64,
    pub ab_blind_clear_rate: f64,
    pub ab_counter_clear_rate: f64,
    pub ab_clear_delta: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoundCurvePoint {
    pub round: u32,
    pub battles: usize,
    pub avg_player_power: f64,
    pub avg_enemy_power: f64,
    pub avg_turns: f64,
    pub player_win_rate: f64,
    pub stall_rate: f64,
    pub blowout_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GraftPairOutlier {
    pub host_id: String,
    pub graft_id: String,
    pub win_rate: f64,
    pub avg_turns: f64,
    pub max_turns: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GraftCardSummary {
    pub card_id: String,
    pub mean_win_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GraftProbeSummary {
    pub total_pairs: usize,
    pub mean_win_rate: f64,
    pub stddev_win_rate: f64,
    pub pairs_ge_90: usize,
    pub pairs_ge_95: usize,
    pub seat_disagreement_rate: f64,
    pub turn_cap_hits: usize,
    pub golden_fusion_regraft_cap_hits: usize,
    pub hold_vs_evolve_trials: usize,
    pub evolve_better_pct: f64,
    pub hold_better_pct: f64,
    pub top_pairs: Vec<GraftPairOutlier>,
    pub bottom_pairs: Vec<GraftPairOutlier>,
    pub per_card_mean: Vec<GraftCardSummary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StallAttribution {
    pub stalled_battles: usize,
    pub fatigue_event_battles: usize,
    pub avg_shield_triggers_in_stalls: f64,
    pub armor_active_pct_in_stalls: f64,
    pub avg_summons_in_stalls: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PacingTelemetry {
    pub total_battles: usize,
    pub median_turns: f64,
    pub p90_turns: f64,
    pub max_turns: u32,
    pub fatigue_stall_rate: f64,
    pub blowout_1turn_rate: f64,
    pub turn_cap_hits: usize,
    pub pvp_battles: usize,
    pub pvp_median_turns: f64,
    pub pvp_p90_turns: f64,
    pub pvp_stall_rate: f64,
    pub pvp_blowout_rate: f64,
    pub pvp_turn_cap_hits: usize,
    pub runs_with_graft: usize,
    pub graft_run_rate: f64,
    pub median_first_graft_round: Option<f64>,
    pub runs_with_golden: usize,
    pub golden_run_rate: f64,
    pub median_first_golden_round: Option<f64>,
    pub runs_with_fusion: usize,
    pub fusion_run_rate: f64,
    pub median_first_fusion_round: Option<f64>,
    pub total_true_ungraft_pivots: usize,
    pub fusions_held_for_tempo: usize,
    pub combat_slots_6_7_rate: f64,
    pub swarm_combat_slots_6_7_rate: f64,
    pub stall_attribution: StallAttribution,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SimReport {
    pub config: SimConfig,
    pub archetypes: Vec<ArchetypeStats>,
    pub base_cards: Vec<CardTelemetry>,
    pub fusions: Vec<CardTelemetry>,
    pub colors: Vec<ColorTelemetry>,
    pub champions: Vec<ChampionTelemetry>,
    pub overall_generic_clear_rate: f64,
    pub overall_counter_clear_rate: f64,
    pub overall_counterability_delta: f64,
    pub overall_generic_r12_first_win_rate: f64,
    pub overall_counter_r12_first_win_rate: f64,
    pub overall_r12_first_counter_delta: f64,
    pub overall_ab_blind_first_win_rate: f64,
    pub overall_ab_counter_first_win_rate: f64,
    pub overall_ab_first_delta: f64,
    pub pacing: PacingTelemetry,
    pub round_curve: Vec<RoundCurvePoint>,
    pub graft_probe: GraftProbeSummary,
    pub flags: Vec<String>,
}

// ---------------------------------------------------------------------------
// Bot Decision Engine
// ---------------------------------------------------------------------------

struct BotContext {
    archetype: BotArchetype,
    champ_id: String,
    /// When true (for `ChampCounter` A/B blind control), uses champion-blind balanced weights
    /// with the exact same economy/graft/pivot/ordering engine.
    blind_control: bool,
    rng: SplitMix64,
    true_ungraft_pivots: usize,
    fusions_held: usize,
}

fn color_name(c: CardColor) -> &'static str {
    match c {
        CardColor::Solar => "Solar",
        CardColor::Crimson => "Crimson",
        CardColor::Cobalt => "Cobalt",
        CardColor::Emerald => "Emerald",
        CardColor::Violet => "Violet",
    }
}

fn preferred_fusion_partner<'a>(catalog: &'a CoreCatalog, card_id: &str) -> Option<&'a str> {
    catalog.fusion_cards().find_map(|f| {
        f.fusion_pair.as_ref().and_then(|(a, b)| {
            if a == card_id {
                Some(b.as_str())
            } else if b == card_id {
                Some(a.as_str())
            } else {
                None
            }
        })
    })
}

fn baseline_generalist_weight(card_id: &str, round: u32) -> i32 {
    match card_id {
        "paladin" | "treant" | "berserker" | "vampire" | "enchanter" => 44,
        "captain" | "bannerman" | "beastmaster" | "reaper" | "necromancer" | "mimic"
        | "apprentice" => 36,
        "knight" | "dual_wielder" | "dragon_egg" | "squire" | "druid" | "hexer" | "archer" => 32,
        "cultist" => {
            if round == 1 {
                24
            } else {
                32
            }
        }
        _ => 28,
    }
}

fn archetype_card_weight(
    archetype: BotArchetype,
    champ_id: &str,
    blind_control: bool,
    card_id: &str,
    round: u32,
) -> i32 {
    if blind_control {
        // 100% identical baseline weights to ChampCounter, with zero Champion-specific adjustment!
        return baseline_generalist_weight(card_id, round);
    }

    match archetype {
        BotArchetype::Random => 10,
        BotArchetype::Greedy => match card_id {
            "paladin" | "treant" | "berserker" | "vampire" | "enchanter" => 48,
            "captain" | "bannerman" | "beastmaster" | "reaper" | "necromancer" | "mimic"
            | "apprentice" => 36,
            "knight" | "dual_wielder" | "dragon_egg" | "squire" | "druid" | "hexer" | "archer" => {
                28
            }
            "cultist" => {
                if round == 1 {
                    22
                } else {
                    28
                }
            }
            _ => 24,
        },
        BotArchetype::GraftPivot => match card_id {
            "treant" => 64,
            "dual_wielder" | "knight" | "paladin" | "berserker" | "vampire" => 48,
            "mimic" | "apprentice" | "bannerman" | "beastmaster" | "enchanter" => 46,
            "squire" | "druid" | "hexer" | "archer" | "dragon_egg" => 40,
            "captain" | "reaper" | "necromancer" => 38,
            "cultist" => 40,
            _ => 28,
        },
        BotArchetype::ShopScaler => match card_id {
            "squire" | "druid" => 64,
            "enchanter" | "treant" => 76,
            "knight" | "paladin" | "dual_wielder" | "vampire" => 44,
            "captain" | "hexer" => 30,
            "cultist" => 34,
            _ => 18,
        },
        BotArchetype::ShieldReflect => match card_id {
            "knight" | "paladin" => 70,
            "archer" | "vampire" => 58,
            "captain" | "hexer" => 58,
            "enchanter" => 60,
            "druid" | "squire" => 36,
            "mimic" | "apprentice" => 30,
            _ => 16,
        },
        BotArchetype::DeathSwarm => match card_id {
            "beastmaster" | "dragon_egg" | "necromancer" | "reaper" => 70,
            "dual_wielder" | "cultist" => 62,
            "mimic" | "berserker" => 54,
            "vampire" | "treant" => 32,
            _ => 16,
        },
        BotArchetype::StrikeSniper => match card_id {
            "dual_wielder" | "archer" | "bannerman" | "berserker" => 72,
            "apprentice" => 62,
            "knight" | "beastmaster" | "reaper" => 50,
            "vampire" => 48,
            "cultist" => 36,
            "squire" | "mimic" => 30,
            _ => 16,
        },
        BotArchetype::ChampCounter => champion_counter_weight(champ_id, card_id, round),
    }
}

/// Tailored, mechanically distinct counter-building weights on top of the exact same
/// `baseline_generalist_weight` used by `BlindControl` (so paired A/B isolates pure counterplay).
fn champion_counter_weight(champ_id: &str, card_id: &str, round: u32) -> i32 {
    let base_tempo = baseline_generalist_weight(card_id, round);
    // Keep R1-4 light on tech forcing so ChampCounter plays tempo cleanly, then commit to the
    // Champion's exact mechanical counter key from R5-R12!
    let scale = if round <= 4 { 1 } else { 2 };
    let tech_bonus = match champ_id {
        // Sunforge Vanguard: High-PWR, low-HP Shield-Wall Glass Riposte (Shield x2 on front 4!)
        // Counter: Shield-strippers (Dual Wielder, Beastmaster->Pack Leader, Archer, Plague Drake
        // entry AoE strips ALL 5 Shields at once!) + Mimic (copies Golden Vanguard in Slot 0!).
        "sunforge_vanguard" => match card_id {
            "dual_wielder" | "archer" | "mimic" | "dragon_egg" | "cultist" => 15 * scale,
            "beastmaster" | "bannerman" | "apprentice" | "hexer" => 10 * scale,
            _ => 0,
        },
        // Briar Pack Alpha: Heavy 1x-Strike Cleave & Vampire Drain Pack (ZERO multi-strike/pings!)
        // Distinct Answer #2: Pure Shield Wall + Riposte (Knight/Archer->Vanguard, Paladin/Vampire
        // ->Soulwarden, Enchanter recharges Shields across front & back, denying Vampire drain and
        // blocking every massive cleave while triggering Paladin/Soulwarden!).
        "briar_pack" => match card_id {
            "knight" | "archer" | "paladin" | "vampire" | "enchanter" => 18 * scale,
            "captain" | "hexer" => 8 * scale,
            _ => 0,
        },
        // Ashen Coven: Attrition Drain & Death-Chain Swarm (moderate PWR, high HP, multi-strike +
        // 4/1 Skeletons, ZERO Shields!)
        // Distinct Answer #3 (NOT Shields!): Thorns + Shop Scaling + Armor (Druid/Squire ->
        // Thornblade, Treant/Enchanter -> Grovekeeper, Captain/Hexer -> Runeguard)! Thorns x3
        // reflects every multi-strike & kills 1-HP Skeletons while Shop Scaling out-grows drain!
        "ashen_coven" => match card_id {
            "treant" | "enchanter" | "druid" | "squire" | "captain" => 15 * scale,
            "hexer" | "vampire" | "mimic" => 10 * scale,
            _ => 0,
        },
        // Mirror Citadel: 85-HP Shielded Runeguard Wall + 4 Unshielded 3-HP Glass Artillery!
        // Distinct Answer #4: Plague Drake (3 AoE ONE-SHOTS ALL 4 artillery units!) + Backline
        // Cleave (Berserker 3 dmg / Doombringer kills a 3-HP artillery unit on EVERY strike!) +
        // Dual Wielder (2x cleave/turn!).
        _ => match card_id {
            "berserker" | "dragon_egg" | "cultist" | "reaper" | "dual_wielder" => 15 * scale,
            "treant" | "bannerman" | "knight" => 8 * scale,
            _ => 0,
        },
    };
    base_tempo + tech_bonus
}

fn evaluate_shop_offer(run: &CoreRunState, ctx: &mut BotContext, card_id: &str) -> i32 {
    if ctx.archetype == BotArchetype::Random {
        return ctx.rng.gen_range(100) as i32;
    }
    let Some(def) = run.catalog.card(card_id) else {
        return 0;
    };
    let mut score = archetype_card_weight(
        ctx.archetype,
        &ctx.champ_id,
        ctx.blind_control,
        card_id,
        run.round,
    );

    // Base stats & tier value
    score += (def.base_pwr + def.base_hp) * 2 + i32::from(def.tier) * 6;

    // Pair / Triple bonus
    let ungrafted_copies = count_ungrafted(run, card_id);
    if ungrafted_copies >= 2 {
        score += 95;
    } else if ungrafted_copies == 1 {
        score += 24;
    }

    if matches!(ctx.archetype, BotArchetype::GraftPivot | BotArchetype::ChampCounter)
        && ungrafted_copies == 1
        && board_has_grafted_card(run, card_id)
    {
        score += 46;
    }

    // Curated True Fusion partner bonus
    if let Some(partner) = preferred_fusion_partner(&run.catalog, card_id) {
        let has_partner_ungrafted = has_ungrafted_card(run, partner);
        let has_partner_grafted = board_has_grafted_card(run, partner);
        if has_partner_ungrafted {
            score += match ctx.archetype {
                BotArchetype::GraftPivot => 64,
                BotArchetype::ChampCounter => 58,
                _ => 50,
            };
        } else if has_partner_grafted
            && matches!(ctx.archetype, BotArchetype::GraftPivot | BotArchetype::ChampCounter)
        {
            score += 36;
        }
    }

    score + (ctx.rng.gen_range(7) as i32)
}

fn count_ungrafted(run: &CoreRunState, card_id: &str) -> usize {
    let pred = |u: &&CoreUnit| {
        u.card_id == card_id && !u.is_grafted() && !u.golden && !u.is_true_fusion
    };
    run.board.iter().filter(pred).count() + run.hand.iter().filter(pred).count()
}

fn has_ungrafted_card(run: &CoreRunState, card_id: &str) -> bool {
    run.board
        .iter()
        .chain(run.hand.iter())
        .any(|u| u.card_id == card_id && !u.is_grafted())
}

fn board_has_grafted_card(run: &CoreRunState, card_id: &str) -> bool {
    run.board.iter().any(|u| {
        u.is_grafted()
            && (u.card_id == card_id
                || u.graft
                    .as_deref()
                    .is_some_and(|g| g.card_id == card_id))
    })
}

fn resolve_pending_discovers(run: &mut CoreRunState, ctx: &mut BotContext) {
    while let Some(disc) = run.pending_discovers.front().cloned() {
        if disc.options.is_empty() {
            break;
        }
        if run.hand.len() >= CORE_HAND_SLOTS
            && run.board.len() >= CORE_BOARD_SLOTS
            && !disc
                .options
                .iter()
                .any(|id| count_ungrafted(run, id) >= 2)
        {
            if let Some(weak_idx) = weakest_hand_idx(run, ctx) {
                let _ = run.sell_hand(weak_idx);
            } else {
                break;
            }
        }
        let best_idx = if ctx.archetype == BotArchetype::Random {
            ctx.rng.gen_range(disc.options.len())
        } else {
            disc.options
                .iter()
                .enumerate()
                .max_by_key(|(_, id)| evaluate_shop_offer(run, ctx, id))
                .map(|(i, _)| i)
                .unwrap_or(0)
        };
        if run.pick_discover(best_idx).is_err() {
            break;
        }
    }
}

fn weakest_hand_idx(run: &CoreRunState, ctx: &BotContext) -> Option<usize> {
    if run.hand.is_empty() {
        return None;
    }
    run.hand
        .iter()
        .enumerate()
        .min_by_key(|(_, u)| {
            let (p, h) = u.total_stats(&run.catalog);
            let w = archetype_card_weight(
                ctx.archetype,
                &ctx.champ_id,
                ctx.blind_control,
                &u.card_id,
                run.round,
            );
            let pair_keep = if count_ungrafted(run, &u.card_id) >= 2 {
                80
            } else {
                0
            };
            let gold_keep = if u.golden { 200 } else { 0 };
            w + p * 3 + h * 3 + pair_keep + gold_keep
        })
        .map(|(i, _)| i)
}

fn board_unit_power_score(run: &CoreRunState, ctx: &BotContext, u: &CoreUnit) -> i32 {
    let (p, h) = u.total_stats(&run.catalog);
    let mut score = p * 5 + h * 4;
    if u.golden {
        score += 45;
    }
    if u.is_true_fusion {
        score += 55;
    }
    if u.is_grafted() {
        score += 28;
    }
    score += i32::from(u.total_shop_auras().total_charges()) * 6;
    score += archetype_card_weight(
        ctx.archetype,
        &ctx.champ_id,
        ctx.blind_control,
        &u.card_id,
        run.round,
    ) / 2;
    if let Some(g) = &u.graft {
        score += archetype_card_weight(
            ctx.archetype,
            &ctx.champ_id,
            ctx.blind_control,
            &g.card_id,
            run.round,
        ) / 3;
        if run.catalog.fusion_for_pair(&u.card_id, &g.card_id).is_some() {
            score += 40;
        }
    }
    score
}

/// Evaluates how strong grafting `graft_unit` onto `host_unit` is.
fn graft_pair_score(
    run: &CoreRunState,
    host: &CoreUnit,
    graft: &CoreUnit,
) -> i32 {
    if host.is_grafted() || graft.is_grafted() {
        return i32::MIN;
    }
    // Never graft Cultist onto a non-Egg host (self-sacrifice would destroy the host!)
    if (graft.card_id == "cultist" && host.card_id != "dragon_egg")
        || (host.card_id == "cultist" && graft.card_id != "dragon_egg")
    {
        return -500;
    }

    let mut score = 20;

    if let Some(fusion) = run.catalog.fusion_for_pair(&host.card_id, &graft.card_id) {
        score += 180 + i32::from(fusion.tier) * 20;
        if host.shop_auras.has_any()
            || host.bonus_pwr + host.bonus_hp > graft.bonus_pwr + graft.bonus_hp
        {
            score += 15;
        }
        return score;
    }

    let pair = (host.card_id.as_str(), graft.card_id.as_str());
    let unordered_match =
        |a: &str, b: &str| (pair.0 == a && pair.1 == b) || (pair.0 == b && pair.1 == a);

    if unordered_match("dual_wielder", "berserker")
        || unordered_match("dual_wielder", "vampire")
        || unordered_match("pack_leader", "berserker")
        || unordered_match("pack_leader", "vampire")
        || unordered_match("vanguard", "paladin")
        || unordered_match("vanguard", "knight")
        || unordered_match("vanguard", "dual_wielder")
        || unordered_match("soulwarden", "knight")
        || unordered_match("soulwarden", "dual_wielder")
        || unordered_match("thornblade", "enchanter")
        || unordered_match("grovekeeper", "squire")
        || unordered_match("grovekeeper", "druid")
        || unordered_match("doombringer", "dual_wielder")
        || unordered_match("runeguard", "knight")
        || unordered_match("runeguard", "paladin")
        || unordered_match("battle_mage", "archer")
        || unordered_match("lich", "hexer")
        || unordered_match("plague_drake", "dragon_egg")
    {
        score += 85;
    }

    if host.is_true_fusion {
        score += 45;
    }
    if host.golden {
        score += 30;
    }

    let host_shop = !host.shop_abilities(&run.catalog).is_empty();
    let graft_shop = !graft.shop_abilities(&run.catalog).is_empty();
    if host_shop && graft_shop {
        score += 35;
    }

    let (gp, gh) = graft.own_stats(&run.catalog);
    score += (gp + gh) * 3;
    score
}

/// Evaluates whether evolving a ready True Fusion now beats keeping the two grafted ideas for
/// another round (e.g., keeping `Dragon Egg + Cultist` one extra round in R3–R5 for `+2g` ramp
/// when healthy, or keeping a high-aura `Knight + Archer` until a replacement graft is ready).
fn should_evolve_fusion(run: &CoreRunState, board_idx: usize, fusion_id: &str) -> bool {
    let unit = &run.board[board_idx];
    // Always evolve on late rounds (R8+) or when down to 1 life or if either parent is Golden
    if run.round >= 8
        || run.lives <= 1
        || unit.golden
        || unit.graft.as_deref().is_some_and(|g| g.golden)
    {
        return true;
    }
    // Hold `Dragon Egg + Cultist` for 1 extra round of +2g ramp & +3/+2 team buff if we have >=2
    // lives and already have a full board — evolve after 2 battles together!
    if fusion_id == "plague_drake" && unit.graft_battles_together == 1 && run.round <= 5 && run.lives >= 2 {
        return false;
    }
    // Hold `Knight + Archer` on R3–4 if we have no spare card in Hand to use Vanguard's fresh slot
    // and our board isn't full yet
    if fusion_id == "vanguard"
        && unit.graft_battles_together == 1
        && run.round <= 3
        && run.hand.is_empty()
        && run.board.len() < 4
    {
        return false;
    }
    true
}

/// Smart ungraft pivot logic using a detached host copy for accurate replacement scoring.
/// Counts a pivot ONLY when a Golden Triple completes or a genuinely different partner replaces
/// the ungrafted partner.
fn try_ungraft_pivots(run: &mut CoreRunState, ctx: &mut BotContext) {
    if ctx.archetype == BotArchetype::Random || run.hand.len() >= CORE_HAND_SLOTS {
        return;
    }

    let mut i = 0;
    while i < run.board.len() {
        if run.hand.len() >= CORE_HAND_SLOTS {
            break;
        }
        if !run.board[i].is_grafted() {
            i += 1;
            continue;
        }
        // Never ungraft a ready/charging curated True Fusion pair!
        if !matches!(run.fusion_crest(i), FusionCrest::None) {
            i += 1;
            continue;
        }

        let host_id = run.board[i].card_id.clone();
        let graft_id = run.board[i]
            .graft
            .as_deref()
            .map(|g| g.card_id.clone())
            .unwrap_or_default();

        // Build detached copies of Host A & Graft B to score replacement upgrades accurately!
        let mut detached_host = run.board[i].clone();
        let detached_graft = detached_host.graft.take().expect("checked is_grafted");
        let current_pair_score = graft_pair_score(run, &detached_host, &detached_graft);

        // Reason 1: Ungrafting immediately completes a Golden Triple!
        let triples_host = !detached_host.golden
            && !detached_host.is_true_fusion
            && count_ungrafted(run, &host_id) >= 2;
        let triples_graft = !detached_graft.golden
            && !detached_graft.is_true_fusion
            && count_ungrafted(run, &graft_id) >= 2;

        // Reason 2: Curated True Fusion partner is waiting in Hand!
        let hand_has_host_fusion = preferred_fusion_partner(&run.catalog, &host_id)
            .is_some_and(|p| run.hand.iter().any(|h| h.card_id == p && !h.is_grafted()));
        let hand_has_graft_fusion = preferred_fusion_partner(&run.catalog, &graft_id)
            .is_some_and(|p| run.hand.iter().any(|h| h.card_id == p && !h.is_grafted()));

        // Reason 3: Strictly better replacement graft in Hand (different card, +35 higher score!)
        let best_replacement_idx = run
            .hand
            .iter()
            .enumerate()
            .filter(|(_, h)| !h.is_grafted() && h.card_id != graft_id)
            .map(|(hi, h)| (hi, graft_pair_score(run, &detached_host, h)))
            .filter(|(_, sc)| *sc >= current_pair_score + 35)
            .max_by_key(|(_, sc)| *sc)
            .map(|(hi, _)| hi);

        let should_pivot = triples_host
            || triples_graft
            || hand_has_host_fusion
            || hand_has_graft_fusion
            || (matches!(
                ctx.archetype,
                BotArchetype::GraftPivot | BotArchetype::ChampCounter
            ) && best_replacement_idx.is_some());

        if should_pivot && run.ungraft_board(i).is_ok() {
            let triples_triggered = !run.pending_discovers.is_empty();
            resolve_pending_discovers(run, ctx);
            if triples_triggered {
                ctx.true_ungraft_pivots += 1;
            } else if i < run.board.len() && !run.board[i].is_grafted() {
                // Immediately graft the superior different partner onto Host A if still present
                if let Some(rep_hi) = run
                    .hand
                    .iter()
                    .enumerate()
                    .filter(|(_, h)| !h.is_grafted() && h.card_id != graft_id)
                    .map(|(hi, h)| (hi, graft_pair_score(run, &run.board[i], h)))
                    .filter(|(_, sc)| *sc > current_pair_score)
                    .max_by_key(|(_, sc)| *sc)
                    .map(|(hi, _)| hi)
                    && run.graft_from_hand(rep_hi, i).is_ok()
                {
                    ctx.true_ungraft_pivots += 1;
                }
            }
            continue;
        }
        i += 1;
    }
}

/// Orders the 5-slot Prep board for optimal Queue Clash + positional synergies.
fn optimize_board_order(run: &mut CoreRunState, ctx: &BotContext) {
    if ctx.archetype == BotArchetype::Random || run.board.len() <= 1 {
        return;
    }

    let role_key = |u: &CoreUnit| -> (i32, i32) {
        let id = u.card_id.as_str();
        let gid = u.graft.as_deref().map(|g| g.card_id.as_str());
        let has = |target: &str| id == target || gid == Some(target);
        let (pwr, hp) = u.total_stats(&run.catalog);

        let base_slot = if has("cultist") && !has("dragon_egg") {
            0
        } else if has("vanguard") || has("runeguard") || has("mimic") {
            1
        } else if has("dual_wielder")
            || has("pack_leader")
            || has("dragon_egg")
            || has("plague_drake")
        {
            2
        } else if has("knight") || has("vampire") {
            3
        } else if has("soulwarden") || has("paladin") {
            4
        } else if has("bannerman") || has("battle_mage") || has("apprentice") {
            5
        } else if has("squire") || has("druid") || has("thornblade") {
            6
        } else if has("beastmaster") || has("enchanter") {
            7
        } else if has("berserker") || has("doombringer") || has("captain") || has("hexer") {
            8
        } else if has("archer")
            || has("reaper")
            || has("necromancer")
            || has("lich")
            || has("treant")
            || has("grovekeeper")
        {
            9
        } else {
            5
        };

        (base_slot, -(pwr + hp))
    };

    run.board.sort_by_key(role_key);

    if run.board.len() >= 2 {
        let needs_ally_ahead = |u: &CoreUnit| {
            let id = u.card_id.as_str();
            let gid = u.graft.as_deref().map(|g| g.card_id.as_str());
            let has = |t: &str| id == t || gid == Some(t);
            has("bannerman") || has("battle_mage") || has("apprentice") || has("squire")
        };
        if needs_ally_ahead(&run.board[0])
            && let Some(pos) = run.board.iter().skip(1).position(|u| !needs_ally_ahead(u))
        {
            run.board.swap(0, pos + 1);
        }
    }

    for idx in 1..run.board.len() {
        let is_bm = run.board[idx].card_id == "battle_mage"
            || run.board[idx]
                .graft
                .as_deref()
                .is_some_and(|g| g.card_id == "battle_mage");
        let ahead_cultist = run.board[idx - 1].card_id == "cultist"
            || run.board[idx - 1]
                .graft
                .as_deref()
                .is_some_and(|g| g.card_id == "cultist");
        if is_bm && ahead_cultist && idx + 1 < run.board.len() {
            run.board.swap(idx, idx + 1);
        }
    }

    if run.board.len() >= 3
        && let Some(bm_pos) = run.board.iter().enumerate().skip(2).find_map(|(i, u)| {
            let is_helper = u.card_id == "bannerman"
                || u.card_id == "battle_mage"
                || u.graft
                    .as_deref()
                    .is_some_and(|g| g.card_id == "bannerman" || g.card_id == "battle_mage");
            is_helper.then_some(i)
        })
    {
        let u = run.board.remove(bm_pos);
        run.board.insert(1, u);
    }

    // Champion-specific Round 11-12 tactical slot positioning!
    if ctx.archetype == BotArchetype::ChampCounter
        && !ctx.blind_control
        && run.round >= 11
        && run.board.len() >= 4
    {
        // Helper: check whether unit at `slot` contains any card id in `ids` (host or graft)
        let has_any = |u: &CoreUnit, ids: &[&str]| -> bool {
            ids.contains(&u.card_id.as_str())
                || u.graft
                    .as_deref()
                    .is_some_and(|g| ids.contains(&g.card_id.as_str()))
        };

        // Sunforge Vanguard: preserve an existing Plague Drake or Mimic lead; otherwise promote one!
        if ctx.champ_id == "sunforge_vanguard"
            && !has_any(&run.board[0], &["plague_drake", "mimic"])
            && let Some(idx) = run
                .board
                .iter()
                .skip(1)
                .position(|u| has_any(u, &["plague_drake", "mimic"]))
        {
            run.board.swap(0, idx + 1);
        }

        // Briar Pack Alpha: lead with our strongest Shield-wall unit (Vanguard > Soulwarden >
        // Paladin/Knight with Shield) so 75-PWR single strikes bounce harmlessly off Shields!
        if ctx.champ_id == "briar_pack" && !has_any(&run.board[0], &["vanguard", "soulwarden"]) {
            if let Some(idx) = run
                .board
                .iter()
                .skip(1)
                .position(|u| has_any(u, &["vanguard"]))
            {
                run.board.swap(0, idx + 1);
            } else if let Some(idx) = run
                .board
                .iter()
                .skip(1)
                .position(|u| has_any(u, &["soulwarden", "paladin", "knight"]))
            {
                run.board.swap(0, idx + 1);
            }
        }

        // Mirror Citadel: prioritize Plague Drake in Slot 0 (3 AoE one-shots ALL 4 3-HP artillery
        // units on death!), else Berserker/Doombringer (3 dmg cleave deletes 1 artillery per strike!).
        if ctx.champ_id == "mirror_citadel" && !has_any(&run.board[0], &["plague_drake"]) {
            if let Some(idx) = run
                .board
                .iter()
                .skip(1)
                .position(|u| has_any(u, &["plague_drake"]))
            {
                run.board.swap(0, idx + 1);
            } else if !has_any(&run.board[0], &["berserker", "doombringer"])
                && let Some(idx) = run
                    .board
                    .iter()
                    .skip(1)
                    .position(|u| has_any(u, &["berserker", "doombringer"]))
            {
                run.board.swap(0, idx + 1);
            }
        }

        // Ashen Coven: lead with our biggest Thorns tank (Thornblade / Grovekeeper / high-Thorns
        // unit) so Vampire's triple-strike & Skeletons take maximum Thorns reflect, and keep
        // Captain/Runeguard safe in the back so Team Armor stays active all battle!
        if ctx.champ_id == "ashen_coven" {
            if run.board[0].total_shop_auras().thorns < 2
                && let Some((best_th_idx, _)) = run
                    .board
                    .iter()
                    .enumerate()
                    .skip(1)
                    .filter(|(_, u)| u.total_shop_auras().thorns >= 2)
                    .max_by_key(|(_, u)| {
                        let (p, h) = u.total_stats(&run.catalog);
                        i32::from(u.total_shop_auras().thorns) * 20 + p + h
                    })
            {
                run.board.swap(0, best_th_idx);
            }
            let last = run.board.len() - 1;
            if !has_any(&run.board[last], &["captain", "runeguard"])
                && let Some(arm_idx) = run.board[1..last]
                    .iter()
                    .position(|u| has_any(u, &["captain", "runeguard"]))
            {
                run.board.swap(arm_idx + 1, last);
            }
        }
    }
}

/// Runs one complete Shop Prep phase for `ctx.archetype`, returning `(offered_ids, bought_ids, evolved_ids)`.
fn play_prep_turn(
    run: &mut CoreRunState,
    ctx: &mut BotContext,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut offered_cards = Vec::new();
    let mut bought_cards = Vec::new();
    let mut evolved_fusions = Vec::new();

    for offer in run.shop.iter().flatten() {
        offered_cards.push(offer.card_id.clone());
    }

    resolve_pending_discovers(run, ctx);

    // Step 1: Evolve ready Level-2 True Fusion crests (with keep-vs-evolve tension check!)
    for i in 0..run.board.len() {
        if let FusionCrest::Ready { fusion_id } = run.fusion_crest(i) {
            if ctx.archetype == BotArchetype::Random || should_evolve_fusion(run, i, &fusion_id) {
                if let Ok(fid) = run.evolve_true_fusion(i) {
                    evolved_fusions.push(fid);
                    resolve_pending_discovers(run, ctx);
                }
            } else {
                ctx.fusions_held += 1;
            }
        }
    }

    // Step 2: Check ungraft pivots
    try_ungraft_pivots(run, ctx);

    // Step 3: Buy & Reroll loop
    let mut rerolls_used = 0usize;
    let max_rerolls = match ctx.archetype {
        BotArchetype::Random => 1,
        BotArchetype::Greedy => 2,
        _ => 4,
    };

    for _step in 0..16 {
        resolve_pending_discovers(run, ctx);
        if run.gold < CORE_BUY_COST {
            break;
        }

        let mut best: Option<(usize, i32, String)> = None;
        for (slot, offer_opt) in run.shop.iter().enumerate() {
            let Some(offer) = offer_opt else {
                continue;
            };
            let sc = evaluate_shop_offer(run, ctx, &offer.card_id);
            if best.as_ref().is_none_or(|(_, bsc, _)| sc > *bsc) {
                best = Some((slot, sc, offer.card_id.clone()));
            }
        }

        let Some((best_slot, best_score, best_id)) = best else {
            if run.gold >= CORE_REROLL_COST + CORE_BUY_COST
                && rerolls_used < max_rerolls
                && run.reroll().is_ok()
            {
                rerolls_used += 1;
                for offer in run.shop.iter().flatten() {
                    offered_cards.push(offer.card_id.clone());
                }
                continue;
            }
            break;
        };

        let threshold = match ctx.archetype {
            BotArchetype::Random => -999,
            BotArchetype::Greedy => {
                if run.board.len() < CORE_BOARD_SLOTS {
                    22
                } else {
                    48
                }
            }
            _ => {
                if run.board.len() < CORE_BOARD_SLOTS {
                    26
                } else if run.round <= 4 {
                    50
                } else {
                    66
                }
            }
        };

        if best_score < threshold
            && run.gold >= CORE_REROLL_COST + CORE_BUY_COST
            && rerolls_used < max_rerolls
            && run.reroll().is_ok()
        {
            rerolls_used += 1;
            for offer in run.shop.iter().flatten() {
                offered_cards.push(offer.card_id.clone());
            }
            continue;
        }

        let will_triple = count_ungrafted(run, &best_id) >= 2;
        if run.hand.len() >= CORE_HAND_SLOTS && !will_triple {
            if let Some(weak) = weakest_hand_idx(run, ctx) {
                let _ = run.sell_hand(weak);
            } else {
                break;
            }
        }

        if run.buy(best_slot).is_ok() {
            bought_cards.push(best_id);
            resolve_pending_discovers(run, ctx);
            try_ungraft_pivots(run, ctx);
        } else {
            break;
        }
    }

    if ctx.archetype != BotArchetype::Random {
        for slot in 0..run.shop.len() {
            if let Some(offer) = &run.shop[slot]
                && !offer.frozen
            {
                let cid = offer.card_id.clone();
                let sc = evaluate_shop_offer(run, ctx, &cid);
                if sc >= 115 {
                    let _ = run.toggle_freeze(slot);
                }
            }
        }
    }

    // Step 4: Deploy units from Hand up to 5 board slots
    while run.board.len() < CORE_BOARD_SLOTS && !run.hand.is_empty() {
        let pick_idx = if ctx.archetype == BotArchetype::Random {
            ctx.rng.gen_range(run.hand.len())
        } else {
            run.hand
                .iter()
                .enumerate()
                .max_by_key(|(_, u)| board_unit_power_score(run, ctx, u))
                .map(|(i, _)| i)
                .unwrap_or(0)
        };
        if run.deploy_from_hand(pick_idx, None).is_err() {
            break;
        }
    }

    // Step 5: Swap stronger Hand units onto Board
    if ctx.archetype != BotArchetype::Random && run.board.len() == CORE_BOARD_SLOTS {
        for _ in 0..3 {
            let best_hand = run
                .hand
                .iter()
                .enumerate()
                .max_by_key(|(_, u)| board_unit_power_score(run, ctx, u))
                .map(|(i, u)| (i, board_unit_power_score(run, ctx, u)));
            let worst_board = run
                .board
                .iter()
                .enumerate()
                .filter(|(_, u)| !u.is_grafted() && !u.is_true_fusion)
                .min_by_key(|(_, u)| board_unit_power_score(run, ctx, u))
                .map(|(i, u)| (i, board_unit_power_score(run, ctx, u)));
            if let (Some((hi, hs)), Some((bi, bs))) = (best_hand, worst_board)
                && hs > bs + 18
                && run.hand.len() < CORE_HAND_SLOTS
                && run.return_to_hand(bi).is_ok()
            {
                let _ = run.deploy_from_hand(hi, Some(bi));
                continue;
            }
            break;
        }
    }

    // Step 6: Board → Board curated True Fusion grafting
    if ctx.archetype != BotArchetype::Random && run.board.len() >= 3 {
        let mut merged_pair = true;
        while merged_pair {
            merged_pair = false;
            let mut found: Option<(usize, usize)> = None;
            'outer: for i in 0..run.board.len() {
                if run.board[i].is_grafted() {
                    continue;
                }
                for j in (i + 1)..run.board.len() {
                    if run.board[j].is_grafted() {
                        continue;
                    }
                    if run
                        .catalog
                        .fusion_for_pair(&run.board[i].card_id, &run.board[j].card_id)
                        .is_some()
                    {
                        let keep_i = run.board[i].bonus_pwr
                            + run.board[i].bonus_hp
                            + i32::from(run.board[i].shop_auras.total_charges()) * 3
                            >= run.board[j].bonus_pwr
                                + run.board[j].bonus_hp
                                + i32::from(run.board[j].shop_auras.total_charges()) * 3;
                        found = Some(if keep_i { (j, i) } else { (i, j) });
                        break 'outer;
                    }
                }
            }
            if let Some((src, host)) = found
                && (!run.hand.is_empty() || run.board.len() >= 4)
                && run.graft_board_to_board(src, host).is_ok()
            {
                merged_pair = true;
                if run.board.len() < CORE_BOARD_SLOTS && !run.hand.is_empty() {
                    let next_h = run
                        .hand
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, u)| board_unit_power_score(run, ctx, u))
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    let _ = run.deploy_from_hand(next_h, None);
                }
            }
        }
    }

    // Hand → Board Universal Grafting
    loop {
        if run.hand.is_empty() || run.board.is_empty() {
            break;
        }
        if ctx.archetype == BotArchetype::Random {
            if run.board.len() < CORE_BOARD_SLOTS || ctx.rng.gen_range(2) == 0 {
                break;
            }
            let ungrafted_hosts: Vec<usize> = run
                .board
                .iter()
                .enumerate()
                .filter(|(_, u)| !u.is_grafted())
                .map(|(i, _)| i)
                .collect();
            let ungrafted_hand: Vec<usize> = run
                .hand
                .iter()
                .enumerate()
                .filter(|(_, u)| !u.is_grafted())
                .map(|(i, _)| i)
                .collect();
            if ungrafted_hosts.is_empty() || ungrafted_hand.is_empty() {
                break;
            }
            let hi = ungrafted_hand[ctx.rng.gen_range(ungrafted_hand.len())];
            let bi = ungrafted_hosts[ctx.rng.gen_range(ungrafted_hosts.len())];
            if run.graft_from_hand(hi, bi).is_err() {
                break;
            }
            continue;
        }

        let mut best_pair: Option<(usize, usize, i32)> = None;
        for (hi, h_unit) in run.hand.iter().enumerate() {
            if h_unit.is_grafted() {
                continue;
            }
            let holding_pair = run.round < 10
                && !h_unit.golden
                && !h_unit.is_true_fusion
                && count_ungrafted(run, &h_unit.card_id) >= 2;

            for (bi, b_unit) in run.board.iter().enumerate() {
                if b_unit.is_grafted() {
                    continue;
                }
                let is_curated = run
                    .catalog
                    .fusion_for_pair(&b_unit.card_id, &h_unit.card_id)
                    .is_some();
                if holding_pair && !is_curated {
                    continue;
                }
                let sc = graft_pair_score(run, b_unit, h_unit);
                if best_pair.as_ref().is_none_or(|(_, _, bsc)| sc > *bsc) {
                    best_pair = Some((hi, bi, sc));
                }
            }
        }

        let min_graft_score = if run.round >= 10 { 10 } else { 32 };
        if let Some((hi, bi, sc)) = best_pair
            && sc >= min_graft_score
            && run.graft_from_hand(hi, bi).is_ok()
        {
            continue;
        }
        break;
    }

    // Step 7: Sell dead weight from Hand if gold would fund one more buy
    if ctx.archetype != BotArchetype::Random
        && run.gold > 0
        && run.gold < CORE_BUY_COST
        && run.hand.len() >= 3
        && run.round >= 6
    {
        let needed = (CORE_BUY_COST - run.gold) as usize;
        if needed <= 2 && run.hand.len() > needed {
            let mut sold_any = false;
            for _ in 0..needed {
                let sell_cand = run
                    .hand
                    .iter()
                    .enumerate()
                    .filter(|(_, u)| !u.golden && count_ungrafted(run, &u.card_id) < 2)
                    .min_by_key(|(_, u)| board_unit_power_score(run, ctx, u))
                    .map(|(i, _)| i);
                if let Some(idx) = sell_cand {
                    let _ = run.sell_hand(idx);
                    sold_any = true;
                }
            }
            if sold_any
                && run.gold >= CORE_BUY_COST
                && let Some((slot, _, id)) = run
                    .shop
                    .iter()
                    .enumerate()
                    .filter_map(|(s, o)| {
                        o.as_ref().map(|off| {
                            (
                                s,
                                evaluate_shop_offer(run, ctx, &off.card_id),
                                off.card_id.clone(),
                            )
                        })
                    })
                    .max_by_key(|(_, sc, _)| *sc)
                && run.buy(slot).is_ok()
            {
                bought_cards.push(id);
                resolve_pending_discovers(run, ctx);
                if !run.hand.is_empty() {
                    let hi = run.hand.len() - 1;
                    if let Some((bi, _)) = run
                        .board
                        .iter()
                        .enumerate()
                        .filter(|(_, u)| !u.is_grafted())
                        .map(|(bi, u)| (bi, graft_pair_score(run, u, &run.hand[hi])))
                        .filter(|(_, sc)| *sc >= 15)
                        .max_by_key(|(_, sc)| *sc)
                    {
                        let _ = run.graft_from_hand(hi, bi);
                    }
                }
            }
        }
    }

    optimize_board_order(run, ctx);

    if run.board.is_empty() && !run.hand.is_empty() {
        let _ = run.deploy_from_hand(0, None);
    }

    (offered_cards, bought_cards, evolved_fusions)
}

// ---------------------------------------------------------------------------
// Telemetry Aggregation & Simulation Runner
// ---------------------------------------------------------------------------

#[derive(Default)]
struct WinLossCounter {
    battles: usize,
    wins: f64,
}

impl WinLossCounter {
    fn record(&mut self, outcome: CombatOutcome) {
        self.battles += 1;
        self.wins += match outcome {
            CombatOutcome::Victory => 1.0,
            CombatOutcome::Draw => 0.5,
            CombatOutcome::Defeat => 0.0,
        };
    }

    fn rate(&self) -> f64 {
        if self.battles == 0 {
            0.0
        } else {
            self.wins / (self.battles as f64)
        }
    }
}

fn percentile(sorted: &[u32], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    f64::from(sorted[idx.min(sorted.len() - 1)])
}

fn median_u32(vals: &mut [u32]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_unstable();
    let mid = vals.len() / 2;
    if vals.len().is_multiple_of(2) {
        Some(f64::from(vals[mid - 1] + vals[mid]) / 2.0)
    } else {
        Some(f64::from(vals[mid]))
    }
}

fn board_total_stats(specs: &[CombatUnitSpec]) -> i32 {
    specs.iter().map(|u| u.pwr + u.hp).sum()
}

fn collect_spec_card_ids(specs: &[CombatUnitSpec]) -> Vec<String> {
    let mut ids = Vec::new();
    for u in specs {
        ids.push(u.card_id.clone());
        if let Some(g) = &u.graft_card_id {
            ids.push(g.clone());
        }
    }
    ids
}

/// Rebuilds full color membership from `CoreCatalog` definitions for both Host and Graft so a
/// True Fusion's secondary color is never lost when another card is grafted onto it.
fn collect_catalog_colors(catalog: &CoreCatalog, specs: &[CombatUnitSpec]) -> Vec<CardColor> {
    let mut cols = Vec::new();
    for u in specs {
        if let Some(def) = catalog.card(&u.card_id) {
            cols.push(def.primary);
            if let Some(sec) = def.secondary {
                cols.push(sec);
            }
        } else {
            cols.push(u.primary);
        }
        if let Some(gid) = &u.graft_card_id
            && let Some(gdef) = catalog.card(gid)
        {
            cols.push(gdef.primary);
            if let Some(sec) = gdef.secondary {
                cols.push(sec);
            }
        }
    }
    cols
}

/// Returns colors present on at least 3 units on the board (dominant color identity).
fn dominant_colors(catalog: &CoreCatalog, specs: &[CombatUnitSpec]) -> Vec<CardColor> {
    let mut counts: HashMap<CardColor, usize> = HashMap::new();
    for u in specs {
        let mut unit_cols = HashSet::new();
        if let Some(def) = catalog.card(&u.card_id) {
            unit_cols.insert(def.primary);
            if let Some(sec) = def.secondary {
                unit_cols.insert(sec);
            }
        }
        if let Some(gid) = &u.graft_card_id
            && let Some(gdef) = catalog.card(gid)
        {
            unit_cols.insert(gdef.primary);
            if let Some(sec) = gdef.secondary {
                unit_cols.insert(sec);
            }
        }
        for c in unit_cols {
            *counts.entry(c).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .filter(|(_, n)| *n >= 3)
        .map(|(c, _)| c)
        .collect()
}

/// Exact two-sided McNemar binomial p-value for discordant pairs `(c_only, b_only)`.
fn mcnemar_exact_two_sided_p(c_only: usize, b_only: usize) -> f64 {
    let n = c_only + b_only;
    if n == 0 {
        return 1.0;
    }
    let k = c_only.min(b_only);
    // Sum C(n, i) * 0.5^n for i = 0..=k using log-space / iterative binomial weights to avoid overflow
    let mut prob = 0.0f64;
    let mut term = 0.5f64.powi(n as i32);
    for i in 0..=k {
        prob += term;
        if i < k {
            term *= (n - i) as f64 / (i + 1) as f64;
        }
    }
    (2.0 * prob).min(1.0)
}

/// Runs a single full 12-round sprint for the given bot configuration and returns
/// `(reached_r12, r12_first_attempt_win, cleared, r12_ordering_gain)` where `r12_ordering_gain`
/// compares the exact same R12 board ordered with generic vs Champion-tailored ordering (`-1/0/+1`).
fn run_single_ab_sprint(
    catalog: &CoreCatalog,
    run_seed: u64,
    champ_idx: usize,
    blind_control: bool,
) -> (bool, bool, bool, i32) {
    let mut run = CoreRunState::with_catalog(catalog.clone(), run_seed);
    run.todays_champion_idx = champ_idx % run.champions.len().max(1);
    let champ_id = run.todays_champion().id.clone();

    let mut ctx = BotContext {
        archetype: BotArchetype::ChampCounter,
        champ_id: champ_id.clone(),
        blind_control,
        rng: SplitMix64::new(run_seed ^ 0xD1B5_4A32_D192_ED03),
        true_ungraft_pivots: 0,
        fusions_held: 0,
    };

    let mut reached_r12 = false;
    let mut first_r12_recorded = false;
    let mut r12_first_win = false;
    let mut ordering_gain = 0i32;

    for _ in 0..16 {
        if run.status != CoreRunStatus::InProgress {
            break;
        }
        if run.round >= CORE_MAX_ROUNDS {
            reached_r12 = true;
        }
        let _ = play_prep_turn(&mut run, &mut ctx);
        // On first R12 attempt of ChampCounter arm, replay the EXACT same R12 board with generic
        // ordering vs Champion-tailored ordering to isolate pure positioning delta!
        if run.round >= CORE_MAX_ROUNDS && !first_r12_recorded && !blind_control {
            let champ_units = run.todays_champion().units.clone();
            let mut generic_run = run.clone();
            let generic_ctx = BotContext {
                archetype: BotArchetype::ChampCounter,
                champ_id: champ_id.clone(),
                blind_control: true,
                rng: SplitMix64::new(run_seed ^ 0x1111_2222),
                true_ungraft_pivots: 0,
                fusions_held: 0,
            };
            optimize_board_order(&mut generic_run, &generic_ctx);
            let _ = generic_run.resolve_end_of_shop();
            let g_specs: Vec<CombatUnitSpec> = generic_run
                .board
                .iter()
                .map(|u| u.to_combat_spec(&generic_run.catalog))
                .collect();
            let mut tailored_run = run.clone();
            let _ = tailored_run.resolve_end_of_shop();
            let t_specs: Vec<CombatUnitSpec> = tailored_run
                .board
                .iter()
                .map(|u| u.to_combat_spec(&tailored_run.catalog))
                .collect();
            let g_win = fight_queue_clash(&g_specs, &champ_units).outcome == CombatOutcome::Victory;
            let t_win = fight_queue_clash(&t_specs, &champ_units).outcome == CombatOutcome::Victory;
            ordering_gain = i32::from(t_win) - i32::from(g_win);
        }
        let Ok(summary) = run.fight_round() else {
            break;
        };
        if summary.is_champion && !first_r12_recorded {
            first_r12_recorded = true;
            r12_first_win = summary.report.outcome == CombatOutcome::Victory;
        }
    }

    (
        reached_r12,
        r12_first_win,
        run.status == CoreRunStatus::ChampionVictory,
        ordering_gain,
    )
}

/// Runs the full headless simulation suite (sprints + paired A/B counterplay + seat-swapped PvP
/// league + equal-tier 380-pair graft probe).
pub fn simulate_runs(config: SimConfig) -> SimReport {
    let catalog = CoreCatalog::starter();
    let total_runs = config.runs.max(BotArchetype::ALL.len());

    let mut arch_runs: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_clears: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_r12_reached: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_r12_first_wins: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_r12_eventual_wins: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_rounds_sum: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_wins_sum: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_ungrafts: HashMap<BotArchetype, usize> = HashMap::new();
    let mut arch_pvp: HashMap<BotArchetype, WinLossCounter> = HashMap::new();

    let mut card_runs_picked: HashMap<String, usize> = HashMap::new();
    let mut card_offers: HashMap<String, usize> = HashMap::new();
    let mut card_buys: HashMap<String, usize> = HashMap::new();
    let mut card_first_rounds: HashMap<String, Vec<u32>> = HashMap::new();
    let mut card_sprint_wl: HashMap<String, WinLossCounter> = HashMap::new();
    let mut card_pvp_wl: HashMap<String, WinLossCounter> = HashMap::new();

    let mut color_appearances: HashMap<CardColor, usize> = HashMap::new();
    let mut color_sprint_wl: HashMap<CardColor, WinLossCounter> = HashMap::new();
    let mut color_pvp_wl: HashMap<CardColor, WinLossCounter> = HashMap::new();
    let mut color_dom_pvp_wl: HashMap<CardColor, WinLossCounter> = HashMap::new();

    #[derive(Default)]
    struct ChampAcc {
        title: String,
        total_runs: usize,
        total_clears: usize,
        generic_runs: usize,
        generic_clears: usize,
        counter_runs: usize,
        counter_clears: usize,
        generic_r12_attempts: usize,
        generic_r12_first_wins: usize,
        counter_r12_attempts: usize,
        counter_r12_first_wins: usize,
        ab_blind_r12_attempts: usize,
        ab_blind_r12_first_wins: usize,
        ab_blind_clears: usize,
        ab_counter_r12_attempts: usize,
        ab_counter_r12_first_wins: usize,
        ab_counter_clears: usize,
        ab_common_r12_pairs: usize,
        ab_common_blind_first_wins: usize,
        ab_common_counter_first_wins: usize,
        ab_discordant_counter_only: usize,
        ab_discordant_blind_only: usize,
        ab_ordering_gain_sum: i64,
        ab_total_pairs: usize,
    }
    let mut champ_acc: BTreeMap<String, ChampAcc> = BTreeMap::new();

    let mut all_turns: Vec<u32> = Vec::new();
    let mut fatigue_stalls = 0usize;
    let mut fatigue_event_battles = 0usize;
    let mut stall_shield_triggers = 0usize;
    let mut stall_armor_battles = 0usize;
    let mut stall_summons = 0usize;
    let mut blowouts_1turn = 0usize;
    let mut turn_cap_hits = 0usize;
    let mut first_graft_rounds: Vec<u32> = Vec::new();
    let mut first_golden_rounds: Vec<u32> = Vec::new();
    let mut first_fusion_rounds: Vec<u32> = Vec::new();
    let mut total_fusions_held = 0usize;
    let mut slots_6_7_battles = 0usize;
    let mut swarm_battles = 0usize;
    let mut swarm_slots_6_7_battles = 0usize;

    #[derive(Default)]
    struct RoundAcc {
        battles: usize,
        player_pwr_sum: i64,
        enemy_pwr_sum: i64,
        turns_sum: u64,
        wl: WinLossCounter,
        stalls: usize,
        blowouts: usize,
    }
    let mut round_acc: [RoundAcc; 13] = std::array::from_fn(|_| RoundAcc::default());

    const PVP_ROUNDS: [u32; 4] = [3, 6, 9, 12];
    let mut pvp_snapshots: HashMap<u32, Vec<(BotArchetype, Vec<CombatUnitSpec>)>> = HashMap::new();

    for run_idx in 0..total_runs {
        let archetype = BotArchetype::ALL[run_idx % BotArchetype::ALL.len()];
        let run_seed = config
            .seed
            .wrapping_add((run_idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut run = CoreRunState::with_catalog(catalog.clone(), run_seed);
        let champ_count = run.champions.len().max(1);
        run.todays_champion_idx = (run_idx / BotArchetype::ALL.len()) % champ_count;

        let champ_id = run.todays_champion().id.clone();
        let champ_title = run.todays_champion().title.clone();

        let mut ctx = BotContext {
            archetype,
            champ_id: champ_id.clone(),
            blind_control: false,
            rng: SplitMix64::new(run_seed ^ 0xD1B5_4A32_D192_ED03),
            true_ungraft_pivots: 0,
            fusions_held: 0,
        };

        let mut picked_this_run: HashSet<String> = HashSet::new();
        let mut captured_pvp_rounds: HashSet<u32> = HashSet::new();
        let mut first_graft_r: Option<u32> = None;
        let mut first_golden_r: Option<u32> = None;
        let mut first_fusion_r: Option<u32> = None;
        let mut reached_r12 = false;
        let mut first_r12_recorded = false;
        let mut r12_first_win = false;
        let mut r12_eventual_win = false;
        let mut max_round_reached = 1u32;

        for _turn_guard in 0..16 {
            if run.status != CoreRunStatus::InProgress {
                break;
            }
            let r = run.round;
            max_round_reached = max_round_reached.max(r);
            if r >= CORE_MAX_ROUNDS {
                reached_r12 = true;
            }

            let (offered, bought, evolved) = play_prep_turn(&mut run, &mut ctx);
            if archetype != BotArchetype::Random {
                for oid in offered {
                    *card_offers.entry(oid).or_default() += 1;
                }
                for bid in &bought {
                    *card_buys.entry(bid.clone()).or_default() += 1;
                }
            }
            for cid in bought {
                if picked_this_run.insert(cid.clone()) {
                    card_first_rounds.entry(cid).or_default().push(r);
                }
            }
            for fid in evolved {
                if picked_this_run.insert(fid.clone()) {
                    card_first_rounds.entry(fid).or_default().push(r);
                }
                if first_fusion_r.is_none() {
                    first_fusion_r = Some(r);
                }
            }

            for u in run.board.iter().chain(run.hand.iter()) {
                if picked_this_run.insert(u.card_id.clone()) {
                    card_first_rounds.entry(u.card_id.clone()).or_default().push(r);
                }
                if u.is_grafted() && first_graft_r.is_none() {
                    first_graft_r = Some(r);
                }
                if u.golden && first_golden_r.is_none() {
                    first_golden_r = Some(r);
                }
                if u.is_true_fusion && first_fusion_r.is_none() {
                    first_fusion_r = Some(r);
                }
            }

            // Capture pre-fight specs BEFORE combat rewards (run end-of-shop on a clone so PvP
            // snapshots contain exact BattleStart stats without post-combat Vampire HP!).
            let mut preview_clone = run.clone();
            let _ = preview_clone.resolve_end_of_shop();
            let pre_fight_you_specs: Vec<CombatUnitSpec> = preview_clone
                .board
                .iter()
                .map(|u| u.to_combat_spec(&preview_clone.catalog))
                .collect();
            let (_, _, enemy_specs) = run.build_round_opponent(r);

            let Ok(summary) = run.fight_round() else {
                break;
            };

            let turns = summary.report.turns;
            let has_fatigue_event = summary
                .report
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::Fatigue { .. }));
            all_turns.push(turns);
            if has_fatigue_event {
                fatigue_event_battles += 1;
            }
            if turns >= FATIGUE_START_TURN {
                fatigue_stalls += 1;
                let sh_trigs = summary
                    .report
                    .events
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            CombatEvent::AuraTriggered {
                                aura: UnitAuraKind::Shield,
                                ..
                            }
                        )
                    })
                    .count();
                let arm_active = summary.report.events.iter().any(|e| {
                    matches!(
                        e,
                        CombatEvent::TeamAuraTriggered {
                            aura: TeamAuraKind::Armor,
                            ..
                        }
                    )
                });
                let summons = summary
                    .report
                    .events
                    .iter()
                    .filter(|e| matches!(e, CombatEvent::UnitSummoned { .. }))
                    .count();
                stall_shield_triggers += sh_trigs;
                if arm_active {
                    stall_armor_battles += 1;
                }
                stall_summons += summons;
            }
            if turns <= 1 {
                blowouts_1turn += 1;
            }
            if turns >= MAX_COMBAT_TURNS {
                turn_cap_hits += 1;
            }

            if PVP_ROUNDS.contains(&r) && captured_pvp_rounds.insert(r) {
                pvp_snapshots
                    .entry(r)
                    .or_default()
                    .push((archetype, pre_fight_you_specs.clone()));
            }

            let expanded = summary.report.max_slots_reached[0] >= 6
                || summary.report.max_slots_reached[1] >= 6;
            if expanded {
                slots_6_7_battles += 1;
            }
            if archetype == BotArchetype::DeathSwarm {
                swarm_battles += 1;
                if summary.report.max_slots_reached[0] >= 6 {
                    swarm_slots_6_7_battles += 1;
                }
            }

            let ra = &mut round_acc[r.min(12) as usize];
            ra.battles += 1;
            ra.player_pwr_sum += i64::from(board_total_stats(&pre_fight_you_specs));
            ra.enemy_pwr_sum += i64::from(board_total_stats(&enemy_specs));
            ra.turns_sum += u64::from(turns);
            ra.wl.record(summary.report.outcome);
            if turns >= FATIGUE_START_TURN {
                ra.stalls += 1;
            }
            if turns <= 1 {
                ra.blowouts += 1;
            }

            if archetype != BotArchetype::Random {
                let unique_cards: HashSet<String> =
                    collect_spec_card_ids(&pre_fight_you_specs).into_iter().collect();
                for cid in unique_cards {
                    card_sprint_wl
                        .entry(cid)
                        .or_default()
                        .record(summary.report.outcome);
                }
                for col in collect_catalog_colors(&catalog, &pre_fight_you_specs) {
                    *color_appearances.entry(col).or_default() += 1;
                    color_sprint_wl
                        .entry(col)
                        .or_default()
                        .record(summary.report.outcome);
                }
            }

            if summary.is_champion {
                if !first_r12_recorded {
                    first_r12_recorded = true;
                    r12_first_win = summary.report.outcome == CombatOutcome::Victory;
                }
                if summary.report.outcome == CombatOutcome::Victory {
                    r12_eventual_win = true;
                }
            }
        }

        for cid in picked_this_run {
            *card_runs_picked.entry(cid).or_default() += 1;
        }
        if let Some(r) = first_graft_r {
            first_graft_rounds.push(r);
        }
        if let Some(r) = first_golden_r {
            first_golden_rounds.push(r);
        }
        if let Some(r) = first_fusion_r {
            first_fusion_rounds.push(r);
        }
        total_fusions_held += ctx.fusions_held;

        let cleared = run.status == CoreRunStatus::ChampionVictory;
        *arch_runs.entry(archetype).or_default() += 1;
        if cleared {
            *arch_clears.entry(archetype).or_default() += 1;
        }
        if reached_r12 {
            *arch_r12_reached.entry(archetype).or_default() += 1;
            if r12_first_win {
                *arch_r12_first_wins.entry(archetype).or_default() += 1;
            }
            if r12_eventual_win {
                *arch_r12_eventual_wins.entry(archetype).or_default() += 1;
            }
        }
        *arch_rounds_sum.entry(archetype).or_default() += max_round_reached as usize;
        *arch_wins_sum.entry(archetype).or_default() += run.wins as usize;
        *arch_ungrafts.entry(archetype).or_default() += ctx.true_ungraft_pivots;

        let ca = champ_acc.entry(champ_id).or_default();
        if ca.title.is_empty() {
            ca.title = champ_title;
        }
        ca.total_runs += 1;
        if cleared {
            ca.total_clears += 1;
        }
        if archetype.is_generic_skill_bot() {
            ca.generic_runs += 1;
            if cleared {
                ca.generic_clears += 1;
            }
            if reached_r12 {
                ca.generic_r12_attempts += 1;
                if r12_first_win {
                    ca.generic_r12_first_wins += 1;
                }
            }
        } else if archetype == BotArchetype::ChampCounter {
            ca.counter_runs += 1;
            if cleared {
                ca.counter_clears += 1;
            }
            if reached_r12 {
                ca.counter_r12_attempts += 1;
                if r12_first_win {
                    ca.counter_r12_first_wins += 1;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Paired Same-Seed Counterplay A/B Test (BlindControl vs ChampCounter)
    // -----------------------------------------------------------------------
    let champ_list = crate::core_run::seeded_champions(&catalog);
    for (c_idx, champ) in champ_list.iter().enumerate() {
        let ca = champ_acc.entry(champ.id.clone()).or_default();
        if ca.title.is_empty() {
            ca.title = champ.title.clone();
        }
        for k in 0..config.paired_ab_per_champion {
            let ab_seed = config
                .seed
                .wrapping_add(0xAB00_0000)
                .wrapping_add(((c_idx * 1000 + k) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let (b_r12, b_first, b_clr, _) = run_single_ab_sprint(&catalog, ab_seed, c_idx, true);
            let (c_r12, c_first, c_clr, ord_gain) =
                run_single_ab_sprint(&catalog, ab_seed, c_idx, false);
            ca.ab_total_pairs += 1;
            if b_r12 {
                ca.ab_blind_r12_attempts += 1;
                if b_first {
                    ca.ab_blind_r12_first_wins += 1;
                }
            }
            if b_clr {
                ca.ab_blind_clears += 1;
            }
            if c_r12 {
                ca.ab_counter_r12_attempts += 1;
                ca.ab_ordering_gain_sum += i64::from(ord_gain);
                if c_first {
                    ca.ab_counter_r12_first_wins += 1;
                }
            }
            if c_clr {
                ca.ab_counter_clears += 1;
            }
            if b_r12 && c_r12 {
                ca.ab_common_r12_pairs += 1;
                if b_first {
                    ca.ab_common_blind_first_wins += 1;
                }
                if c_first {
                    ca.ab_common_counter_first_wins += 1;
                }
                if c_first && !b_first {
                    ca.ab_discordant_counter_only += 1;
                } else if b_first && !c_first {
                    ca.ab_discordant_blind_only += 1;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Seat-Swapped Cross-Archetype PvP Snapshot League
    // (excludes Random from card/color/fusion balance metrics!)
    // -----------------------------------------------------------------------
    let mut pvp_rng = SplitMix64::new(config.seed ^ 0x5555_AAAA_1234_5678);
    let mut pvp_turns: Vec<u32> = Vec::new();
    let mut pvp_stalls = 0usize;
    let mut pvp_blowouts = 0usize;
    let mut pvp_turn_cap_hits = 0usize;

    for r in PVP_ROUNDS {
        let Some(pool) = pvp_snapshots.get(&r) else {
            continue;
        };
        if pool.len() < 2 {
            continue;
        }
        for _ in 0..config.pvp_matches_per_round {
            let a_idx = pvp_rng.gen_range(pool.len());
            let mut b_idx = pvp_rng.gen_range(pool.len() - 1);
            if b_idx >= a_idx {
                b_idx += 1;
            }
            let (arch_a, ref board_a) = pool[a_idx];
            let (arch_b, ref board_b) = pool[b_idx];

            // Run both seat orders (`A vs B` and `B vs A`) to cancel first-actor bias!
            for swapped in [false, true] {
                let (rep, out_a, out_b) = if !swapped {
                    let rep = fight_queue_clash(board_a, board_b);
                    let oa = rep.outcome;
                    let ob = match oa {
                        CombatOutcome::Victory => CombatOutcome::Defeat,
                        CombatOutcome::Defeat => CombatOutcome::Victory,
                        CombatOutcome::Draw => CombatOutcome::Draw,
                    };
                    (rep, oa, ob)
                } else {
                    let rep = fight_queue_clash(board_b, board_a);
                    let ob = rep.outcome;
                    let oa = match ob {
                        CombatOutcome::Victory => CombatOutcome::Defeat,
                        CombatOutcome::Defeat => CombatOutcome::Victory,
                        CombatOutcome::Draw => CombatOutcome::Draw,
                    };
                    (rep, oa, ob)
                };

                pvp_turns.push(rep.turns);
                if rep.turns >= FATIGUE_START_TURN {
                    pvp_stalls += 1;
                }
                if rep.turns <= 1 {
                    pvp_blowouts += 1;
                }
                if rep.turns >= MAX_COMBAT_TURNS {
                    pvp_turn_cap_hits += 1;
                }

                arch_pvp.entry(arch_a).or_default().record(out_a);
                arch_pvp.entry(arch_b).or_default().record(out_b);

                // Exclude Random from card/color/fusion PvP balance telemetry!
                if arch_a != BotArchetype::Random && arch_b != BotArchetype::Random {
                    for cid in collect_spec_card_ids(board_a)
                        .into_iter()
                        .collect::<HashSet<_>>()
                    {
                        card_pvp_wl.entry(cid).or_default().record(out_a);
                    }
                    for cid in collect_spec_card_ids(board_b)
                        .into_iter()
                        .collect::<HashSet<_>>()
                    {
                        card_pvp_wl.entry(cid).or_default().record(out_b);
                    }
                    for col in collect_catalog_colors(&catalog, board_a)
                        .into_iter()
                        .collect::<HashSet<_>>()
                    {
                        color_pvp_wl.entry(col).or_default().record(out_a);
                    }
                    for col in collect_catalog_colors(&catalog, board_b)
                        .into_iter()
                        .collect::<HashSet<_>>()
                    {
                        color_pvp_wl.entry(col).or_default().record(out_b);
                    }
                    for col in dominant_colors(&catalog, board_a) {
                        color_dom_pvp_wl.entry(col).or_default().record(out_a);
                    }
                    for col in dominant_colors(&catalog, board_b) {
                        color_dom_pvp_wl.entry(col).or_default().record(out_b);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Equal-Tier, Seat-Swapped 380-Pair Graft Stress Probe
    // -----------------------------------------------------------------------
    let (graft_probe, graft_probe_flags) = if config.run_graft_probe {
        run_graft_stress_probe(&catalog)
    } else {
        (GraftProbeSummary::default(), Vec::new())
    };

    // -----------------------------------------------------------------------
    // Assemble Report
    // -----------------------------------------------------------------------
    let archetypes: Vec<ArchetypeStats> = BotArchetype::ALL
        .iter()
        .map(|&a| {
            let runs = arch_runs.get(&a).copied().unwrap_or(0);
            let clears = arch_clears.get(&a).copied().unwrap_or(0);
            let r12 = arch_r12_reached.get(&a).copied().unwrap_or(0);
            let r12_f = arch_r12_first_wins.get(&a).copied().unwrap_or(0);
            let r12_e = arch_r12_eventual_wins.get(&a).copied().unwrap_or(0);
            let r_sum = arch_rounds_sum.get(&a).copied().unwrap_or(0);
            let w_sum = arch_wins_sum.get(&a).copied().unwrap_or(0);
            let pvp = arch_pvp.get(&a);
            ArchetypeStats {
                archetype: a.name().to_string(),
                runs,
                champion_clears: clears,
                clear_rate: if runs > 0 { clears as f64 / runs as f64 } else { 0.0 },
                r12_reached: r12,
                r12_reach_rate: if runs > 0 { r12 as f64 / runs as f64 } else { 0.0 },
                r12_first_win_rate: if r12 > 0 { r12_f as f64 / r12 as f64 } else { 0.0 },
                r12_eventual_win_rate: if r12 > 0 { r12_e as f64 / r12 as f64 } else { 0.0 },
                avg_rounds_reached: if runs > 0 { r_sum as f64 / runs as f64 } else { 0.0 },
                avg_wins: if runs > 0 { w_sum as f64 / runs as f64 } else { 0.0 },
                pvp_battles: pvp.map_or(0, |c| c.battles),
                pvp_win_rate: pvp.map_or(0.0, WinLossCounter::rate),
                true_ungraft_pivots: arch_ungrafts.get(&a).copied().unwrap_or(0),
            }
        })
        .collect();

    let build_card_tel = |is_fusion: bool| -> Vec<CardTelemetry> {
        catalog
            .cards
            .iter()
            .filter(|c| c.is_fusion == is_fusion)
            .map(|c| {
                let picked = card_runs_picked.get(&c.id).copied().unwrap_or(0);
                let offers = card_offers.get(&c.id).copied().unwrap_or(0);
                let buys = card_buys.get(&c.id).copied().unwrap_or(0);
                let s_wl = card_sprint_wl.get(&c.id);
                let p_wl = card_pvp_wl.get(&c.id);
                let mut rounds = card_first_rounds.get(&c.id).cloned().unwrap_or_default();
                let color_label = if let Some(sec) = c.secondary {
                    format!("{}/{}", color_name(c.primary), color_name(sec))
                } else {
                    color_name(c.primary).to_string()
                };
                CardTelemetry {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    color: color_label,
                    tier: c.tier,
                    is_fusion,
                    runs_picked: picked,
                    pick_rate: picked as f64 / total_runs as f64,
                    shop_offers: offers,
                    shop_buys: buys,
                    offer_to_buy_rate: if offers > 0 {
                        buys as f64 / offers as f64
                    } else {
                        0.0
                    },
                    sprint_battles: s_wl.map_or(0, |w| w.battles),
                    sprint_win_rate: s_wl.map_or(0.0, WinLossCounter::rate),
                    pvp_battles: p_wl.map_or(0, |w| w.battles),
                    pvp_win_rate: p_wl.map_or(0.0, WinLossCounter::rate),
                    median_first_round: median_u32(&mut rounds),
                }
            })
            .collect()
    };

    let base_cards = build_card_tel(false);
    let fusions = build_card_tel(true);

    let total_color_apps: usize = color_appearances.values().sum();
    let colors: Vec<ColorTelemetry> = [
        CardColor::Solar,
        CardColor::Crimson,
        CardColor::Cobalt,
        CardColor::Emerald,
        CardColor::Violet,
    ]
    .iter()
    .map(|&col| {
        let apps = color_appearances.get(&col).copied().unwrap_or(0);
        let s_wl = color_sprint_wl.get(&col);
        let p_wl = color_pvp_wl.get(&col);
        let d_wl = color_dom_pvp_wl.get(&col);
        ColorTelemetry {
            color: color_name(col).to_string(),
            unit_appearances: apps,
            pick_share: if total_color_apps > 0 {
                apps as f64 / total_color_apps as f64
            } else {
                0.0
            },
            sprint_battles: s_wl.map_or(0, |w| w.battles),
            sprint_win_rate: s_wl.map_or(0.0, WinLossCounter::rate),
            pvp_battles: p_wl.map_or(0, |w| w.battles),
            pvp_win_rate: p_wl.map_or(0.0, WinLossCounter::rate),
            dominant_pvp_battles: d_wl.map_or(0, |w| w.battles),
            dominant_pvp_win_rate: d_wl.map_or(0.0, WinLossCounter::rate),
        }
    })
    .collect();

    let mut tot_gen_runs = 0usize;
    let mut tot_gen_clears = 0usize;
    let mut tot_cnt_runs = 0usize;
    let mut tot_cnt_clears = 0usize;
    let mut tot_gen_r12_att = 0usize;
    let mut tot_gen_r12_first = 0usize;
    let mut tot_cnt_r12_att = 0usize;
    let mut tot_cnt_r12_first = 0usize;
    let mut tot_ab_pairs = 0usize;
    let mut tot_ab_b_first = 0usize;
    let mut tot_ab_c_first = 0usize;
    let mut tot_ab_cmn_pairs = 0usize;
    let mut tot_ab_cmn_b_first = 0usize;
    let mut tot_ab_cmn_c_first = 0usize;

    let champions: Vec<ChampionTelemetry> = champ_acc
        .into_iter()
        .map(|(id, ca)| {
            tot_gen_runs += ca.generic_runs;
            tot_gen_clears += ca.generic_clears;
            tot_cnt_runs += ca.counter_runs;
            tot_cnt_clears += ca.counter_clears;
            tot_gen_r12_att += ca.generic_r12_attempts;
            tot_gen_r12_first += ca.generic_r12_first_wins;
            tot_cnt_r12_att += ca.counter_r12_attempts;
            tot_cnt_r12_first += ca.counter_r12_first_wins;
            tot_ab_pairs += ca.ab_total_pairs;
            tot_ab_b_first += ca.ab_blind_r12_first_wins;
            tot_ab_c_first += ca.ab_counter_r12_first_wins;
            tot_ab_cmn_pairs += ca.ab_common_r12_pairs;
            tot_ab_cmn_b_first += ca.ab_common_blind_first_wins;
            tot_ab_cmn_c_first += ca.ab_common_counter_first_wins;

            let gen_cr = if ca.generic_runs > 0 {
                ca.generic_clears as f64 / ca.generic_runs as f64
            } else {
                0.0
            };
            let cnt_cr = if ca.counter_runs > 0 {
                ca.counter_clears as f64 / ca.counter_runs as f64
            } else {
                0.0
            };
            let gen_r12 = if ca.generic_r12_attempts > 0 {
                ca.generic_r12_first_wins as f64 / ca.generic_r12_attempts as f64
            } else {
                0.0
            };
            let cnt_r12 = if ca.counter_r12_attempts > 0 {
                ca.counter_r12_first_wins as f64 / ca.counter_r12_attempts as f64
            } else {
                0.0
            };
            let ab_b_f = if ca.ab_total_pairs > 0 {
                ca.ab_blind_r12_first_wins as f64 / ca.ab_total_pairs as f64
            } else {
                0.0
            };
            let ab_c_f = if ca.ab_total_pairs > 0 {
                ca.ab_counter_r12_first_wins as f64 / ca.ab_total_pairs as f64
            } else {
                0.0
            };
            let ab_cmn_b = if ca.ab_common_r12_pairs > 0 {
                ca.ab_common_blind_first_wins as f64 / ca.ab_common_r12_pairs as f64
            } else {
                0.0
            };
            let ab_cmn_c = if ca.ab_common_r12_pairs > 0 {
                ca.ab_common_counter_first_wins as f64 / ca.ab_common_r12_pairs as f64
            } else {
                0.0
            };
            let ab_b_clr = if ca.ab_total_pairs > 0 {
                ca.ab_blind_clears as f64 / ca.ab_total_pairs as f64
            } else {
                0.0
            };
            let ab_c_clr = if ca.ab_total_pairs > 0 {
                ca.ab_counter_clears as f64 / ca.ab_total_pairs as f64
            } else {
                0.0
            };
            let ab_b_reach = if ca.ab_total_pairs > 0 {
                ca.ab_blind_r12_attempts as f64 / ca.ab_total_pairs as f64
            } else {
                0.0
            };
            let ab_c_reach = if ca.ab_total_pairs > 0 {
                ca.ab_counter_r12_attempts as f64 / ca.ab_total_pairs as f64
            } else {
                0.0
            };
            let ab_ord_delta = if ca.ab_counter_r12_attempts > 0 {
                ca.ab_ordering_gain_sum as f64 / ca.ab_counter_r12_attempts as f64
            } else {
                0.0
            };
            let ab_p = mcnemar_exact_two_sided_p(
                ca.ab_discordant_counter_only,
                ca.ab_discordant_blind_only,
            );
            ChampionTelemetry {
                id,
                title: ca.title,
                total_runs: ca.total_runs,
                total_clears: ca.total_clears,
                overall_clear_rate: if ca.total_runs > 0 {
                    ca.total_clears as f64 / ca.total_runs as f64
                } else {
                    0.0
                },
                generic_runs: ca.generic_runs,
                generic_clear_rate: gen_cr,
                counter_runs: ca.counter_runs,
                counter_clear_rate: cnt_cr,
                counterability_delta: cnt_cr - gen_cr,
                generic_r12_first_win_rate: gen_r12,
                counter_r12_first_win_rate: cnt_r12,
                r12_first_counter_delta: cnt_r12 - gen_r12,
                ab_blind_r12_reach_rate: ab_b_reach,
                ab_counter_r12_reach_rate: ab_c_reach,
                ab_blind_first_win_rate: ab_b_f,
                ab_counter_first_win_rate: ab_c_f,
                ab_first_delta: ab_c_f - ab_b_f,
                ab_common_r12_pairs: ca.ab_common_r12_pairs,
                ab_common_blind_first_win_rate: ab_cmn_b,
                ab_common_counter_first_win_rate: ab_cmn_c,
                ab_common_first_delta: ab_cmn_c - ab_cmn_b,
                ab_discordant_counter_only: ca.ab_discordant_counter_only,
                ab_discordant_blind_only: ca.ab_discordant_blind_only,
                ab_mcnemar_p: ab_p,
                ab_ordering_delta: ab_ord_delta,
                ab_blind_clear_rate: ab_b_clr,
                ab_counter_clear_rate: ab_c_clr,
                ab_clear_delta: ab_c_clr - ab_b_clr,
            }
        })
        .collect();

    let overall_generic_clear_rate = if tot_gen_runs > 0 {
        tot_gen_clears as f64 / tot_gen_runs as f64
    } else {
        0.0
    };
    let overall_counter_clear_rate = if tot_cnt_runs > 0 {
        tot_cnt_clears as f64 / tot_cnt_runs as f64
    } else {
        0.0
    };
    let overall_generic_r12_first_win_rate = if tot_gen_r12_att > 0 {
        tot_gen_r12_first as f64 / tot_gen_r12_att as f64
    } else {
        0.0
    };
    let overall_counter_r12_first_win_rate = if tot_cnt_r12_att > 0 {
        tot_cnt_r12_first as f64 / tot_cnt_r12_att as f64
    } else {
        0.0
    };
    let overall_ab_blind_first_win_rate = if tot_ab_pairs > 0 {
        tot_ab_b_first as f64 / tot_ab_pairs as f64
    } else {
        0.0
    };
    let overall_ab_counter_first_win_rate = if tot_ab_pairs > 0 {
        tot_ab_c_first as f64 / tot_ab_pairs as f64
    } else {
        0.0
    };
    let _overall_ab_cmn_delta = if tot_ab_cmn_pairs > 0 {
        (tot_ab_cmn_c_first as f64 - tot_ab_cmn_b_first as f64) / tot_ab_cmn_pairs as f64
    } else {
        0.0
    };

    all_turns.sort_unstable();
    pvp_turns.sort_unstable();
    let total_battles = all_turns.len();
    let total_pvp_battles = pvp_turns.len();
    let total_true_ungraft_pivots: usize = arch_ungrafts.values().sum();

    let stall_attribution = StallAttribution {
        stalled_battles: fatigue_stalls,
        fatigue_event_battles,
        avg_shield_triggers_in_stalls: if fatigue_stalls > 0 {
            stall_shield_triggers as f64 / fatigue_stalls as f64
        } else {
            0.0
        },
        armor_active_pct_in_stalls: if fatigue_stalls > 0 {
            stall_armor_battles as f64 / fatigue_stalls as f64
        } else {
            0.0
        },
        avg_summons_in_stalls: if fatigue_stalls > 0 {
            stall_summons as f64 / fatigue_stalls as f64
        } else {
            0.0
        },
    };

    let pacing = PacingTelemetry {
        total_battles,
        median_turns: percentile(&all_turns, 0.5),
        p90_turns: percentile(&all_turns, 0.9),
        max_turns: all_turns.last().copied().unwrap_or(0),
        fatigue_stall_rate: if total_battles > 0 {
            fatigue_stalls as f64 / total_battles as f64
        } else {
            0.0
        },
        blowout_1turn_rate: if total_battles > 0 {
            blowouts_1turn as f64 / total_battles as f64
        } else {
            0.0
        },
        turn_cap_hits,
        pvp_battles: total_pvp_battles,
        pvp_median_turns: percentile(&pvp_turns, 0.5),
        pvp_p90_turns: percentile(&pvp_turns, 0.9),
        pvp_stall_rate: if total_pvp_battles > 0 {
            pvp_stalls as f64 / total_pvp_battles as f64
        } else {
            0.0
        },
        pvp_blowout_rate: if total_pvp_battles > 0 {
            pvp_blowouts as f64 / total_pvp_battles as f64
        } else {
            0.0
        },
        pvp_turn_cap_hits,
        runs_with_graft: first_graft_rounds.len(),
        graft_run_rate: first_graft_rounds.len() as f64 / total_runs as f64,
        median_first_graft_round: median_u32(&mut first_graft_rounds),
        runs_with_golden: first_golden_rounds.len(),
        golden_run_rate: first_golden_rounds.len() as f64 / total_runs as f64,
        median_first_golden_round: median_u32(&mut first_golden_rounds),
        runs_with_fusion: first_fusion_rounds.len(),
        fusion_run_rate: first_fusion_rounds.len() as f64 / total_runs as f64,
        median_first_fusion_round: median_u32(&mut first_fusion_rounds),
        total_true_ungraft_pivots,
        fusions_held_for_tempo: total_fusions_held,
        combat_slots_6_7_rate: if total_battles > 0 {
            slots_6_7_battles as f64 / total_battles as f64
        } else {
            0.0
        },
        swarm_combat_slots_6_7_rate: if swarm_battles > 0 {
            swarm_slots_6_7_battles as f64 / swarm_battles as f64
        } else {
            0.0
        },
        stall_attribution,
    };

    let round_curve: Vec<RoundCurvePoint> = (1..=12u32)
        .map(|r| {
            let ra = &round_acc[r as usize];
            RoundCurvePoint {
                round: r,
                battles: ra.battles,
                avg_player_power: if ra.battles > 0 {
                    ra.player_pwr_sum as f64 / ra.battles as f64
                } else {
                    0.0
                },
                avg_enemy_power: if ra.battles > 0 {
                    ra.enemy_pwr_sum as f64 / ra.battles as f64
                } else {
                    0.0
                },
                avg_turns: if ra.battles > 0 {
                    ra.turns_sum as f64 / ra.battles as f64
                } else {
                    0.0
                },
                player_win_rate: ra.wl.rate(),
                stall_rate: if ra.battles > 0 {
                    ra.stalls as f64 / ra.battles as f64
                } else {
                    0.0
                },
                blowout_rate: if ra.battles > 0 {
                    ra.blowouts as f64 / ra.battles as f64
                } else {
                    0.0
                },
            }
        })
        .collect();

    // -----------------------------------------------------------------------
    // Automated Anomaly Flags
    // -----------------------------------------------------------------------
    let mut flags = Vec::new();
    if pacing.turn_cap_hits > 0 || pacing.pvp_turn_cap_hits > 0 {
        flags.push(format!(
            "INFINITE_LOOP_OR_CAP: {} sprint + {} PvP battles hit MAX_COMBAT_TURNS ({})",
            pacing.turn_cap_hits, pacing.pvp_turn_cap_hits, MAX_COMBAT_TURNS
        ));
    }
    if pacing.fatigue_stall_rate > 0.06 {
        flags.push(format!(
            "HIGH_SPRINT_STALL_RATE: {:.1}% of sprint battles hit Turn 12+ fatigue (>6%)",
            pacing.fatigue_stall_rate * 100.0
        ));
    }
    if pacing.pvp_stall_rate > 0.06 {
        flags.push(format!(
            "HIGH_PVP_STALL_RATE: {:.1}% of PvP battles hit Turn 12+ fatigue (>6%)",
            pacing.pvp_stall_rate * 100.0
        ));
    }
    if pacing.blowout_1turn_rate > 0.10 {
        flags.push(format!(
            "HIGH_BLOWOUT_RATE: {:.1}% of sprint battles ended in <=1 turn (>10%)",
            pacing.blowout_1turn_rate * 100.0
        ));
    }
    for c in &base_cards {
        if c.runs_picked == 0 {
            flags.push(format!("DEAD_BASE_CARD: {} had 0% pick rate", c.name));
        }
        if c.pvp_battles >= 40 && c.pvp_win_rate > 0.70 {
            flags.push(format!(
                "OPPRESSIVE_BASE_CARD: {} PvP win-rate {:.1}% (>70%, n={})",
                c.name,
                c.pvp_win_rate * 100.0,
                c.pvp_battles
            ));
        }
        if c.pvp_battles >= 40 && c.pvp_win_rate < 0.30 {
            flags.push(format!(
                "TRAP_BASE_CARD: {} PvP win-rate {:.1}% (<30%, n={})",
                c.name,
                c.pvp_win_rate * 100.0,
                c.pvp_battles
            ));
        }
    }
    for f in &fusions {
        if f.runs_picked == 0 {
            flags.push(format!("DEAD_FUSION: {} had 0% evolution rate", f.name));
        }
        if f.pvp_battles >= 30 && f.pvp_win_rate > 0.70 {
            flags.push(format!(
                "OPPRESSIVE_FUSION: {} PvP win-rate {:.1}% (>70%, n={})",
                f.name,
                f.pvp_win_rate * 100.0,
                f.pvp_battles
            ));
        }
    }
    for col in &colors {
        if col.dominant_pvp_battles >= 40 && col.dominant_pvp_win_rate > 0.70 {
            flags.push(format!(
                "OPPRESSIVE_DOMINANT_COLOR: {} dominant PvP win-rate {:.1}% (>70%)",
                col.color,
                col.dominant_pvp_win_rate * 100.0
            ));
        }
    }
    flags.extend(graft_probe_flags);

    SimReport {
        config,
        archetypes,
        base_cards,
        fusions,
        colors,
        champions,
        overall_generic_clear_rate,
        overall_counter_clear_rate,
        overall_counterability_delta: overall_counter_clear_rate - overall_generic_clear_rate,
        overall_generic_r12_first_win_rate,
        overall_counter_r12_first_win_rate,
        overall_r12_first_counter_delta: overall_counter_r12_first_win_rate
            - overall_generic_r12_first_win_rate,
        overall_ab_blind_first_win_rate,
        overall_ab_counter_first_win_rate,
        overall_ab_first_delta: overall_ab_counter_first_win_rate - overall_ab_blind_first_win_rate,
        pacing,
        round_curve,
        graft_probe,
        flags,
    }
}

/// Equal-tier, shop-simulated, seat-swapped 400-pair graft stress probe (all `20 × 20` pairs
/// including legal duplicates, plus Golden/True-Fusion regraft checks & hold-vs-evolve replay).
/// Every tested pair gets a tier-matched stat budget and 3 simulated End-of-Shop phases so shop
/// scalers (`Squire`, `Druid`, `Treant`, `Enchanter`) are evaluated fairly alongside combat ideas.
/// Flags statistical outliers (`> mean + 2.2σ && > 85%`) and any turn-cap hits.
fn run_graft_stress_probe(catalog: &CoreCatalog) -> (GraftProbeSummary, Vec<String>) {
    let bases: Vec<&str> = catalog.base_cards().map(|c| c.id.as_str()).collect();

    // Build a 3-unit R6-scale squad in a mini CoreRunState, normalize every unit to an equal
    // R6 tier-matched stat budget (sum PWR+HP = 24 before 1 End-of-Shop phase), matching a real
    // R6 shop-to-battle turn so shop scalers earn realistic value alongside combat ideas!
    let build_shop_sim_squad = |slots: [(&str, &str); 3]| -> Vec<CombatUnitSpec> {
        let mut run = CoreRunState::with_catalog(catalog.clone(), 0x7777);
        run.board.clear();
        run.hand.clear();
        for (h_id, g_id) in slots {
            let mut host = run.alloc_unit(h_id, false);
            let graft = run.alloc_unit(g_id, false);
            host.graft = Some(Box::new(graft));
            let (cur_p, cur_h) = host.total_stats(&run.catalog);
            // R6 equal starting budget: 24 total stats (distributed evenly onto Host A)
            let diff = 24 - (cur_p + cur_h);
            host.bonus_pwr += diff / 2;
            host.bonus_hp += diff - (diff / 2);
            run.board.push(host);
        }
        let _ = run.resolve_end_of_shop();
        run.board
            .iter()
            .map(|u| u.to_combat_spec(&run.catalog))
            .collect()
    };

    // 10 equal-tier control replacement pairs spanning all 5 colors & tiers in the EXACT same
    // lineup (`knight+captain`, `archer+hexer`), excluding Treant from the control gauntlet so
    // Treant cannot self-cancel its own variance.
    let control_pairs: [(&str, &str); 10] = [
        ("knight", "archer"),
        ("squire", "druid"),
        ("dual_wielder", "berserker"),
        ("captain", "hexer"),
        ("mimic", "apprentice"),
        ("beastmaster", "reaper"),
        ("dragon_egg", "cultist"),
        ("paladin", "vampire"),
        ("bannerman", "necromancer"),
        ("druid", "enchanter"),
    ];
    let benchmarks: Vec<Vec<CombatUnitSpec>> = control_pairs
        .iter()
        .map(|&(ch, cg)| {
            let needs_ahead = matches!(ch, "bannerman" | "apprentice" | "squire" | "druid")
                || matches!(cg, "bannerman" | "apprentice" | "squire" | "druid");
            if needs_ahead {
                build_shop_sim_squad([("knight", "captain"), (ch, cg), ("archer", "hexer")])
            } else {
                build_shop_sim_squad([(ch, cg), ("knight", "captain"), ("archer", "hexer")])
            }
        })
        .collect();

    let mut results = Vec::with_capacity(bases.len() * bases.len());
    let mut per_card_acc: HashMap<&str, (f64, usize)> = HashMap::new();
    let mut flags = Vec::new();
    let mut cap_hits = 0usize;
    let mut seat_pairs_total = 0usize;
    let mut seat_pairs_disagreed = 0usize;

    // Test ALL 20 × 20 = 400 pairs (including legal duplicate grafts like Knight+Knight, Cultist+Cultist!)
    for &h in &bases {
        for &g in &bases {
            let needs_ahead = matches!(
                h,
                "bannerman" | "apprentice" | "squire" | "druid"
            ) || matches!(g, "bannerman" | "apprentice" | "squire" | "druid");
            let squad = if needs_ahead {
                build_shop_sim_squad([("knight", "captain"), (h, g), ("archer", "hexer")])
            } else {
                build_shop_sim_squad([(h, g), ("knight", "captain"), ("archer", "hexer")])
            };

            let mut wl = WinLossCounter::default();
            let mut turns_sum = 0u32;
            let mut max_t = 0u32;

            for opp in &benchmarks {
                let rep_a = fight_queue_clash(&squad, opp);
                let out_a = rep_a.outcome;
                let rep_b = fight_queue_clash(opp, &squad);
                let out_b = match rep_b.outcome {
                    CombatOutcome::Victory => CombatOutcome::Defeat,
                    CombatOutcome::Defeat => CombatOutcome::Victory,
                    CombatOutcome::Draw => CombatOutcome::Draw,
                };
                seat_pairs_total += 1;
                if out_a != out_b {
                    seat_pairs_disagreed += 1;
                }
                for (rep, out) in [(rep_a, out_a), (rep_b, out_b)] {
                    wl.record(out);
                    turns_sum += rep.turns;
                    max_t = max_t.max(rep.turns);
                    if rep.turns >= MAX_COMBAT_TURNS {
                        cap_hits += 1;
                    }
                }
            }

            let wr = wl.rate();
            let entry_h = per_card_acc.entry(h).or_default();
            entry_h.0 += wr;
            entry_h.1 += 1;
            if h != g {
                let entry_g = per_card_acc.entry(g).or_default();
                entry_g.0 += wr;
                entry_g.1 += 1;
            }

            results.push(GraftPairOutlier {
                host_id: h.to_string(),
                graft_id: g.to_string(),
                win_rate: wr,
                avg_turns: f64::from(turns_sum) / (benchmarks.len() * 2) as f64,
                max_turns: max_t,
            });
        }
    }

    // Golden parent + True Fusion regraft stress check (all 10 True Fusions regrafted with T3 carries)
    let mut golden_fusion_regraft_cap_hits = 0usize;
    let t3_partners = ["paladin", "berserker", "enchanter", "treant", "vampire"];
    for fusion in catalog.fusion_cards() {
        for &partner in &t3_partners {
            let mut run = CoreRunState::with_catalog(catalog.clone(), 0x9999);
            run.board.clear();
            let mut fu = run.alloc_unit(&fusion.id, true);
            fu.golden = true;
            let p = run.alloc_unit(partner, false);
            fu.graft = Some(Box::new(p));
            run.board.push(fu);
            let _ = run.resolve_end_of_shop();
            let specs = vec![run.board[0].to_combat_spec(&run.catalog)];
            let rep = fight_queue_clash(&specs, &benchmarks[0]);
            if rep.turns >= MAX_COMBAT_TURNS {
                golden_fusion_regraft_cap_hits += 1;
            }
        }
    }

    // Multi-round Hold-vs-Evolve replay across all 10 True Fusions × 10 controls × 2 seats (n=200):
    // From the same R5 prep state (ready Fusion crest), Branch A evolves immediately + picks
    // Discover + grafts onto fresh slot, while Branch B holds the resonant pair across 2 real
    // intervening R5–R6 battles (carrying forward lives & Vampire/Cultist rewards!) and then
    // evolves with the +2/+2 hold bonus. Score combines intervening wins + final control clash!
    let mut hold_vs_evolve_trials = 0usize;
    let mut evolve_better = 0usize;
    let mut hold_better = 0usize;
    for (f_idx, fusion) in catalog.fusion_cards().enumerate() {
        let Some((pa, pb)) = &fusion.fusion_pair else {
            continue;
        };
        let seed_base = 0x5151u64.wrapping_add((f_idx as u64).wrapping_mul(131));
        let mut r_evol = CoreRunState::with_catalog(catalog.clone(), seed_base);
        r_evol.jump_to_round(5);
        r_evol.board.clear();
        r_evol.hand.clear();
        let mut host = r_evol.alloc_unit(pa, false);
        let graft = r_evol.alloc_unit(pb, false);
        host.graft = Some(Box::new(graft));
        host.graft_battles_together = 1;
        // Equalize starting board to mid-game R5 scale (~30 total stats)
        host.bonus_pwr += 2;
        host.bonus_hp += 2;
        r_evol.board.push(host);
        let mut k = r_evol.alloc_unit("knight", false);
        k.bonus_pwr += 2;
        k.bonus_hp += 2;
        let mut a = r_evol.alloc_unit("archer", false);
        a.bonus_pwr += 2;
        a.bonus_hp += 2;
        r_evol.board.push(k);
        r_evol.board.push(a);

        let mut r_hold = r_evol.clone();

        // Branch A: Evolve immediately, graft Discover onto fresh slot, fight 2 intervening rounds
        let _ = r_evol.evolve_true_fusion(0);
        let _ = r_evol.pick_discover(0);
        let _ = r_evol.graft_from_hand(0, 0);
        let _ = r_evol.fight_round();
        let _ = r_evol.fight_round();

        // Branch B: Hold resonant pair across the 2 intervening rounds (gaining +2/+2 hold bonus
        // + resonant-pair shop/combat triggers), then evolve + graft Discover!
        let _ = r_hold.fight_round();
        let _ = r_hold.fight_round();
        if r_hold.board[0].graft_battles_together >= 1 {
            let _ = r_hold.evolve_true_fusion(0);
            let _ = r_hold.pick_discover(0);
            let _ = r_hold.graft_from_hand(0, 0);
        }

        let s_evol: Vec<CombatUnitSpec> = r_evol
            .board
            .iter()
            .map(|u| u.to_combat_spec(&r_evol.catalog))
            .collect();
        let s_hold: Vec<CombatUnitSpec> = r_hold
            .board
            .iter()
            .map(|u| u.to_combat_spec(&r_hold.catalog))
            .collect();
        let e_intervening = r_evol.wins as i32 - r_evol.losses as i32;
        let h_intervening = r_hold.wins as i32 - r_hold.losses as i32;

        for opp in &benchmarks {
            for swapped in [false, true] {
                hold_vs_evolve_trials += 1;
                let e_final = if !swapped {
                    fight_queue_clash(&s_evol, opp).outcome
                } else {
                    match fight_queue_clash(opp, &s_evol).outcome {
                        CombatOutcome::Victory => CombatOutcome::Defeat,
                        CombatOutcome::Defeat => CombatOutcome::Victory,
                        CombatOutcome::Draw => CombatOutcome::Draw,
                    }
                };
                let h_final = if !swapped {
                    fight_queue_clash(&s_hold, opp).outcome
                } else {
                    match fight_queue_clash(opp, &s_hold).outcome {
                        CombatOutcome::Victory => CombatOutcome::Defeat,
                        CombatOutcome::Defeat => CombatOutcome::Victory,
                        CombatOutcome::Draw => CombatOutcome::Draw,
                    }
                };
                let e_score = e_intervening
                    + match e_final {
                        CombatOutcome::Victory => 2,
                        CombatOutcome::Draw => 1,
                        CombatOutcome::Defeat => 0,
                    };
                let h_score = h_intervening
                    + match h_final {
                        CombatOutcome::Victory => 2,
                        CombatOutcome::Draw => 1,
                        CombatOutcome::Defeat => 0,
                    };
                if e_score > h_score {
                    evolve_better += 1;
                } else if h_score > e_score {
                    hold_better += 1;
                }
            }
        }
    }

    if cap_hits > 0 || golden_fusion_regraft_cap_hits > 0 {
        flags.push(format!(
            "GRAFT_PROBE_TURN_CAP: {cap_hits} base + {golden_fusion_regraft_cap_hits} fusion regraft battles hit MAX_COMBAT_TURNS"
        ));
    }

    let n = results.len() as f64;
    let mean = if n > 0.0 {
        results.iter().map(|r| r.win_rate).sum::<f64>() / n
    } else {
        0.0
    };
    let var = if n > 0.0 {
        results
            .iter()
            .map(|r| (r.win_rate - mean).powi(2))
            .sum::<f64>()
            / n
    } else {
        0.0
    };
    let stddev = var.sqrt();
    let pairs_ge_90 = results.iter().filter(|r| r.win_rate >= 0.90).count();
    let pairs_ge_95 = results.iter().filter(|r| r.win_rate >= 0.95).count();
    let seat_disagreement_rate = if seat_pairs_total > 0 {
        seat_pairs_disagreed as f64 / seat_pairs_total as f64
    } else {
        0.0
    };

    results.sort_by(|a, b| {
        b.win_rate
            .partial_cmp(&a.win_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.host_id.cmp(&b.host_id))
            .then_with(|| a.graft_id.cmp(&b.graft_id))
    });

    // Independent hard pair flag (>= 90% win rate) that can NEVER be masked by high σ!
    for pair in results.iter().filter(|p| p.win_rate >= 0.90).take(5) {
        flags.push(format!(
            "DEGENERATE_GRAFT_COMBO: {}+{} won {:.1}% vs equal-tier gauntlet (>=90% hard cap, mean {:.1}%)",
            pair.host_id,
            pair.graft_id,
            pair.win_rate * 100.0,
            mean * 100.0
        ));
    }

    let mut per_card_mean: Vec<GraftCardSummary> = per_card_acc
        .into_iter()
        .map(|(cid, (sum, cnt))| GraftCardSummary {
            card_id: cid.to_string(),
            mean_win_rate: if cnt > 0 { sum / cnt as f64 } else { 0.0 },
        })
        .collect();
    per_card_mean.sort_by(|a, b| {
        b.mean_win_rate
            .partial_cmp(&a.mean_win_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Independent per-card dominance flag (> 75% mean win rate across all 39 pairings)
    for card in per_card_mean.iter().filter(|c| c.mean_win_rate > 0.75) {
        flags.push(format!(
            "DEGENERATE_GRAFT_CARD: {} averaged {:.1}% across all graft pairings (>75% cap)",
            card.card_id,
            card.mean_win_rate * 100.0
        ));
    }

    let summary = GraftProbeSummary {
        total_pairs: results.len(),
        mean_win_rate: mean,
        stddev_win_rate: stddev,
        pairs_ge_90,
        pairs_ge_95,
        seat_disagreement_rate,
        turn_cap_hits: cap_hits,
        golden_fusion_regraft_cap_hits,
        hold_vs_evolve_trials,
        evolve_better_pct: if hold_vs_evolve_trials > 0 {
            evolve_better as f64 / hold_vs_evolve_trials as f64
        } else {
            0.0
        },
        hold_better_pct: if hold_vs_evolve_trials > 0 {
            hold_better as f64 / hold_vs_evolve_trials as f64
        } else {
            0.0
        },
        top_pairs: results.iter().take(8).cloned().collect(),
        bottom_pairs: results.iter().rev().take(6).cloned().collect(),
        per_card_mean,
    };

    (summary, flags)
}

// ---------------------------------------------------------------------------
// Human-Readable Telemetry Formatter
// ---------------------------------------------------------------------------

pub fn format_human_summary(r: &SimReport) -> String {
    use std::fmt::Write;
    let mut out = String::new();

    let _ = writeln!(
        out,
        "=== ARENA OF IDEAS — CORE AUTOBATTLER SIMULATION ({} runs, seed 0x{:X}) ===\n",
        r.config.runs, r.config.seed
    );

    let _ = writeln!(out, "1) BOT ARCHETYPES (12-Round Sprint + Seat-Swapped PvP League)");
    let _ = writeln!(
        out,
        "{:<14} {:>4} {:>7} {:>8} {:>9} {:>9} {:>7} {:>8} {:>7}",
        "Archetype", "Runs", "Clear%", "R12Reach", "R12First%", "R12Evnt%", "AvgRnd", "PvPWin%", "Pivots"
    );
    for a in &r.archetypes {
        let _ = writeln!(
            out,
            "{:<14} {:>4} {:>6.1}% {:>7.1}% {:>8.1}% {:>8.1}% {:>7.2} {:>7.1}% {:>7}",
            a.archetype,
            a.runs,
            a.clear_rate * 100.0,
            a.r12_reach_rate * 100.0,
            a.r12_first_win_rate * 100.0,
            a.r12_eventual_win_rate * 100.0,
            a.avg_rounds_reached,
            a.pvp_win_rate * 100.0,
            a.true_ungraft_pivots,
        );
    }

    let _ = writeln!(
        out,
        "\n2) ROUND 12 CHAMPIONS & COUNTERABILITY (Identical-Baseline Paired A/B n={}/champ, Headline = Common-R12 CmnDlt + McNemar p)",
        r.config.paired_ab_per_champion
    );
    let _ = writeln!(
        out,
        "{:<18} {:>6} {:>6} | {:>7} {:>7} {:>7} {:>7} {:>7} | {:>6} {:>7} {:>7}",
        "Champion", "BldR12", "CntR12", "CmnBld1", "CmnCnt1", "CmnDlt", "Disc", "p-val", "OrdDlt", "AllDlt", "ClrDlt"
    );
    for c in &r.champions {
        let _ = writeln!(
            out,
            "{:<18} {:>5.1}% {:>5.1}% | {:>6.1}% {:>6.1}% {:>+6.1}% {:>3}/{:<3} {:>7.4} | {:>+5.1}% {:>+6.1}% {:>+6.1}%",
            c.title,
            c.ab_blind_r12_reach_rate * 100.0,
            c.ab_counter_r12_reach_rate * 100.0,
            c.ab_common_blind_first_win_rate * 100.0,
            c.ab_common_counter_first_win_rate * 100.0,
            c.ab_common_first_delta * 100.0,
            c.ab_discordant_counter_only,
            c.ab_discordant_blind_only,
            c.ab_mcnemar_p,
            c.ab_ordering_delta * 100.0,
            c.ab_first_delta * 100.0,
            c.counterability_delta * 100.0,
        );
    }
    let tot_cmn_pairs: usize = r.champions.iter().map(|c| c.ab_common_r12_pairs).sum();
    let tot_cmn_bld: f64 = r
        .champions
        .iter()
        .map(|c| c.ab_common_blind_first_win_rate * c.ab_common_r12_pairs as f64)
        .sum();
    let tot_cmn_cnt: f64 = r
        .champions
        .iter()
        .map(|c| c.ab_common_counter_first_win_rate * c.ab_common_r12_pairs as f64)
        .sum();
    let tot_disc_c: usize = r
        .champions
        .iter()
        .map(|c| c.ab_discordant_counter_only)
        .sum();
    let tot_disc_b: usize = r
        .champions
        .iter()
        .map(|c| c.ab_discordant_blind_only)
        .sum();
    let ov_cmn_bld = if tot_cmn_pairs > 0 {
        tot_cmn_bld / tot_cmn_pairs as f64
    } else {
        0.0
    };
    let ov_cmn_cnt = if tot_cmn_pairs > 0 {
        tot_cmn_cnt / tot_cmn_pairs as f64
    } else {
        0.0
    };
    let ov_b_reach = if !r.champions.is_empty() {
        r.champions.iter().map(|c| c.ab_blind_r12_reach_rate).sum::<f64>()
            / r.champions.len() as f64
    } else {
        0.0
    };
    let ov_c_reach = if !r.champions.is_empty() {
        r.champions.iter().map(|c| c.ab_counter_r12_reach_rate).sum::<f64>()
            / r.champions.len() as f64
    } else {
        0.0
    };
    let ov_ord = if !r.champions.is_empty() {
        r.champions.iter().map(|c| c.ab_ordering_delta).sum::<f64>() / r.champions.len() as f64
    } else {
        0.0
    };
    let ov_p = mcnemar_exact_two_sided_p(tot_disc_c, tot_disc_b);
    let _ = writeln!(
        out,
        "OVERALL            {:>5.1}% {:>5.1}% | {:>6.1}% {:>6.1}% {:>+6.1}% {:>3}/{:<3} {:>7.4} | {:>+5.1}% {:>+6.1}% {:>+6.1}%",
        ov_b_reach * 100.0,
        ov_c_reach * 100.0,
        ov_cmn_bld * 100.0,
        ov_cmn_cnt * 100.0,
        (ov_cmn_cnt - ov_cmn_bld) * 100.0,
        tot_disc_c,
        tot_disc_b,
        ov_p,
        ov_ord * 100.0,
        r.overall_ab_first_delta * 100.0,
        r.overall_counterability_delta * 100.0,
    );
    let _ = writeln!(
        out,
        "  (Sprint R12 1st-attempt win: Generic {:.1}% vs Counter {:.1}%, {:+.1}% | Common R12 A/B pairs n={})",
        r.overall_generic_r12_first_win_rate * 100.0,
        r.overall_counter_r12_first_win_rate * 100.0,
        r.overall_r12_first_counter_delta * 100.0,
        tot_cmn_pairs,
    );

    let _ = writeln!(
        out,
        "\n3) FIVE COLORS BALANCE (Non-Random Skill Bots, Full Catalog Colors + Dominant >=3)"
    );
    let _ = writeln!(
        out,
        "{:<10} {:>9} {:>9} {:>8} {:>9} {:>8} {:>10}",
        "Color", "PickShare", "SprintW%", "PvPn", "PvPWin%", "DomPvPn", "DomPvPWin%"
    );
    for col in &r.colors {
        let _ = writeln!(
            out,
            "{:<10} {:>8.1}% {:>8.1}% {:>8} {:>8.1}% {:>8} {:>9.1}%",
            col.color,
            col.pick_share * 100.0,
            col.sprint_win_rate * 100.0,
            col.pvp_battles,
            col.pvp_win_rate * 100.0,
            col.dominant_pvp_battles,
            col.dominant_pvp_win_rate * 100.0,
        );
    }

    let _ = writeln!(
        out,
        "\n4) 20 BASE CARDS TELEMETRY (Non-Random Skill PvP, sorted by PvP Win%)"
    );
    let mut bases = r.base_cards.clone();
    bases.sort_by(|a, b| {
        b.pvp_win_rate
            .partial_cmp(&a.pvp_win_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let _ = writeln!(
        out,
        "{:<14} {:<8} {:>2} {:>7} {:>8} {:>9} {:>6} {:>8}",
        "Card", "Color", "T", "Pick%", "Buy/Off", "SprintW%", "PvPn", "PvPWin%"
    );
    for c in &bases {
        let _ = writeln!(
            out,
            "{:<14} {:<8} {:>2} {:>6.1}% {:>7.1}% {:>8.1}% {:>6} {:>7.1}%",
            c.name,
            c.color,
            c.tier,
            c.pick_rate * 100.0,
            c.offer_to_buy_rate * 100.0,
            c.sprint_win_rate * 100.0,
            c.pvp_battles,
            c.pvp_win_rate * 100.0,
        );
    }

    let _ = writeln!(
        out,
        "\n5) 10 CURATED TRUE FUSIONS TELEMETRY (Non-Random Skill PvP, sorted by PvP Win%)"
    );
    let mut futs = r.fusions.clone();
    futs.sort_by(|a, b| {
        b.pvp_win_rate
            .partial_cmp(&a.pvp_win_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let _ = writeln!(
        out,
        "{:<14} {:<16} {:>2} {:>7} {:>6} {:>9} {:>6} {:>8}",
        "Fusion", "Colors", "T", "Evol%", "MedR", "SprintW%", "PvPn", "PvPWin%"
    );
    for f in &futs {
        let med_r = f
            .median_first_round
            .map_or_else(|| "-".to_string(), |v| format!("R{v:.0}"));
        let _ = writeln!(
            out,
            "{:<14} {:<16} {:>2} {:>6.1}% {:>6} {:>8.1}% {:>6} {:>7.1}%",
            f.name,
            f.color,
            f.tier,
            f.pick_rate * 100.0,
            med_r,
            f.sprint_win_rate * 100.0,
            f.pvp_battles,
            f.pvp_win_rate * 100.0,
        );
    }

    let p = &r.pacing;
    let _ = writeln!(out, "\n6) PACING, MILESTONES, STALL ATTRIBUTION & LIVING SLOT UTILIZATION");
    let _ = writeln!(
        out,
        "  Sprint turns: median={:.1}, p90={:.1}, max={} | T12+ stall={:.2}% (fatigue events={}) | 1T blowout={:.2}% | Cap hits={}",
        p.median_turns,
        p.p90_turns,
        p.max_turns,
        p.fatigue_stall_rate * 100.0,
        p.stall_attribution.fatigue_event_battles,
        p.blowout_1turn_rate * 100.0,
        p.turn_cap_hits
    );
    let _ = writeln!(
        out,
        "  PvP turns:    median={:.1}, p90={:.1} (n={}) | T12+ stall={:.2}% | 1T blowout={:.2}% | Cap hits={}",
        p.pvp_median_turns,
        p.pvp_p90_turns,
        p.pvp_battles,
        p.pvp_stall_rate * 100.0,
        p.pvp_blowout_rate * 100.0,
        p.pvp_turn_cap_hits
    );
    if p.stall_attribution.stalled_battles > 0 {
        let _ = writeln!(
            out,
            "  Stall attribution (n={}): avg Shield triggers={:.1} | Armor active={:.1}% | avg summons={:.1}",
            p.stall_attribution.stalled_battles,
            p.stall_attribution.avg_shield_triggers_in_stalls,
            p.stall_attribution.armor_active_pct_in_stalls * 100.0,
            p.stall_attribution.avg_summons_in_stalls,
        );
    }
    let _ = writeln!(
        out,
        "  Milestones: Graft {:.1}% (med R{}) | Golden {:.1}% (med R{}) | Fusion {:.1}% (med R{}) | True pivots={} | Fusions held={}",
        p.graft_run_rate * 100.0,
        p.median_first_graft_round.map_or("-".into(), |v| format!("{v:.1}")),
        p.golden_run_rate * 100.0,
        p.median_first_golden_round.map_or("-".into(), |v| format!("{v:.1}")),
        p.fusion_run_rate * 100.0,
        p.median_first_fusion_round.map_or("-".into(), |v| format!("{v:.1}")),
        p.total_true_ungraft_pivots,
        p.fusions_held_for_tempo,
    );
    let _ = writeln!(
        out,
        "  Living 6-7 combat slot summon expansion: {:.1}% of all battles ({:.1}% of DeathSwarm battles)",
        p.combat_slots_6_7_rate * 100.0,
        p.swarm_combat_slots_6_7_rate * 100.0,
    );

    let _ = writeln!(out, "\n7) R1 -> R12 POWER & PACING CURVE");
    let _ = writeln!(
        out,
        "{:>4} {:>7} {:>10} {:>10} {:>8} {:>8} {:>7} {:>8}",
        "Rnd", "Battles", "PlayerStat", "EnemyStat", "AvgTurn", "Win%", "Stall%", "1T-KO%"
    );
    for pt in &r.round_curve {
        let _ = writeln!(
            out,
            "R{:<3} {:>7} {:>10.1} {:>10.1} {:>8.2} {:>7.1}% {:>6.1}% {:>7.1}%",
            pt.round,
            pt.battles,
            pt.avg_player_power,
            pt.avg_enemy_power,
            pt.avg_turns,
            pt.player_win_rate * 100.0,
            pt.stall_rate * 100.0,
            pt.blowout_rate * 100.0,
        );
    }

    if r.graft_probe.total_pairs > 0 {
        let gp = &r.graft_probe;
        let _ = writeln!(
            out,
            "\n8) EQUAL-TIER R6 1-SHOP SEAT-SWAPPED GRAFT PROBE ({} pairs incl. dupes: mean={:.1}%, σ={:.1}%, >=90%={}, >=95%={}, seat_disagree={:.1}%, cap_hits={}, regraft_caps={})",
            gp.total_pairs,
            gp.mean_win_rate * 100.0,
            gp.stddev_win_rate * 100.0,
            gp.pairs_ge_90,
            gp.pairs_ge_95,
            gp.seat_disagreement_rate * 100.0,
            gp.turn_cap_hits,
            gp.golden_fusion_regraft_cap_hits
        );
        let _ = writeln!(
            out,
            "  Multi-round Hold-vs-Evolve replay (n={}): Evolve wins {:.1}% | Hold (+2/+2 bonus) wins {:.1}% (tie/same {:.1}%)",
            gp.hold_vs_evolve_trials,
            gp.evolve_better_pct * 100.0,
            gp.hold_better_pct * 100.0,
            (1.0 - gp.evolve_better_pct - gp.hold_better_pct).max(0.0) * 100.0
        );
        for p in gp.top_pairs.iter().take(6) {
            let _ = writeln!(
                out,
                "  TOP  {:<13} + {:<13} -> {:>5.1}% win (avg {:.1}t, max {})",
                p.host_id,
                p.graft_id,
                p.win_rate * 100.0,
                p.avg_turns,
                p.max_turns
            );
        }
        let top_cards: Vec<String> = gp
            .per_card_mean
            .iter()
            .take(5)
            .map(|c| format!("{}={:.1}%", c.card_id, c.mean_win_rate * 100.0))
            .collect();
        let bot_cards: Vec<String> = gp
            .per_card_mean
            .iter()
            .rev()
            .take(5)
            .map(|c| format!("{}={:.1}%", c.card_id, c.mean_win_rate * 100.0))
            .collect();
        let _ = writeln!(out, "  Per-card mean graft WR (top 5): {}", top_cards.join(", "));
        let _ = writeln!(out, "  Per-card mean graft WR (bot 5): {}", bot_cards.join(", "));
    }

    let _ = writeln!(out, "\n9) ANOMALY FLAGS");
    if r.flags.is_empty() {
        let _ = writeln!(out, "  NONE — all balance, pacing, and anti-loop checks clean!");
    } else {
        for f in &r.flags {
            let _ = writeln!(out, "  [FLAG] {f}");
        }
    }

    out
}

// ---------------------------------------------------------------------------
// Fast Balance & Anti-Stall Regression Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_sim_is_deterministic_balanced_and_anti_stall() {
        let cfg = SimConfig {
            runs: 64,
            seed: 0x1234_ABCD,
            pvp_matches_per_round: 60,
            paired_ab_per_champion: 12,
            run_graft_probe: true,
        };
        let r1 = simulate_runs(cfg);
        let r2 = simulate_runs(cfg);

        assert_eq!(r1.pacing.total_battles, r2.pacing.total_battles);
        assert_eq!(r1.pacing.max_turns, r2.pacing.max_turns);
        assert_eq!(r1.pacing.turn_cap_hits, 0, "no sprint battle may hit turn cap");
        assert_eq!(r1.pacing.pvp_turn_cap_hits, 0, "no PvP battle may hit turn cap");
        assert_eq!(r1.graft_probe.turn_cap_hits, 0, "no graft probe battle may hit turn cap");
        assert_eq!(r1.base_cards.len(), 20);
        assert_eq!(r1.fusions.len(), 10);
        assert_eq!(r1.colors.len(), 5);
        assert_eq!(r1.champions.len(), 4);

        for c in &r1.base_cards {
            assert!(
                c.runs_picked > 0,
                "base card '{}' must not be a 0%-pick dead card",
                c.name
            );
        }
        assert!(
            r1.pacing.fatigue_stall_rate <= 0.06,
            "sprint fatigue stall rate too high: {:.1}% (>6% target)",
            r1.pacing.fatigue_stall_rate * 100.0
        );
        assert!(
            r1.pacing.pvp_stall_rate <= 0.06,
            "PvP fatigue stall rate too high: {:.1}% (>6% target)",
            r1.pacing.pvp_stall_rate * 100.0
        );
        assert_eq!(
            r1.graft_probe.pairs_ge_90, 0,
            "graft probe must have zero >=90% degenerate pairs"
        );
        assert!(
            r1.graft_probe
                .per_card_mean
                .iter()
                .all(|c| c.mean_win_rate <= 0.75),
            "no single card may average >75% across all 39 graft pairings"
        );
    }
}

//! Headless 6-Archetype Monte Carlo Balance Simulator & Admission Gate CLI
//! for Arena of Ideas 3×3 Flip-Reveal Chain Grid (`makscee/games#50` §5, `makscee/games#54`).
//!
//! Runs:
//! 1. `N >= 500` full 8-round `GridRunState` runs across all 6 named archetype bots:
//!    `FlipChain`, `NecroFurnace`, `ShieldAegis`, `PoisonControl`, `DisruptSwap`, `ChampionCounter`.
//! 2. `>= 400` paired replacement trials per card across all 27 starter cards (`Draws = 0.5`).
//! 3. Fixed adversarial counter-board & invariant fixtures.
//! 4. Reroll-rate, Freeze, Golden-collapse, bag-conservation, and Shop bonus gold telemetry.
//!
//! Strict Pass Gates (all must pass for exit code `0`):
//! - Seat-swap symmetry delta: `== 0%` (`0` mismatches across all mirrored pairs)
//! - Card win-rate ceiling: no card `> 58%` win rate (full 27-card table highlights `< 45%` / `> 58%`)
//! - Battle pacing: median battle length `16..=32` beats (`BattleFrame`s)
//! - 60-beat cap hit rate: `< 1%`
//! - Shop bonus gold: `<= 3g/visit` across `100%` of Shop visits (`0` bag conservation errors)
//! - Zero adversarial fixture regressions

use std::collections::BTreeMap;
use std::env;
use std::process::ExitCode;

use serde::Serialize;

use arena_of_ideas::async_pvp::{
    DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY, seeded_daily_champion,
    tabletop_opponent_for_round, tabletop_pinned_champion,
};
use arena_of_ideas::grid_cards::{GridCatalog, GridTier, SKELETON_TOKEN_ID};
use arena_of_ideas::grid_combat::{
    BattleOutcome, CardFaceState, GRID_SLOTS, GridBoardInput, GridSlotInput, START_HP, is_center,
    is_corner, neighbors, simulate,
};
use arena_of_ideas::grid_run::{
    BENCH_SLOTS, BUY_COST, GridRunState, MAX_ROUNDS, OwnedCard, OwnedSlot, REROLL_COST, RunStatus,
    SHOP_BONUS_GOLD_CAP,
};

const DEFAULT_RUNS: usize = 600;
const DEFAULT_CARD_TRIALS: usize = 500;
const DEFAULT_SEED: u64 = 0xA2E4_0054;
const WARMUP_RUNS_PER_ARCHETYPE: usize = 18;

const GATE_MAX_CARD_WR_PCT: f64 = 58.0;
const GATE_LOW_CARD_WR_PCT: f64 = 45.0;
const GATE_MEDIAN_BEATS_MIN: f64 = 16.0;
const GATE_MEDIAN_BEATS_MAX: f64 = 32.0;
const GATE_CAP_HIT_MAX_PCT: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
enum Archetype {
    FlipChain,
    NecroFurnace,
    ShieldAegis,
    PoisonControl,
    DisruptSwap,
    ChampionCounter,
}

impl Archetype {
    const ALL: [Archetype; 6] = [
        Archetype::FlipChain,
        Archetype::NecroFurnace,
        Archetype::ShieldAegis,
        Archetype::PoisonControl,
        Archetype::DisruptSwap,
        Archetype::ChampionCounter,
    ];

    const fn name(self) -> &'static str {
        match self {
            Archetype::FlipChain => "FlipChain",
            Archetype::NecroFurnace => "NecroFurnace",
            Archetype::ShieldAegis => "ShieldAegis",
            Archetype::PoisonControl => "PoisonControl",
            Archetype::DisruptSwap => "DisruptSwap",
            Archetype::ChampionCounter => "ChampionCounter",
        }
    }

    /// Core cards that define this archetype's primary synergy axis.
    const fn core_cards(self) -> &'static [&'static str] {
        match self {
            Archetype::FlipChain => &[
                "cinder",
                "pyromancer",
                "unbinder",
                "war_horn",
                "clockmaker",
                "sun_idol",
            ],
            Archetype::NecroFurnace => &[
                "vampire",
                "necromancer",
                "blood_altar",
                "soul_furnace",
                "lich",
                "soul_crucible",
            ],
            Archetype::ShieldAegis => &[
                "sun_idol",
                "purifier",
                "bastion",
                "thorn_wall",
                "aegis_pulse",
                "tax_shrine",
            ],
            Archetype::PoisonControl => &[
                "venom_vial",
                "hermit",
                "thorn_wall",
                "plague_rat",
                "alchemist",
                "purifier",
            ],
            Archetype::DisruptSwap => &[
                "mirror_trap",
                "plague_rat",
                "witch",
                "assassin",
                "inquisitor",
                "cinder",
            ],
            Archetype::ChampionCounter => &[
                "pyromancer",
                "vampire",
                "war_horn",
                "witch",
                "mimic",
                "inquisitor",
            ],
        }
    }

    /// Secondary cards that bridge or support this archetype.
    const fn support_cards(self) -> &'static [&'static str] {
        match self {
            Archetype::FlipChain => &["apprentice", "bastion", "vampire", "mimic"],
            Archetype::NecroFurnace => &["cinder", "war_horn", "apprentice", "tax_shrine"],
            Archetype::ShieldAegis => &["pyromancer", "cinder", "mirror_trap", "apprentice", "unbinder"],
            Archetype::PoisonControl => &["mirror_trap", "tax_shrine", "witch", "sun_idol"],
            Archetype::DisruptSwap => &["bastion", "vampire", "mimic", "apprentice"],
            Archetype::ChampionCounter => &["purifier", "assassin", "mirror_trap", "thorn_wall"],
        }
    }
}

#[derive(Debug, Clone)]
struct SimRng {
    state: u64,
}

impl SimRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn gen_usize(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            0
        } else {
            (self.next_u64() as usize) % upper
        }
    }
}

// ---------------------------------------------------------------------------
// Bot Heuristic: Card Valuation, Shop Turn AI & Positional Grid Optimizer
// ---------------------------------------------------------------------------

fn base_card_power(card_id: &str, tier: GridTier, round: u32) -> i32 {
    let tier_base = match tier {
        GridTier::I => 46,
        GridTier::II => 60,
        GridTier::III => 74,
        GridTier::IV => 86,
    };
    let round_adj = match card_id {
        "tax_shrine" => {
            if round <= 4 {
                18
            } else if round <= 6 {
                6
            } else {
                -18
            }
        }
        "soul_crucible" => {
            if round <= 6 {
                14
            } else {
                -12
            }
        }
        "apprentice" => {
            if round <= 6 {
                16
            } else {
                -10
            }
        }
        "cinder" => {
            if round <= 3 {
                12
            } else {
                2
            }
        }
        _ => 0,
    };
    tier_base + round_adj
}

fn owned_card_count(run: &GridRunState, card_id: &str) -> (u8, usize) {
    let mut non_golden_copies: u8 = 0;
    let mut golden_count: usize = 0;
    for c in run.grid.iter().chain(run.bench.iter()).flatten() {
        if c.card_id == card_id {
            if c.is_golden() {
                golden_count += 1;
            } else {
                non_golden_copies = non_golden_copies.saturating_add(c.copies);
            }
        }
    }
    (non_golden_copies, golden_count)
}

fn board_has(run: &GridRunState, ids: &[&str]) -> bool {
    run.grid
        .iter()
        .flatten()
        .any(|c| ids.contains(&c.card_id.as_str()))
}

fn score_shop_candidate(
    run: &GridRunState,
    arch: Archetype,
    card_id: &str,
    champion: Option<&GridBoardInput>,
) -> i32 {
    let Some(def) = run.catalog.card(card_id) else {
        return -999;
    };
    let mut score = base_card_power(card_id, def.tier, run.round);
    if matches!(
        (arch, card_id),
        (Archetype::FlipChain, "time_spiral")
            | (Archetype::ShieldAegis, "guardian_angel")
            | (Archetype::NecroFurnace, "death_choir")
            | (Archetype::PoisonControl, "eternal_spring")
            | (Archetype::DisruptSwap, "ragnarok")
    ) {
        score += 26;
    }

    if arch.core_cards().contains(&card_id) {
        score += 34;
    } else if arch.support_cards().contains(&card_id) {
        score += 14;
    }

    // Synergy awareness so engine cards aren't drafted into empty shells.
    match card_id {
        "soul_furnace" => {
            if board_has(run, &["necromancer"]) {
                score += 30;
            } else {
                score -= 28;
            }
        }
        "aegis_pulse" => {
            if board_has(run, &["sun_idol", "bastion", "thorn_wall", "purifier"]) {
                score += 24;
            } else {
                score -= 14;
            }
        }
        "alchemist" => {
            if board_has(run, &["venom_vial", "plague_rat"]) {
                score += 26;
            } else {
                score -= 8;
            }
        }
        "lich" => {
            if board_has(run, &["blood_altar", "soul_furnace", "necromancer"]) {
                score += 22;
            }
        }
        "clockmaker" | "unbinder" | "war_horn" => {
            let populated = run.grid.iter().flatten().count();
            if populated >= 3 {
                score += 18;
            }
        }
        _ => {}
    }

    // Every board needs damage/win conditions; if we have few direct threats, prioritize them.
    let damage_count = run
        .grid
        .iter()
        .flatten()
        .filter(|c| {
            matches!(
                c.card_id.as_str(),
                "pyromancer"
                    | "cinder"
                    | "vampire"
                    | "venom_vial"
                    | "hermit"
                    | "blood_altar"
                    | "necromancer"
                    | "aegis_pulse"
                    | "soul_furnace"
                    | "alchemist"
                    | "assassin"
            )
        })
        .count();
    let is_threat = matches!(
        card_id,
        "pyromancer"
            | "cinder"
            | "vampire"
            | "venom_vial"
            | "hermit"
            | "blood_altar"
            | "necromancer"
            | "aegis_pulse"
            | "soul_furnace"
            | "alchemist"
            | "assassin"
    );
    if damage_count < 2 && is_threat {
        score += 18;
    }

    // Stacking value: completing a triple for Golden is huge; starting a pair is strong.
    let (non_golden_copies, golden_count) = owned_card_count(run, card_id);
    if non_golden_copies == 2 {
        score += 56;
    } else if non_golden_copies == 1 {
        score += 20;
    }
    if golden_count >= 1 && non_golden_copies == 0 {
        // Avoid over-stacking duplicates once we already have a Golden copy.
        score -= 16;
    }

    // ChampionCounter specifically scouts Round 8 Champion composition.
    if arch == Archetype::ChampionCounter
        && run.round >= 6
        && let Some(champ) = champion
    {
        let champ_has_shield = champ.iter().flatten().any(|c| {
            matches!(
                c.card_id.as_str(),
                "sun_idol" | "bastion" | "thorn_wall" | "aegis_pulse" | "purifier"
            )
        });
        let champ_has_poison = champ
            .iter()
            .flatten()
            .any(|c| matches!(c.card_id.as_str(), "venom_vial" | "alchemist" | "plague_rat"));
        let champ_has_golden = champ.iter().flatten().any(|c| c.golden);
        if champ_has_shield && matches!(card_id, "inquisitor" | "vampire" | "witch" | "assassin") {
            score += 18;
        }
        if champ_has_poison && matches!(card_id, "purifier" | "thorn_wall") {
            score += 22;
        }
        if champ_has_golden && matches!(card_id, "mimic" | "assassin" | "witch" | "plague_rat") {
            score += 14;
        }
    }

    score
}

fn score_owned_for_keep(
    run: &GridRunState,
    arch: Archetype,
    card: &OwnedCard,
    champion: Option<&GridBoardInput>,
) -> i32 {
    let mut s = score_shop_candidate(run, arch, &card.card_id, champion);
    if card.is_golden() {
        s += 95;
    } else if card.copies == 2 {
        s += 28;
    }
    if card.next_battle_ward {
        s += 10;
    }
    s
}

/// Evaluates positional synergy of placing every card on a 3×3 Grid (`0..8`), ensuring
/// bots genuinely respect Center, Corner, Above/Below/Left/Adjacent, sweep order, and
/// ChampionCounter opposite-slot counterplay.
fn score_grid_layout(
    grid: &[Option<OwnedCard>; GRID_SLOTS],
    arch: Archetype,
    champion_target: Option<&GridBoardInput>,
) -> i32 {
    let mut total = 0i32;
    let mut necro_slot: Option<usize> = None;
    let mut furnace_slot: Option<usize> = None;
    let mut first_shield_slot: Option<usize> = None;
    let mut first_poison_slot: Option<usize> = None;

    for (slot, cell) in grid.iter().enumerate() {
        let Some(c) = cell else { continue };
        let id = c.card_id.as_str();
        if id == "necromancer" && necro_slot.is_none() {
            necro_slot = Some(slot);
        }
        if id == "soul_furnace" && furnace_slot.is_none() {
            furnace_slot = Some(slot);
        }
        if matches!(id, "sun_idol" | "bastion" | "thorn_wall" | "purifier")
            && first_shield_slot.is_none()
        {
            first_shield_slot = Some(slot);
        }
        if matches!(id, "venom_vial" | "plague_rat") && first_poison_slot.is_none() {
            first_poison_slot = Some(slot);
        }
    }

    let first_occupied = grid.iter().position(Option::is_some);

    for (slot, cell) in grid.iter().enumerate() {
        let Some(c) = cell else { continue };
        let row = slot / 3;
        let col = slot % 3;
        let empty_adj = neighbors(slot)
            .into_iter()
            .filter(|&n| grid[n].is_none())
            .count() as i32;
        let filled_adj = neighbors(slot)
            .into_iter()
            .filter(|&n| grid[n].is_some())
            .count() as i32;

        match c.card_id.as_str() {
            "sun_idol" => {
                if is_center(slot) {
                    total += if c.is_golden() { 70 } else { 45 };
                }
                if slot <= 4 {
                    total += 8;
                }
            }
            "pyromancer" => {
                if is_corner(slot) {
                    total += if c.is_golden() { 55 } else { 32 };
                }
            }
            "cinder" => {
                if first_occupied == Some(slot) {
                    total += if c.is_golden() { 65 } else { 42 };
                } else if slot == 0 {
                    total += 20;
                }
            }
            "hermit" => {
                total += empty_adj * if c.is_golden() { 26 } else { 15 };
            }
            "tax_shrine" => {
                total += empty_adj * if c.is_golden() { 24 } else { 16 };
                if c.is_golden() && col > 0 && grid[slot - 1].is_some() {
                    total += 18; // Grants next-battle Ward to Left
                }
            }
            "bastion" => {
                total += filled_adj * 14;
                if is_center(slot) {
                    total += 18;
                }
                if slot <= 4 {
                    total += 10;
                }
            }
            "unbinder" => {
                if row > 0
                    && let Some(above) = &grid[slot - 3]
                {
                    total += 32;
                    if above.is_golden() {
                        total += 18;
                    }
                    if matches!(
                        above.card_id.as_str(),
                        "pyromancer" | "sun_idol" | "vampire" | "venom_vial" | "aegis_pulse"
                    ) {
                        total += 16;
                    }
                } else {
                    total -= 22;
                }
            }
            "war_horn" => {
                // Wants a high-impact card immediately after it in sweep order.
                if let Some(next_slot) = (slot + 1..GRID_SLOTS).find(|&i| grid[i].is_some()) {
                    if let Some(next_card) = &grid[next_slot] {
                        let payoff = match next_card.card_id.as_str() {
                            "pyromancer" | "aegis_pulse" | "hermit" | "vampire" | "alchemist"
                            | "necromancer" | "assassin" | "sun_idol" => 36,
                            "soul_furnace" | "blood_altar" | "cinder" => 18,
                            _ => 8,
                        };
                        total += payoff + if next_card.is_golden() { 14 } else { 0 };
                    }
                } else {
                    total -= 28;
                }
            }
            "blood_altar" => {
                if row < 2
                    && let Some(below) = &grid[slot + 3]
                {
                    total += 36;
                    // Prefer sacrificing weaker non-golden cards, not Golden capstones.
                    if below.is_golden() {
                        total -= 34;
                    }
                    if matches!(below.card_id.as_str(), "tax_shrine" | "cinder" | "apprentice") {
                        total += 14;
                    }
                } else {
                    total -= 30;
                }
                if c.is_golden() && row > 0 && grid[slot - 3].is_some() {
                    total += 18;
                }
            }
            "necromancer" => {
                total += empty_adj * if c.is_golden() { 30 } else { 20 };
                if slot <= 4 {
                    total += 16; // Reveal early so summoned Skeletons get swept!
                }
            }
            "soul_crucible" => {
                if row < 2
                    && let Some(below) = &grid[slot + 3]
                    && !below.is_golden()
                {
                    total += 22;
                }
                if c.is_golden()
                    && row > 0
                    && let Some(above) = &grid[slot - 3]
                    && !above.is_golden()
                {
                    total += 26;
                }
            }
            "apprentice" => {
                if row > 0
                    && let Some(above) = &grid[slot - 3]
                    && above.card_id != "apprentice"
                {
                    total += 34;
                    if above.copies == 2 {
                        total += 24;
                    }
                } else {
                    total -= 20;
                }
            }
            "aegis_pulse" => {
                if let Some(sh_slot) = first_shield_slot
                    && slot > sh_slot
                {
                    total += 34 + (slot as i32) * 3;
                } else {
                    total += (slot as i32) * 2 - 14;
                }
            }
            "clockmaker" => {
                if c.is_golden() {
                    total += filled_adj * 20;
                    if is_center(slot) {
                        total += 24;
                    }
                } else if col > 0
                    && let Some(left) = &grid[slot - 1]
                {
                    total += 38;
                    if left.is_golden() {
                        total += 18;
                    }
                    if matches!(
                        left.card_id.as_str(),
                        "pyromancer"
                            | "vampire"
                            | "sun_idol"
                            | "aegis_pulse"
                            | "venom_vial"
                            | "necromancer"
                    ) {
                        total += 16;
                    }
                } else {
                    total -= 26;
                }
            }
            "soul_furnace" => {
                if let Some(ns) = necro_slot
                    && slot > ns
                {
                    total += 44 + (slot as i32) * 2;
                } else {
                    total -= 18;
                }
            }
            "lich" => {
                total += (slot as i32) * 5;
                if empty_adj >= 1 {
                    total += 18;
                }
                if let Some(fs) = furnace_slot
                    && slot > fs
                {
                    total += 16;
                }
            }
            "alchemist" => {
                if let Some(ps) = first_poison_slot
                    && slot > ps
                {
                    total += 36 + (slot as i32) * 2;
                } else {
                    total += (slot as i32) * 2 - 10;
                }
            }
            "purifier" => {
                // Mid-to-late slot cleanses accumulated Poison before lethal tick.
                if (3..=7).contains(&slot) {
                    total += 14;
                }
            }
            "thorn_wall" => {
                // Early-to-mid slot sets Reflect before enemy capstones fire.
                if slot <= 4 {
                    total += 14;
                }
            }
            "mirror_trap" => {
                // Mid-to-late slot stays face-down longer to ambush hostile disruption.
                if slot >= 3 {
                    total += 12;
                }
            }
            "mimic" => {
                // Wants to reveal after enemy's opposite card is already revealed.
                if slot >= 2 {
                    total += 12;
                }
            }
            "witch" | "assassin" | "plague_rat" | "inquisitor" => {
                if slot <= 5 {
                    total += 10;
                }
            }
            _ => {}
        }

        // Surgical R8 Champion counter-placement for ChampionCounter (and light awareness for others).
        if let Some(champ) = champion_target {
            let weight = if arch == Archetype::ChampionCounter {
                2
            } else {
                1
            };
            if let Some(opp) = &champ[slot] {
                match c.card_id.as_str() {
                    "witch" | "assassin" | "inquisitor" | "plague_rat" => {
                        total += 22 * weight;
                        if opp.golden {
                            total += 18 * weight;
                        }
                    }
                    "mimic" => {
                        if matches!(
                            opp.card_id.as_str(),
                            "pyromancer" | "sun_idol" | "vampire" | "aegis_pulse" | "bastion"
                        ) {
                            total += 22 * weight;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    total
}

fn optimize_grid_layout(
    run: &mut GridRunState,
    arch: Archetype,
    champion_target: Option<&GridBoardInput>,
) {
    // Greedy pairwise swap hill-climb across the 9 grid slots (fast, exact local optimum).
    let mut best_score = score_grid_layout(&run.grid, arch, champion_target);
    for _pass in 0..4 {
        let mut improved = false;
        for i in 0..GRID_SLOTS {
            for j in (i + 1)..GRID_SLOTS {
                if run.grid[i].is_none() && run.grid[j].is_none() {
                    continue;
                }
                run.grid.swap(i, j);
                let sc = score_grid_layout(&run.grid, arch, champion_target);
                if sc > best_score {
                    best_score = sc;
                    improved = true;
                } else {
                    run.grid.swap(i, j);
                }
            }
        }
        if !improved {
            break;
        }
    }
}

/// Target maximum board density per archetype so empty-adjacent engines (`Hermit`, `Necromancer`,
/// `Tax Shrine`) deliberately leave breathing room instead of mindlessly filling all 9 slots.
fn desired_grid_cap(arch: Archetype, round: u32, grid: &[Option<OwnedCard>; GRID_SLOTS]) -> usize {
    let has_spawner = grid
        .iter()
        .flatten()
        .any(|c| matches!(c.card_id.as_str(), "necromancer" | "lich"));
    if has_spawner {
        if arch == Archetype::NecroFurnace && round <= 5 {
            7
        } else {
            8
        }
    } else {
        GRID_SLOTS
    }
}

#[derive(Debug, Default, Clone)]
struct ShopTelemetry {
    shop_visits: usize,
    rerolls: usize,
    freezes: usize,
    buys: usize,
    sells: usize,
    golden_collapses: usize,
    total_shop_bonus_gold: i64,
    max_shop_bonus_gold_per_visit: i32,
    shop_bonus_gold_violations: usize,
    bag_conservation_errors: usize,
}

fn find_stack_target(run: &GridRunState, card_id: &str) -> Option<OwnedSlot> {
    for i in 0..GRID_SLOTS {
        if let Some(c) = &run.grid[i]
            && c.card_id == card_id
            && !c.is_golden()
        {
            return Some(OwnedSlot::Grid(i));
        }
    }
    for i in 0..BENCH_SLOTS {
        if let Some(c) = &run.bench[i]
            && c.card_id == card_id
            && !c.is_golden()
        {
            return Some(OwnedSlot::Bench(i));
        }
    }
    None
}

fn first_empty_grid(run: &GridRunState) -> Option<OwnedSlot> {
    (0..GRID_SLOTS)
        .find(|&i| run.grid[i].is_none())
        .map(OwnedSlot::Grid)
}

fn first_empty_bench(run: &GridRunState) -> Option<OwnedSlot> {
    if run.tier_four.is_some(){return None;}
    (0..BENCH_SLOTS)
        .find(|&i| run.bench[i].is_none())
        .map(OwnedSlot::Bench)
}

fn worst_owned_slot(
    run: &GridRunState,
    arch: Archetype,
    champion: Option<&GridBoardInput>,
    prefer_bench_first: bool,
) -> Option<(OwnedSlot, i32)> {
    let mut best: Option<(OwnedSlot, i32)> = None;
    let mut consider = |slot: OwnedSlot, card: &OwnedCard, bias: i32| {
        let val = score_owned_for_keep(run, arch, card, champion) + bias;
        if best.is_none_or(|(_, cur)| val < cur) {
            best = Some((slot, val));
        }
    };
    for i in 0..BENCH_SLOTS {
        if let Some(c) = &run.bench[i] {
            consider(OwnedSlot::Bench(i), c, if prefer_bench_first { -12 } else { 0 });
        }
    }
    for i in 0..GRID_SLOTS {
        if let Some(c) = &run.grid[i] {
            consider(OwnedSlot::Grid(i), c, 0);
        }
    }
    best
}

fn count_goldens(run: &GridRunState) -> usize {
    run.grid
        .iter()
        .chain(run.bench.iter())
        .flatten()
        .filter(|c| c.is_golden())
        .count()
}

fn bot_take_shop_turn(
    run: &mut GridRunState,
    arch: Archetype,
    champion: Option<&GridBoardInput>,
    tele: &mut ShopTelemetry,
) {
    tele.shop_visits += 1;
    tele.total_shop_bonus_gold += i64::from(run.shop_bonus_gold_earned);
    if run.shop_bonus_gold_earned > tele.max_shop_bonus_gold_per_visit {
        tele.max_shop_bonus_gold_per_visit = run.shop_bonus_gold_earned;
    }
    if run.shop_bonus_gold_earned > SHOP_BONUS_GOLD_CAP {
        tele.shop_bonus_gold_violations += 1;
    }
    if run.check_bag_conservation().is_err() {
        tele.bag_conservation_errors += 1;
    }

    // Move strong bench cards onto Grid if room exists.
    let grid_cap = desired_grid_cap(arch, run.round, &run.grid);
    for b in 0..BENCH_SLOTS {
        if run.bench[b].is_some()
            && run.grid.iter().flatten().count() < grid_cap
            && let Some(empty_g) = first_empty_grid(run)
        {
            let _ = run.move_or_stack(OwnedSlot::Bench(b), empty_g);
        }
    }

    let mut rerolls_this_turn = 0usize;
    let max_rerolls = if run.round <= 2 { 2 } else { 4 };

    for _step in 0..16 {
        // Find highest-value affordable (or sell-assisted) shop offer.
        let best_offer = run
            .shop
            .iter()
            .enumerate()
            .filter_map(|(idx, off)| {
                let off = off.as_ref()?;
                let sc = score_shop_candidate(run, arch, &off.card_id, champion);
                Some((idx, off.card_id.clone(), sc))
            })
            .max_by_key(|(_, _, sc)| *sc);

        let min_buy_threshold = if run.grid.iter().flatten().count() < 7 {
            42
        } else if run.round <= 4 {
            54
        } else {
            68
        };

        if let Some((shop_idx, card_id, best_score)) = best_offer
            && best_score >= min_buy_threshold
        {
            let (non_golden_copies, _) = owned_card_count(run, &card_id);
            let will_collapse = non_golden_copies >= 2;
            let current_grid_count = run.grid.iter().flatten().count();
            let desired_cap = desired_grid_cap(arch, run.round, &run.grid);

            // Pick target slot (stack onto existing pair/single if we want space or triple, else empty grid/bench).
            let mut target: Option<OwnedSlot> = if will_collapse {
                find_stack_target(run, &card_id)
                    .or_else(|| first_empty_grid(run))
                    .or_else(|| first_empty_bench(run))
            } else if current_grid_count < desired_cap {
                first_empty_grid(run).or_else(|| find_stack_target(run, &card_id))
            } else {
                find_stack_target(run, &card_id).or_else(|| first_empty_bench(run))
            };

            // If we need gold (1-2g short) or space for a meaningfully better card, sell worst card.
            if (run.gold < BUY_COST || target.is_none())
                && let Some((worst_slot, worst_val)) = worst_owned_slot(run, arch, champion, true)
                && (best_score > worst_val + 14 || (will_collapse && worst_val < 115))
                && run.gold + run.get_owned(worst_slot).map_or(0, OwnedCard::sell_value) >= BUY_COST
                && run.sell(worst_slot).is_ok()
            {
                tele.sells += 1;
                if target.is_none() {
                    target = Some(worst_slot);
                }
            }

            if run.gold >= BUY_COST
                && let Some(dst) = target
            {
                let goldens_before = count_goldens(run);
                if run.buy_to_slot(shop_idx, dst).is_ok() {
                    tele.buys += 1;
                    if count_goldens(run) > goldens_before {
                        tele.golden_collapses += 1;
                    }
                    continue;
                }
            }
        }

        // Consider rerolling if we can still buy afterwards (gold >= 4g); on R1-R2 prefer
        // carrying 1g into R3 (9g = 3 buys) unless we have >= 5g or an empty shop.
        let reroll_gold_floor = if run.round <= 2 {
            BUY_COST + REROLL_COST + 1
        } else {
            BUY_COST + REROLL_COST
        };
        if rerolls_this_turn < max_rerolls
            && run.gold >= reroll_gold_floor
            && run.reroll_shop().is_ok()
        {
            rerolls_this_turn += 1;
            tele.rerolls += 1;
            continue;
        }
        break;
    }

    // Free Freeze any remaining high-value offer (especially pair/triple or core capstone) for next Shop.
    let mut frozen_this_turn = 0usize;
    for idx in 0..run.shop.len() {
        if run.tier_four.is_some() || frozen_this_turn >= 2 {
            break;
        }
        if let Some(off) = &run.shop[idx]
            && !off.frozen
        {
            let sc = score_shop_candidate(run, arch, &off.card_id, champion);
            let (non_golden_copies, _) = owned_card_count(run, &off.card_id);
            if ((non_golden_copies >= 1 && sc >= 78) || sc >= 96) && run.toggle_freeze(idx).is_ok() {
                tele.freezes += 1;
                frozen_this_turn += 1;
            }
        }
    }

    // Before locking in for battle, promote any remaining Bench cards onto empty Grid slots
    // (e.g., freed by a mid-turn Golden collapse) up to `desired_grid_cap`.
    let final_cap = desired_grid_cap(arch, run.round, &run.grid);
    for b in 0..BENCH_SLOTS {
        if run.bench[b].is_some()
            && run.grid.iter().flatten().count() < final_cap
            && let Some(empty_g) = first_empty_grid(run)
        {
            let _ = run.move_or_stack(OwnedSlot::Bench(b), empty_g);
        }
    }

    // Optimize positional 3×3 layout for this archetype (and R8 Champion counterplay).
    let champ_opt = if run.round == run.final_round {
        champion
    } else {
        None
    };
    optimize_grid_layout(run, arch, champ_opt);

    if run.check_bag_conservation().is_err() {
        tele.bag_conservation_errors += 1;
    }
}

// ---------------------------------------------------------------------------
// Symmetry Checker & Snapshot Pool
// ---------------------------------------------------------------------------

fn simulate_with_symmetry_check(
    catalog: &GridCatalog,
    you: &GridBoardInput,
    enemy: &GridBoardInput,
    symmetry_checks: &mut usize,
    symmetry_mismatches: &mut usize,
) -> arena_of_ideas::grid_combat::BattleTrace {
    let ab = simulate(catalog, you, enemy);
    let ba = simulate(catalog, enemy, you);
    *symmetry_checks += 1;
    let ok = ab.outcome.mirrored() == ba.outcome
        && ab.final_vitals[0] == ba.final_vitals[1]
        && ab.final_vitals[1] == ba.final_vitals[0]
        && ab.pairs_resolved == ba.pairs_resolved
        && ab.frames.len() == ba.frames.len()
        && ab.cap_triggered == ba.cap_triggered;
    if !ok {
        if *symmetry_mismatches < 4 {
            eprintln!(
                "SYMMETRY MISMATCH #{}: AB=({:?}, v0={:?}, v1={:?}, pairs={}, frames={}, cap={}) vs BA=({:?}, v0={:?}, v1={:?}, pairs={}, frames={}, cap={})",
                *symmetry_mismatches + 1,
                ab.outcome,
                ab.final_vitals[0],
                ab.final_vitals[1],
                ab.pairs_resolved,
                ab.frames.len(),
                ab.cap_triggered,
                ba.outcome,
                ba.final_vitals[0],
                ba.final_vitals[1],
                ba.pairs_resolved,
                ba.frames.len(),
                ba.cap_triggered,
            );
            eprintln!("  YOU:   {you:?}");
            eprintln!("  ENEMY: {enemy:?}");
        }
        *symmetry_mismatches += 1;
    }
    ab
}

fn outcome_score(outcome: BattleOutcome) -> f64 {
    match outcome {
        BattleOutcome::YouWin => 1.0,
        BattleOutcome::Draw => 0.5,
        BattleOutcome::EnemyWin => 0.0,
    }
}

#[derive(Clone)]
struct CapturedSnapshot {
    arch: Archetype,
    round: u32,
    run: GridRunState,
}

// ---------------------------------------------------------------------------
// Fixed Adversarial Matchup Suite (`makscee/games#54` & `#50`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct AdversarialFixtureResult {
    name: String,
    passed: bool,
    detail: String,
}

fn board_with(entries: &[(usize, GridSlotInput)]) -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    for (slot, item) in entries {
        b[*slot] = Some(item.clone());
    }
    b
}

fn run_adversarial_suite(
    catalog: &GridCatalog,
    sym_checks: &mut usize,
    sym_mismatches: &mut usize,
) -> Vec<AdversarialFixtureResult> {
    let mut results = Vec::new();
    let empty: GridBoardInput = Default::default();

    // 1. Base & Golden War Horn -> Golden Pyromancer / Hermit / Aegis Pulse / Blood Altar (no 2-card KO from 0 Shield)
    for horn_golden in [false, true] {
        let tag = if horn_golden { "Golden" } else { "Base" };
        let horn = if horn_golden {
            GridSlotInput::golden("war_horn")
        } else {
            GridSlotInput::base("war_horn")
        };

        let cases: [(&str, GridBoardInput); 4] = [
            (
                "Golden Pyromancer (Corner)",
                board_with(&[(1, horn.clone()), (2, GridSlotInput::golden("pyromancer"))]),
            ),
            (
                "Golden Hermit (Center)",
                board_with(&[(0, horn.clone()), (4, GridSlotInput::golden("hermit"))]),
            ),
            // Base War Horn (+3 SH): Golden Aegis +4 -> 7 dmg, Base Echo -> 7 dmg = 14 dmg (< 25)
            // Golden War Horn (+8 SH): Golden Aegis +4 -> 12 dmg, Base Echo -> 12 dmg = 24 dmg (< 25!)
            (
                "Golden Aegis Pulse",
                board_with(&[(0, horn.clone()), (4, GridSlotInput::golden("aegis_pulse"))]),
            ),
            (
                "Golden Blood Altar",
                board_with(&[
                    (0, horn.clone()),
                    (4, GridSlotInput::golden("blood_altar")),
                    (7, GridSlotInput::base("sun_idol")),
                ]),
            ),
        ];

        for (label, board) in cases {
            let t = simulate_with_symmetry_check(catalog, &board, &empty, sym_checks, sym_mismatches);
            let dmg = START_HP - t.final_vitals[1].hp;
            let passed = t.final_vitals[1].hp > 0;
            results.push(AdversarialFixtureResult {
                name: format!("{tag} War Horn -> {label} (no 2-card KO)"),
                passed,
                detail: format!("enemy_hp={}/25 (dmg={dmg})", t.final_vitals[1].hp),
            });
        }
    }

    // 2. Golden Mimic vs Golden Pyromancer & Golden Aegis Pulse (no 26-dmg one-shot)
    {
        let you_pyro = board_with(&[
            (0, GridSlotInput::base("sun_idol")),
            (2, GridSlotInput::golden("mimic")),
        ]);
        let foe_pyro = board_with(&[(2, GridSlotInput::golden("pyromancer"))]);
        let t = simulate_with_symmetry_check(catalog, &you_pyro, &foe_pyro, sym_checks, sym_mismatches);
        let passed = t.final_vitals[1].hp == START_HP - 12 && t.final_vitals[1].hp > 0;
        results.push(AdversarialFixtureResult {
            name: "Golden Mimic vs Golden Pyromancer (no 26-dmg one-shot)".into(),
            passed,
            detail: format!("enemy_hp={}/25 (expected 13)", t.final_vitals[1].hp),
        });

        let you_aegis = board_with(&[
            (4, GridSlotInput::golden("sun_idol")),
            (5, GridSlotInput::golden("sun_idol")),
            (8, GridSlotInput::golden("mimic")),
        ]);
        let foe_aegis = board_with(&[(8, GridSlotInput::golden("aegis_pulse"))]);
        let t2 = simulate_with_symmetry_check(catalog, &you_aegis, &foe_aegis, sym_checks, sym_mismatches);
        let passed2 = t2.final_vitals[1].hp > 0;
        results.push(AdversarialFixtureResult {
            name: "Golden Mimic vs Golden Aegis Pulse (no one-shot)".into(),
            passed: passed2,
            detail: format!("enemy_hp={}/25", t2.final_vitals[1].hp),
        });
    }

    // 3. Golden Necromancer + Soul Furnace (friendly Destroy ignores friendly Warded Skeletons & Mirror Trap)
    {
        let necro_furnace = board_with(&[
            (4, GridSlotInput::golden("necromancer")),
            (8, GridSlotInput::golden("soul_furnace")),
        ]);
        let t = simulate_with_symmetry_check(catalog, &necro_furnace, &empty, sym_checks, sym_mismatches);
        let skel_left = t.final_grids[0]
            .iter()
            .flatten()
            .filter(|c| c.card_id == SKELETON_TOKEN_ID)
            .count();

        let altar_trap = board_with(&[
            (1, GridSlotInput::golden("blood_altar")),
            (4, GridSlotInput::golden("mirror_trap").with_ward()),
        ]);
        let t_trap = simulate_with_symmetry_check(catalog, &altar_trap, &empty, sym_checks, sym_mismatches);
        let passed = t.outcome == BattleOutcome::YouWin
            && skel_left == 0
            && t_trap.final_vitals[0].hp == START_HP
            && t_trap.final_grids[0][4].is_none();
        results.push(AdversarialFixtureResult {
            name: "Golden Necromancer + Soul Furnace (friendly Destroy ignores Ward/Trap)".into(),
            passed,
            detail: format!(
                "skel_left={skel_left}, friendly_trap_self_hp={}/25",
                t_trap.final_vitals[0].hp
            ),
        });
    }

    // 4. Purifier at lethal Poison
    {
        let you = board_with(&[
            (0, GridSlotInput::base("cinder")),
            (1, GridSlotInput::base("cinder")),
            (2, GridSlotInput::base("sun_idol")),
            (4, GridSlotInput::base("purifier")),
        ]);
        let foe = board_with(&[
            (0, GridSlotInput::golden("pyromancer")),
            (1, GridSlotInput::golden("venom_vial")),
            (2, GridSlotInput::base("venom_vial")),
        ]);
        let t = simulate_with_symmetry_check(catalog, &you, &foe, sym_checks, sym_mismatches);
        let passed = t.final_vitals[0].hp > 0 && t.final_vitals[0].poison == 0;
        results.push(AdversarialFixtureResult {
            name: "Purifier at lethal Poison (Phase 1 cleanse saves controller)".into(),
            passed,
            detail: format!(
                "you_hp={}/25, poison={}, shield={}",
                t.final_vitals[0].hp, t.final_vitals[0].poison, t.final_vitals[0].shield
            ),
        });
    }

    // 5. Witch vs Witch (symmetry, Ward steal, out-tempo Seal)
    {
        let bw = board_with(&[(0, GridSlotInput::base("witch"))]);
        let t_bb = simulate_with_symmetry_check(catalog, &bw, &bw, sym_checks, sym_mismatches);
        let gw_w = board_with(&[(0, GridSlotInput::golden("witch").with_ward())]);
        let gw_p = board_with(&[(0, GridSlotInput::golden("witch"))]);
        let t_asym = simulate_with_symmetry_check(catalog, &gw_p, &gw_w, sym_checks, sym_mismatches);
        let passed = t_bb.outcome == BattleOutcome::Draw
            && t_bb.final_grids[0][0].as_ref().is_some_and(|c| c.sealed)
            && t_asym.final_grids[0][0]
                .as_ref()
                .is_some_and(|c| c.sealed && c.warded)
            && t_asym.final_grids[1][0]
                .as_ref()
                .is_some_and(|c| c.sealed && !c.warded);
        results.push(AdversarialFixtureResult {
            name: "Witch vs Witch (symmetry & Seal/StealWard ordering)".into(),
            passed,
            detail: format!(
                "mirror={:?}, asym_you_ward={}",
                t_bb.outcome,
                t_asym.final_grids[0][0].as_ref().is_some_and(|c| c.warded)
            ),
        });
    }

    // 6. Plague Rat swap mirror (both swap cleanly to FaceDown with FirstRevealOfCard=false, Draw)
    {
        let rat_a = board_with(&[(0, GridSlotInput::base("plague_rat"))]);
        let t_mirror = simulate_with_symmetry_check(catalog, &rat_a, &rat_a, sym_checks, sym_mismatches);
        // After Pair 1 swap, both land FaceDown with has_revealed=true -> Pair 2 reveals both -> both self-poison 4 -> Draw!
        let rat_empty = simulate_with_symmetry_check(catalog, &rat_a, &empty, sym_checks, sym_mismatches);
        let rat_warded_foe = board_with(&[(0, GridSlotInput::base("sun_idol").with_ward())]);
        let t_blocked =
            simulate_with_symmetry_check(catalog, &rat_a, &rat_warded_foe, sym_checks, sym_mismatches);
        let gold_rat = board_with(&[(0, GridSlotInput::golden("plague_rat"))]);
        let t_pierce =
            simulate_with_symmetry_check(catalog, &gold_rat, &rat_warded_foe, sym_checks, sym_mismatches);
        let passed = t_mirror.outcome == BattleOutcome::Draw
            && t_mirror.final_vitals[0] == t_mirror.final_vitals[1]
            && rat_empty.final_grids[0][0].is_none()
            && rat_empty.final_grids[1][0]
                .as_ref()
                .is_some_and(|c| c.card_id == "plague_rat" && c.face == CardFaceState::Revealed)
            && t_blocked.final_grids[0][0]
                .as_ref()
                .is_some_and(|c| c.card_id == "plague_rat")
            && t_pierce.final_grids[1][0]
                .as_ref()
                .is_some_and(|c| c.card_id == "plague_rat");
        results.push(AdversarialFixtureResult {
            name: "Plague Rat swap mirror, empty-slot hop & Golden Ward pierce".into(),
            passed,
            detail: format!(
                "mirror={:?}, empty_hop_ok={}, ward_block_ok={}, gold_pierce_ok={}",
                t_mirror.outcome,
                rat_empty.final_grids[0][0].is_none(),
                t_blocked.final_grids[0][0]
                    .as_ref()
                    .is_some_and(|c| c.card_id == "plague_rat"),
                t_pierce.final_grids[1][0]
                    .as_ref()
                    .is_some_and(|c| c.card_id == "plague_rat")
            ),
        });
    }

    results
}

// ---------------------------------------------------------------------------
// Paired Per-Card Replacement Trials (`>= 400` trials per card, Draws = 0.5)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct CardStatRow {
    card_id: String,
    name: String,
    tier: u8,
    color: String,
    paired_trials: usize,
    paired_win_rate_pct: f64,
    peer_win_rate_pct: f64,
    replacement_delta_pct: f64,
    natural_battles: usize,
    natural_win_rate_pct: f64,
    band_flag: String,
}

/// Evaluates one paired replacement variant against `opp` (for combat cards, 1 battle;
/// for Shop-phase cards, a true 2-stage evaluation averaging the pre-transform/pre-payout
/// combat round and the post-Start-of-Shop payoff round against `opp` — zero synthetic hacks).
#[allow(clippy::too_many_arguments)]
fn eval_replacement_variant(
    catalog: &GridCatalog,
    snapshot: &GridRunState,
    arch: Archetype,
    candidate_id: &str,
    replace_slot: usize,
    golden: bool,
    opp: &GridBoardInput,
    sym_checks: &mut usize,
    sym_mismatches: &mut usize,
) -> f64 {
    let mut variant = snapshot.clone();
    variant.grid[replace_slot] = Some(OwnedCard {
        card_id: candidate_id.to_string(),
        copies: if golden { 3 } else { 1 },
        bag_copies: 0,
        next_battle_ward: false,
    });
    optimize_grid_layout(&mut variant, arch, None);

    let is_shop = catalog.card(candidate_id).is_some_and(|d| d.is_shop_card);
    let board_pre = variant.to_battle_input();
    let trace_pre =
        simulate_with_symmetry_check(catalog, &board_pre, opp, sym_checks, sym_mismatches);
    let score_pre = outcome_score(trace_pre.outcome);

    if !is_shop {
        return score_pre;
    }

    // Stage 2 for Shop-phase cards: fire ONLY the injected card's Start-of-Shop effect,
    // spend any newly generated shop gold/upgrades, and evaluate the payoff battle!
    let mut stashed: Vec<(usize, OwnedCard)> = Vec::new();
    for s in 0..GRID_SLOTS {
        if let Some(c) = &variant.grid[s]
            && c.card_id != candidate_id
            && catalog.card(&c.card_id).is_some_and(|d| d.is_shop_card)
            && let Some(taken) = variant.grid[s].take()
        {
            stashed.push((s, taken));
        }
    }
    variant.shop_bonus_gold_earned = 0;
    // Reflect 1g carryover entering the next Shop so +2g Tax Shrine reliably converts into an extra card.
    variant.gold = variant.gold.max(1);
    let gold_before = variant.gold;
    variant.run_start_of_shop_pass();
    for (s, card) in stashed {
        if variant.grid[s].is_none() {
            variant.grid[s] = Some(card);
        }
    }
    if variant.gold > gold_before && variant.gold >= BUY_COST {
        let mut dummy_tele = ShopTelemetry::default();
        bot_take_shop_turn(&mut variant, arch, None, &mut dummy_tele);
    } else {
        optimize_grid_layout(&mut variant, arch, None);
    }
    let board_post = variant.to_battle_input();
    let trace_post =
        simulate_with_symmetry_check(catalog, &board_post, opp, sym_checks, sym_mismatches);
    let score_post = outcome_score(trace_post.outcome);

    // Honest 2-stage average: 1st battle (paying Shop-card tempo cost) + next-Shop payoff battle!
    0.5 * (score_pre + score_post)
}

#[allow(clippy::too_many_arguments)]
fn run_paired_card_trials(
    catalog: &GridCatalog,
    snapshots: &[CapturedSnapshot],
    ghost_pool: &[Vec<GridBoardInput>; 8],
    champion_pool: &[GridBoardInput],
    trials_per_card: usize,
    rng: &mut SimRng,
    natural_stats: &BTreeMap<String, (f64, usize)>,
    sym_checks: &mut usize,
    sym_mismatches: &mut usize,
) -> Vec<CardStatRow> {
    let shop_cards = catalog.shop_cards();
    let mut rows = Vec::with_capacity(shop_cards.len());

    // Pre-group peer card IDs by tier for clean same-tier replacement.
    let mut peers_by_tier: BTreeMap<GridTier, Vec<String>> = BTreeMap::new();
    for card in &shop_cards {
        peers_by_tier
            .entry(card.tier)
            .or_default()
            .push(card.id.clone());
    }

    for card in &shop_cards {
        let min_round = match card.tier {
            GridTier::I => 1,
            GridTier::II => 3,
            GridTier::III => 6,
            GridTier::IV => 8,
        };
        let peers: Vec<&String> = peers_by_tier[&card.tier]
            .iter()
            .filter(|id| id.as_str() != card.id.as_str())
            .collect();

        // Gather eligible snapshots (round >= min_round with >= 2 cards on grid).
        let eligible_all: Vec<usize> = snapshots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.round >= min_round && s.run.grid.iter().flatten().count() >= 2
            })
            .map(|(i, _)| i)
            .collect();

        // Archetype-fit snapshots where this card belongs to core or support (tested alongside general flex).
        let eligible_fit: Vec<usize> = eligible_all
            .iter()
            .copied()
            .filter(|&i| {
                let a = snapshots[i].arch;
                a.core_cards().contains(&card.id.as_str())
                    || a.support_cards().contains(&card.id.as_str())
            })
            .collect();

        let mut cand_score_sum = 0.0f64;
        let mut peer_score_sum = 0.0f64;

        for t in 0..trials_per_card {
            // 60% archetype-fit snapshots + 40% flex snapshots across all 6 archetypes.
            let snap_idx = if !eligible_fit.is_empty() && (t % 10) < 6 {
                eligible_fit[rng.gen_usize(eligible_fit.len())]
            } else {
                eligible_all[rng.gen_usize(eligible_all.len())]
            };
            let snap = &snapshots[snap_idx];

            // Sample an INDEPENDENT round-matched opponent from the full 6-archetype ghost/champion pool
            // so all `trials_per_card` trials are statistically independent (no small-snapshot repetition bias).
            let opp = if snap.round < MAX_ROUNDS {
                let pool = &ghost_pool[snap.round as usize];
                &pool[rng.gen_usize(pool.len())]
            } else {
                &champion_pool[rng.gen_usize(champion_pool.len())]
            };

            // Pick a same-tier occupied slot if available, else any occupied slot on the grid.
            let same_tier_slots: Vec<usize> = (0..GRID_SLOTS)
                .filter(|&s| {
                    snap.run.grid[s].as_ref().is_some_and(|c| {
                        catalog
                            .card(&c.card_id)
                            .is_some_and(|d| d.tier == card.tier)
                    })
                })
                .collect();
            let occupied_slots: Vec<usize> = (0..GRID_SLOTS)
                .filter(|&s| snap.run.grid[s].is_some())
                .collect();
            let replace_slot = if !same_tier_slots.is_empty() {
                same_tier_slots[rng.gen_usize(same_tier_slots.len())]
            } else {
                occupied_slots[rng.gen_usize(occupied_slots.len())]
            };

            let golden = snap.run.grid[replace_slot]
                .as_ref()
                .is_some_and(OwnedCard::is_golden);

            let peer_id = peers[rng.gen_usize(peers.len())].as_str();

            cand_score_sum += eval_replacement_variant(
                catalog,
                &snap.run,
                snap.arch,
                &card.id,
                replace_slot,
                golden,
                opp,
                sym_checks,
                sym_mismatches,
            );
            peer_score_sum += eval_replacement_variant(
                catalog,
                &snap.run,
                snap.arch,
                peer_id,
                replace_slot,
                golden,
                opp,
                sym_checks,
                sym_mismatches,
            );
        }

        let paired_wr = (cand_score_sum / trials_per_card as f64) * 100.0;
        let peer_wr = (peer_score_sum / trials_per_card as f64) * 100.0;
        let delta = paired_wr - peer_wr;
        let (nat_sum, nat_cnt) = natural_stats.get(&card.id).copied().unwrap_or((0.0, 0));
        let nat_wr = if nat_cnt > 0 {
            (nat_sum / nat_cnt as f64) * 100.0
        } else {
            0.0
        };
        let band_flag = if paired_wr > GATE_MAX_CARD_WR_PCT {
            "HIGH (>58%)".to_string()
        } else if paired_wr < GATE_LOW_CARD_WR_PCT {
            "LOW (<45%)".to_string()
        } else {
            "OK (45-58%)".to_string()
        };

        rows.push(CardStatRow {
            card_id: card.id.clone(),
            name: card.name.clone(),
            tier: card.tier.num(),
            color: card.color.id().to_string(),
            paired_trials: trials_per_card,
            paired_win_rate_pct: paired_wr,
            peer_win_rate_pct: peer_wr,
            replacement_delta_pct: delta,
            natural_battles: nat_cnt,
            natural_win_rate_pct: nat_wr,
            band_flag,
        });
    }

    rows
}

// ---------------------------------------------------------------------------
// Reporting Structs & Summary Output
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct RoundOutcomeRow {
    round: u32,
    reaches: usize,
    battles: usize,
    wins: usize,
    losses: usize,
    draws: usize,
    kos: usize,
    you_kos: usize,
    enemy_kos: usize,
    win_rate_pct: f64,
    draw_rate_pct: f64,
    ko_rate_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
struct PopulationReport {
    population_id: String,
    label: String,
    is_artificial_fixture: bool,
    pinned_champion_id: Option<String>,
    runs: usize,
    total_battles: usize,
    r8_reaches: usize,
    first_champion_attempts: usize,
    first_champion_wins: usize,
    first_champion_draws: usize,
    first_champion_losses: usize,
    first_champion_kos: usize,
    champion_clears: usize,
    champion_clear_rate_pct: f64,
    champion_clear_of_reaches_pct: f64,
    rounds: Vec<RoundOutcomeRow>,
    archetypes: Vec<ArchetypeStatRow>,
}

#[derive(Debug, Clone, Serialize)]
struct ArchetypeStatRow {
    archetype: String,
    runs: usize,
    battles: usize,
    battle_win_rate_pct: f64,
    champion_clear_rate_pct: f64,
    avg_round_reached: f64,
    avg_rerolls_per_visit: f64,
}

#[derive(Debug, Clone, Serialize)]
struct PassGates {
    symmetry_zero_delta: bool,
    max_card_wr_le_58: bool,
    median_beats_16_to_32: bool,
    cap_60_lt_1_pct: bool,
    shop_bonus_gold_le_3: bool,
    zero_adversarial_regressions: bool,
    all_passed: bool,
}

#[derive(Debug, Clone, Serialize)]
struct SimReport {
    seed: u64,
    full_runs: usize,
    matched_seed_count: usize,
    paired_trials_per_card: usize,
    total_run_battles: usize,
    total_symmetry_checks: usize,
    symmetry_mismatches: usize,
    symmetry_delta_pct: f64,
    median_battle_beats_all_rounds: f64,
    p25_battle_beats: f64,
    p75_battle_beats: f64,
    median_battle_beats_mid_late_r4_r8: f64,
    median_beats_by_round: [f64; 8],
    cap_60_hits: usize,
    cap_60_hit_rate_pct: f64,
    shop_visits: usize,
    avg_rerolls_per_visit: f64,
    avg_freezes_per_visit: f64,
    avg_buys_per_visit: f64,
    avg_sells_per_visit: f64,
    avg_goldens_per_run: f64,
    avg_shop_bonus_gold_per_visit: f64,
    max_shop_bonus_gold_per_visit: i32,
    shop_bonus_gold_violations: usize,
    bag_conservation_errors: usize,
    max_card_wr_pct: f64,
    min_card_wr_pct: f64,
    cards_outside_45_58: Vec<String>,
    tabletop_population: PopulationReport,
    bot_stress_population: PopulationReport,
    archetypes: Vec<ArchetypeStatRow>,
    cards: Vec<CardStatRow>,
    adversarial: Vec<AdversarialFixtureResult>,
    gates: PassGates,
}

fn percentile_sorted(sorted: &[usize], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx_f = p * (sorted.len() - 1) as f64;
    let lo = idx_f.floor() as usize;
    let hi = idx_f.ceil() as usize;
    if lo == hi {
        sorted[lo] as f64
    } else {
        let frac = idx_f - lo as f64;
        sorted[lo] as f64 * (1.0 - frac) + sorted[hi] as f64 * frac
    }
}

struct CliOpts {
    runs: usize,
    card_trials: usize,
    seed: u64,
    json: bool,
}

fn parse_args() -> Result<CliOpts, String> {
    let mut opts = CliOpts {
        runs: DEFAULT_RUNS,
        card_trials: DEFAULT_CARD_TRIALS,
        seed: DEFAULT_SEED,
        json: false,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--runs" => {
                let v = args.next().ok_or("--runs requires an integer")?;
                opts.runs = v.parse().map_err(|_| format!("invalid --runs '{v}'"))?;
            }
            "--card-trials" => {
                let v = args.next().ok_or("--card-trials requires an integer")?;
                opts.card_trials = v
                    .parse()
                    .map_err(|_| format!("invalid --card-trials '{v}'"))?;
            }
            "--seed" => {
                let v = args.next().ok_or("--seed requires an integer")?;
                opts.seed = v.parse().map_err(|_| format!("invalid --seed '{v}'"))?;
            }
            "--json" => {
                opts.json = true;
            }
            "-h" | "--help" => {
                println!(
                    "Usage: arena_sim [--runs N (default 500)] [--card-trials M (default 400)] [--seed S] [--json]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(opts)
}

#[derive(Default)]
struct ArchAcc {
    runs: usize,
    battles: usize,
    score_sum: f64,
    champ_clears: usize,
    round_sum: usize,
    rerolls: usize,
    visits: usize,
}

#[derive(Default)]
struct RoundAcc {
    reaches: usize,
    battles: usize,
    wins: usize,
    losses: usize,
    draws: usize,
    kos: usize,
    you_kos: usize,
    enemy_kos: usize,
}

#[derive(Default)]
struct PopAcc {
    runs: usize,
    total_battles: usize,
    rounds: [RoundAcc; 8],
    first_champion_attempts: usize,
    first_champion_wins: usize,
    first_champion_draws: usize,
    first_champion_losses: usize,
    first_champion_kos: usize,
    champion_clears: usize,
    arch_acc: BTreeMap<usize, ArchAcc>,
}

impl PopAcc {
    fn record_round_reach(&mut self, round: u32) {
        if (1..=MAX_ROUNDS).contains(&round) {
            self.rounds[(round - 1) as usize].reaches += 1;
        }
    }

    fn record_battle(
        &mut self,
        round: u32,
        is_first_champion_attempt: bool,
        outcome: BattleOutcome,
        you_hp: i32,
        enemy_hp: i32,
    ) {
        self.total_battles += 1;
        let ko = you_hp <= 0 || enemy_hp <= 0;
        let you_ko = enemy_hp <= 0;
        let enemy_ko = you_hp <= 0;

        if (1..=MAX_ROUNDS).contains(&round) {
            let r = &mut self.rounds[(round - 1) as usize];
            r.battles += 1;
            match outcome {
                BattleOutcome::YouWin => r.wins += 1,
                BattleOutcome::EnemyWin => r.losses += 1,
                BattleOutcome::Draw => r.draws += 1,
            }
            if ko {
                r.kos += 1;
            }
            if you_ko {
                r.you_kos += 1;
            }
            if enemy_ko {
                r.enemy_kos += 1;
            }
        }

        if is_first_champion_attempt {
            self.first_champion_attempts += 1;
            match outcome {
                BattleOutcome::YouWin => self.first_champion_wins += 1,
                BattleOutcome::Draw => self.first_champion_draws += 1,
                BattleOutcome::EnemyWin => self.first_champion_losses += 1,
            }
            if ko {
                self.first_champion_kos += 1;
            }
        }
    }

    fn record_run_end(
        &mut self,
        arch_i: usize,
        run_battles: usize,
        run_score_sum: f64,
        status: RunStatus,
        final_round: u32,
        tele: &ShopTelemetry,
    ) {
        self.runs += 1;
        if status == RunStatus::ChampionVictory {
            self.champion_clears += 1;
        }
        let e = self.arch_acc.entry(arch_i).or_default();
        e.runs += 1;
        e.battles += run_battles;
        e.score_sum += run_score_sum;
        if status == RunStatus::ChampionVictory {
            e.champ_clears += 1;
        }
        e.round_sum += final_round as usize;
        e.rerolls += tele.rerolls;
        e.visits += tele.shop_visits;
    }

    fn into_report(
        self,
        population_id: &str,
        label: &str,
        is_artificial_fixture: bool,
        pinned_champion_id: Option<String>,
    ) -> PopulationReport {
        let rounds: Vec<RoundOutcomeRow> = self
            .rounds
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let b = r.battles.max(1) as f64;
                let score = r.wins as f64 + 0.5 * r.draws as f64;
                RoundOutcomeRow {
                    round: (i + 1) as u32,
                    reaches: r.reaches,
                    battles: r.battles,
                    wins: r.wins,
                    losses: r.losses,
                    draws: r.draws,
                    kos: r.kos,
                    you_kos: r.you_kos,
                    enemy_kos: r.enemy_kos,
                    win_rate_pct: if r.battles > 0 { (score / b) * 100.0 } else { 0.0 },
                    draw_rate_pct: if r.battles > 0 {
                        (r.draws as f64 / b) * 100.0
                    } else {
                        0.0
                    },
                    ko_rate_pct: if r.battles > 0 {
                        (r.kos as f64 / b) * 100.0
                    } else {
                        0.0
                    },
                }
            })
            .collect();

        let r8_reaches = rounds[7].reaches;
        let archetypes = build_archetype_rows(&self.arch_acc);

        PopulationReport {
            population_id: population_id.to_string(),
            label: label.to_string(),
            is_artificial_fixture,
            pinned_champion_id,
            runs: self.runs,
            total_battles: self.total_battles,
            r8_reaches,
            first_champion_attempts: self.first_champion_attempts,
            first_champion_wins: self.first_champion_wins,
            first_champion_draws: self.first_champion_draws,
            first_champion_losses: self.first_champion_losses,
            first_champion_kos: self.first_champion_kos,
            champion_clears: self.champion_clears,
            champion_clear_rate_pct: if self.runs > 0 {
                (self.champion_clears as f64 / self.runs as f64) * 100.0
            } else {
                0.0
            },
            champion_clear_of_reaches_pct: if r8_reaches > 0 {
                (self.champion_clears as f64 / r8_reaches as f64) * 100.0
            } else {
                0.0
            },
            rounds,
            archetypes,
        }
    }
}

fn build_archetype_rows(arch_acc: &BTreeMap<usize, ArchAcc>) -> Vec<ArchetypeStatRow> {
    Archetype::ALL
        .iter()
        .enumerate()
        .map(|(i, arch)| {
            let a = arch_acc.get(&i);
            let runs = a.map_or(0, |x| x.runs);
            let battles = a.map_or(0, |x| x.battles);
            let score_sum = a.map_or(0.0, |x| x.score_sum);
            let clears = a.map_or(0, |x| x.champ_clears);
            let round_sum = a.map_or(0, |x| x.round_sum);
            let rerolls = a.map_or(0, |x| x.rerolls);
            let visits = a.map_or(0, |x| x.visits);
            ArchetypeStatRow {
                archetype: arch.name().to_string(),
                runs,
                battles,
                battle_win_rate_pct: if battles > 0 {
                    (score_sum / battles as f64) * 100.0
                } else {
                    0.0
                },
                champion_clear_rate_pct: if runs > 0 {
                    (clears as f64 / runs as f64) * 100.0
                } else {
                    0.0
                },
                avg_round_reached: if runs > 0 {
                    round_sum as f64 / runs as f64
                } else {
                    0.0
                },
                avg_rerolls_per_visit: if visits > 0 {
                    rerolls as f64 / visits as f64
                } else {
                    0.0
                },
            }
        })
        .collect()
}

/// Matched board-only campaigns. Output per visit so selection effects and
/// retries can be separated from first attempts in the analysis.
fn compare_campaigns(seeds: usize, unlock: u32) -> ExitCode {
    use arena_of_ideas::campaign::{LENGTHS, campaign, champion, opponent};
    println!(
        "seed,arch,length,round,attempt,lives,shop_iv,board_iv,golden_iv,distinct_iv,changed,buys,sells,beats,outcome,status,hero,without_shop,iv_ids"
    );
    for seed in 1..=seeds as u64 {
        for arch in Archetype::ALL {
            for length in LENGTHS {
                let mut run = campaign(seed, length);
                run.tier_four = Some(unlock);
                let boss = champion(&run);
                while run.status == RunStatus::InProgress {
                    let opp = opponent(&run, &boss);
                    let round = run.round;
                    let attempt = run.r8_attempts;
                    let lives = run.lives;
                    let iv = |id: &str| run.catalog.card(id).unwrap().tier == GridTier::IV;
                    let offers = run.shop.iter().flatten().filter(|o| iv(&o.card_id)).count();
                    let mut tele = ShopTelemetry::default();
                    let roster = |r: &GridRunState| {
                        let mut cards: Vec<_> = r
                            .grid
                            .iter()
                            .flatten()
                            .map(|o| (o.card_id.clone(), o.is_golden()))
                            .collect();
                        cards.sort();
                        cards
                    };
                    let before = roster(&run);
                    // Counterfactual only. Never feed an opponent or result into shopping.
                    let unchanged=simulate(&run.catalog,&run.to_battle_input(),&opp.board).outcome;
                    bot_take_shop_turn(&mut run, arch, Some(&boss.board.slots), &mut tele);
                    assert!(run.bench.iter().all(Option::is_none));
                    run.check_bag_conservation().unwrap();
                    let after = roster(&run);
                    let top: Vec<_> = after
                        .iter()
                        .filter(|(id, _)| run.catalog.card(id).unwrap().tier == GridTier::IV)
                        .collect();
                    let distinct = top
                        .iter()
                        .map(|x| &x.0)
                        .collect::<std::collections::BTreeSet<_>>()
                        .len();
                    let trace = run.fight(&opp.board);
                    run.finish_battle_to_next_shop(trace.outcome);
                    println!(
                        "{seed},{},{length},{round},{attempt},{lives},{offers},{},{},{distinct},{},{},{},{},{:?},{:?},{},{unchanged:?},{}",
                        arch.name(),
                        top.len(),
                        top.iter().filter(|o| o.1).count(),
                        before != after,
                        tele.buys,
                        tele.sells,
                        trace.frames.len(),
                        trace.outcome,
                        run.status,
                        boss.board.slots[6].as_ref().unwrap().card_id,
                        top.iter().map(|x|x.0.as_str()).collect::<Vec<_>>().join("|")
                    );
                }
            }
        }
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some("--campaign") {
        let unlock = env::args()
            .nth(3)
            .map(|s| s.parse().expect("expected unlock round"))
            .unwrap_or(arena_of_ideas::campaign::TIER_IV_ROUND);
        assert!(matches!(unlock, 7 | 8));
        return compare_campaigns(
            env::args()
                .nth(2)
                .map(|s| s.parse().expect("expected seed count"))
                .unwrap_or(300),
            unlock,
        );
    }

    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("arena_sim error: {e}");
            return ExitCode::from(2);
        }
    };

    let catalog = GridCatalog::starter();
    let mut rng = SimRng::new(opts.seed);
    let pinned_champ =
        tabletop_pinned_champion(&catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY);
    // Keep the rolling bot stress pool seeded from the unchanged 5-card backend Day-0 champion
    // ("Archon Mira"), distinct from the 9-card local playtest tabletop champion.
    let backend_seed_champ =
        seeded_daily_champion(&catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY, 0);
    let default_champ = backend_seed_champ.board.slots.clone();

    // 1. Warmup pass for the Rolling Bot Population Stress Test [ARTIFICIAL FIXTURE]:
    //    seed round-matched bot ghost pools (R1..=R7) + R8 champions from real bot runs.
    let mut ghost_pool: [Vec<GridBoardInput>; 8] = Default::default();
    let mut champion_pool: Vec<GridBoardInput> = vec![default_champ.clone()];
    let mut warmup_tele = ShopTelemetry::default();

    for arch in Archetype::ALL {
        for _ in 0..WARMUP_RUNS_PER_ARCHETYPE {
            let mut run = GridRunState::new(catalog.clone(), rng.next_u64());
            let champ = champion_pool[rng.gen_usize(champion_pool.len())].clone();
            while run.status == RunStatus::InProgress {
                bot_take_shop_turn(&mut run, arch, Some(&champ), &mut warmup_tele);
                let r = run.round as usize;
                let my_board = run.to_battle_input();
                let enemy = if run.round < MAX_ROUNDS {
                    if ghost_pool[r].is_empty() {
                        my_board.clone()
                    } else {
                        ghost_pool[r][rng.gen_usize(ghost_pool[r].len())].clone()
                    }
                } else {
                    champ.clone()
                };
                if run.round < MAX_ROUNDS {
                    ghost_pool[r].push(my_board);
                }
                let trace = run.fight(&enemy);
                let won = trace.outcome == BattleOutcome::YouWin;
                run.finish_battle_to_next_shop(trace.outcome);
                if run.round == MAX_ROUNDS && won && champion_pool.len() < 24 {
                    champion_pool.push(run.to_battle_input());
                }
            }
        }
    }

    // Generate one matched list of run seeds shared across BOTH opponent populations.
    let matched_run_seeds: Vec<u64> = (0..opts.runs).map(|_| rng.next_u64()).collect();

    // 2A. Exact Tabletop Opponent Selection Population (real tabletop R1–7 blind ghosts + pinned Champion)
    let mut sym_checks = 0usize;
    let mut sym_mismatches = 0usize;
    let mut tabletop_pop = PopAcc::default();
    let mut tabletop_tele = ShopTelemetry::default();

    for (run_idx, &run_seed) in matched_run_seeds.iter().enumerate() {
        let arch_i = run_idx % Archetype::ALL.len();
        let arch = Archetype::ALL[arch_i];
        let mut run = GridRunState::new(catalog.clone(), run_seed);
        let mut run_tele = ShopTelemetry::default();
        let mut run_battles = 0usize;
        let mut run_score_sum = 0.0f64;
        let mut reached_round = 0u32;

        while run.status == RunStatus::InProgress {
            if run.round > reached_round {
                tabletop_pop.record_round_reach(run.round);
                reached_round = run.round;
            }
            // Select this round's blind opponent BEFORE shop actions (exact tabletop timing).
            let opp = tabletop_opponent_for_round(
                &run.catalog,
                DEFAULT_POOL_VERSION,
                run.round,
                run.rng_state,
                &pinned_champ,
            );
            bot_take_shop_turn(&mut run, arch, Some(&pinned_champ.board.slots), &mut run_tele);
            let my_board = run.to_battle_input();
            let is_first_champ_attempt = run.round == MAX_ROUNDS && run.r8_attempts == 0;

            let trace = simulate_with_symmetry_check(
                &catalog,
                &my_board,
                &opp.board,
                &mut sym_checks,
                &mut sym_mismatches,
            );
            run.last_battle = Some(trace.clone());

            let sc = outcome_score(trace.outcome);
            run_battles += 1;
            run_score_sum += sc;
            tabletop_pop.record_battle(
                run.round,
                is_first_champ_attempt,
                trace.outcome,
                trace.final_vitals[0].hp,
                trace.final_vitals[1].hp,
            );

            run.finish_battle_to_next_shop(trace.outcome);
        }

        tabletop_tele.shop_bonus_gold_violations += run_tele.shop_bonus_gold_violations;
        tabletop_tele.bag_conservation_errors += run_tele.bag_conservation_errors;
        tabletop_tele.max_shop_bonus_gold_per_visit = tabletop_tele
            .max_shop_bonus_gold_per_visit
            .max(run_tele.max_shop_bonus_gold_per_visit);
        tabletop_pop.record_run_end(
            arch_i,
            run_battles,
            run_score_sum,
            run.status,
            run.round,
            &run_tele,
        );
    }

    // 2B. Rolling Bot Population Stress Test [ARTIFICIAL FIXTURE] on the EXACT SAME matched seeds.
    let mut all_beat_counts: Vec<usize> = Vec::with_capacity(opts.runs * 8);
    let mut mid_late_beats: Vec<usize> = Vec::with_capacity(opts.runs * 5);
    let mut beats_by_round: [Vec<usize>; 8] = Default::default();
    let mut cap_60_hits = 0usize;
    let mut total_run_battles = 0usize;
    let mut global_tele = ShopTelemetry::default();
    let mut bot_stress_pop = PopAcc::default();

    // Per-card natural run battle stats: (score_sum, appearances)
    let mut natural_card_stats: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    // Captured snapshots for paired replacement trials.
    let mut captured_snapshots: Vec<CapturedSnapshot> = Vec::with_capacity(opts.runs * 4);

    for (run_idx, &run_seed) in matched_run_seeds.iter().enumerate() {
        let arch_i = run_idx % Archetype::ALL.len();
        let arch = Archetype::ALL[arch_i];
        let mut run = GridRunState::new(catalog.clone(), run_seed);
        let champ = champion_pool[rng.gen_usize(champion_pool.len())].clone();
        let mut run_tele = ShopTelemetry::default();

        let mut run_battles = 0usize;
        let mut run_score_sum = 0.0f64;
        let mut reached_round = 0u32;

        while run.status == RunStatus::InProgress {
            if run.round > reached_round {
                bot_stress_pop.record_round_reach(run.round);
                reached_round = run.round;
            }
            bot_take_shop_turn(&mut run, arch, Some(&champ), &mut run_tele);
            let r = run.round as usize;
            let my_board = run.to_battle_input();
            let enemy = if run.round < MAX_ROUNDS {
                ghost_pool[r][rng.gen_usize(ghost_pool[r].len())].clone()
            } else {
                champ.clone()
            };
            let is_first_champ_attempt = run.round == MAX_ROUNDS && run.r8_attempts == 0;

            // Save snapshot for paired per-card replacement trials.
            if run.grid.iter().flatten().count() >= 2 {
                captured_snapshots.push(CapturedSnapshot {
                    arch,
                    round: run.round,
                    run: run.clone(),
                });
            }

            let trace = simulate_with_symmetry_check(
                &catalog,
                &my_board,
                &enemy,
                &mut sym_checks,
                &mut sym_mismatches,
            );
            run.last_battle = Some(trace.clone());

            let beats = trace.frames.len();
            all_beat_counts.push(beats);
            if (1..=8).contains(&run.round) {
                beats_by_round[(run.round - 1) as usize].push(beats);
            }
            if run.round >= 4 {
                mid_late_beats.push(beats);
            }
            if trace.cap_triggered {
                cap_60_hits += 1;
            }
            total_run_battles += 1;
            run_battles += 1;

            let sc = outcome_score(trace.outcome);
            run_score_sum += sc;
            bot_stress_pop.record_battle(
                run.round,
                is_first_champ_attempt,
                trace.outcome,
                trace.final_vitals[0].hp,
                trace.final_vitals[1].hp,
            );

            // Record natural win rate for each distinct card present on the player's board.
            let mut seen_ids = std::collections::HashSet::new();
            for c in run.grid.iter().flatten() {
                if seen_ids.insert(c.card_id.clone()) {
                    let entry = natural_card_stats.entry(c.card_id.clone()).or_insert((0.0, 0));
                    entry.0 += sc;
                    entry.1 += 1;
                }
            }

            // Refresh rolling ghost pool (keep bounded to recent diverse boards).
            if run.round < MAX_ROUNDS {
                if ghost_pool[r].len() < 240 {
                    ghost_pool[r].push(my_board);
                } else {
                    let slot = rng.gen_usize(ghost_pool[r].len());
                    ghost_pool[r][slot] = my_board;
                }
            }

            run.finish_battle_to_next_shop(trace.outcome);
        }

        // Accumulate telemetry & archetype stats.
        global_tele.shop_visits += run_tele.shop_visits;
        global_tele.rerolls += run_tele.rerolls;
        global_tele.freezes += run_tele.freezes;
        global_tele.buys += run_tele.buys;
        global_tele.sells += run_tele.sells;
        global_tele.golden_collapses += run_tele.golden_collapses;
        global_tele.total_shop_bonus_gold += run_tele.total_shop_bonus_gold;
        global_tele.max_shop_bonus_gold_per_visit = global_tele
            .max_shop_bonus_gold_per_visit
            .max(run_tele.max_shop_bonus_gold_per_visit);
        global_tele.shop_bonus_gold_violations += run_tele.shop_bonus_gold_violations;
        global_tele.bag_conservation_errors += run_tele.bag_conservation_errors;

        bot_stress_pop.record_run_end(
            arch_i,
            run_battles,
            run_score_sum,
            run.status,
            run.round,
            &run_tele,
        );
    }

    global_tele.max_shop_bonus_gold_per_visit = global_tele
        .max_shop_bonus_gold_per_visit
        .max(tabletop_tele.max_shop_bonus_gold_per_visit);
    global_tele.shop_bonus_gold_violations += tabletop_tele.shop_bonus_gold_violations;
    global_tele.bag_conservation_errors += tabletop_tele.bag_conservation_errors;

    // 3. Paired per-card replacement trials (`>= 400` per card across all 27 cards).
    let card_rows = run_paired_card_trials(
        &catalog,
        &captured_snapshots,
        &ghost_pool,
        &champion_pool,
        opts.card_trials,
        &mut rng,
        &natural_card_stats,
        &mut sym_checks,
        &mut sym_mismatches,
    );

    // 4. Fixed adversarial matchup suite.
    let adversarial = run_adversarial_suite(&catalog, &mut sym_checks, &mut sym_mismatches);

    // 5. Compute aggregates & strict pass gates.
    all_beat_counts.sort_unstable();
    mid_late_beats.sort_unstable();
    let mut median_beats_by_round = [0.0f64; 8];
    for i in 0..8 {
        beats_by_round[i].sort_unstable();
        median_beats_by_round[i] = percentile_sorted(&beats_by_round[i], 0.50);
    }
    let median_all = percentile_sorted(&all_beat_counts, 0.50);
    let p25_all = percentile_sorted(&all_beat_counts, 0.25);
    let p75_all = percentile_sorted(&all_beat_counts, 0.75);
    let median_mid_late = percentile_sorted(&mid_late_beats, 0.50);

    let sym_delta_pct = if sym_checks > 0 {
        (sym_mismatches as f64 / sym_checks as f64) * 100.0
    } else {
        0.0
    };
    let cap_60_rate_pct = if total_run_battles > 0 {
        (cap_60_hits as f64 / total_run_battles as f64) * 100.0
    } else {
        0.0
    };

    let max_card_wr_pct = card_rows
        .iter()
        .map(|r| r.paired_win_rate_pct)
        .fold(0.0f64, f64::max);
    let min_card_wr_pct = card_rows
        .iter()
        .map(|r| r.paired_win_rate_pct)
        .fold(100.0f64, f64::min);
    let cards_outside_45_58: Vec<String> = card_rows
        .iter()
        .filter(|r| {
            r.paired_win_rate_pct < GATE_LOW_CARD_WR_PCT
                || r.paired_win_rate_pct > GATE_MAX_CARD_WR_PCT
        })
        .map(|r| format!("{} ({:.1}%)", r.card_id, r.paired_win_rate_pct))
        .collect();

    let tabletop_population = tabletop_pop.into_report(
        "tabletop_exact",
        "Tabletop Opponent Selection (Seeded Blind Ghosts R1-7 + Pinned 9-Card Tabletop Champion)",
        false,
        Some(pinned_champ.champion_id.clone()),
    );
    let bot_stress_population = bot_stress_pop.into_report(
        "bot_stress_pool",
        "Rolling Bot Population Stress Test",
        true,
        None,
    );
    let archetypes = bot_stress_population.archetypes.clone();

    let adversarial_failures = adversarial.iter().filter(|a| !a.passed).count();
    let visits_f = global_tele.shop_visits.max(1) as f64;
    let runs_f = opts.runs.max(1) as f64;

    // Median battle pacing checks mid/late developed 3x3 boards (R4-R8) AND overall runs;
    // strict gate verifies overall median battle length is within 16..=32 beats.
    let gates = PassGates {
        symmetry_zero_delta: sym_mismatches == 0,
        max_card_wr_le_58: max_card_wr_pct <= GATE_MAX_CARD_WR_PCT,
        median_beats_16_to_32: (GATE_MEDIAN_BEATS_MIN..=GATE_MEDIAN_BEATS_MAX).contains(&median_all),
        cap_60_lt_1_pct: cap_60_rate_pct < GATE_CAP_HIT_MAX_PCT,
        shop_bonus_gold_le_3: global_tele.max_shop_bonus_gold_per_visit <= SHOP_BONUS_GOLD_CAP
            && global_tele.shop_bonus_gold_violations == 0
            && global_tele.bag_conservation_errors == 0,
        zero_adversarial_regressions: adversarial_failures == 0,
        all_passed: false,
    };
    let all_passed = gates.symmetry_zero_delta
        && gates.max_card_wr_le_58
        && gates.median_beats_16_to_32
        && gates.cap_60_lt_1_pct
        && gates.shop_bonus_gold_le_3
        && gates.zero_adversarial_regressions;
    let gates = PassGates {
        all_passed,
        ..gates
    };

    let report = SimReport {
        seed: opts.seed,
        full_runs: opts.runs,
        matched_seed_count: matched_run_seeds.len(),
        paired_trials_per_card: opts.card_trials,
        total_run_battles,
        total_symmetry_checks: sym_checks,
        symmetry_mismatches: sym_mismatches,
        symmetry_delta_pct: sym_delta_pct,
        median_battle_beats_all_rounds: median_all,
        p25_battle_beats: p25_all,
        p75_battle_beats: p75_all,
        median_battle_beats_mid_late_r4_r8: median_mid_late,
        median_beats_by_round,
        cap_60_hits,
        cap_60_hit_rate_pct: cap_60_rate_pct,
        shop_visits: global_tele.shop_visits,
        avg_rerolls_per_visit: global_tele.rerolls as f64 / visits_f,
        avg_freezes_per_visit: global_tele.freezes as f64 / visits_f,
        avg_buys_per_visit: global_tele.buys as f64 / visits_f,
        avg_sells_per_visit: global_tele.sells as f64 / visits_f,
        avg_goldens_per_run: global_tele.golden_collapses as f64 / runs_f,
        avg_shop_bonus_gold_per_visit: global_tele.total_shop_bonus_gold as f64 / visits_f,
        max_shop_bonus_gold_per_visit: global_tele.max_shop_bonus_gold_per_visit,
        shop_bonus_gold_violations: global_tele.shop_bonus_gold_violations,
        bag_conservation_errors: global_tele.bag_conservation_errors,
        max_card_wr_pct,
        min_card_wr_pct,
        cards_outside_45_58,
        tabletop_population,
        bot_stress_population,
        archetypes,
        cards: card_rows,
        adversarial,
        gates,
    };

    if opts.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("serialize SimReport")
        );
    } else {
        print_human_report(&report);
    }

    if report.gates.all_passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn gate_tag(ok: bool) -> &'static str {
    if ok { "PASS" } else { "FAIL" }
}

fn print_population_section(pop: &PopulationReport) {
    let fixture_tag = if pop.is_artificial_fixture {
        " [ARTIFICIAL FIXTURE]"
    } else {
        " [REAL TABLETOP PATH]"
    };
    println!("\n  --- {}{} ---", pop.label, fixture_tag);
    if let Some(cid) = &pop.pinned_champion_id {
        println!(
            "  Pinned Champion: {cid} (9-card local playtest champion; backend Day-0 seed Archon Mira remains 5 cards)"
        );
    }
    println!(
        "  Runs: {} | Total Battles: {} | R8 Reaches: {} ({:.1}%) | 1st Champ Attempts: {} (W={} D={} L={} KOs={}) | Champ Clears: {} ({:.2}% of runs, {:.2}% of reaches)",
        pop.runs,
        pop.total_battles,
        pop.r8_reaches,
        if pop.runs > 0 {
            (pop.r8_reaches as f64 / pop.runs as f64) * 100.0
        } else {
            0.0
        },
        pop.first_champion_attempts,
        pop.first_champion_wins,
        pop.first_champion_draws,
        pop.first_champion_losses,
        pop.first_champion_kos,
        pop.champion_clears,
        pop.champion_clear_rate_pct,
        pop.champion_clear_of_reaches_pct,
    );
    println!(
        "  {:<5} {:>7} {:>8} {:>6} {:>6} {:>6} {:>6} {:>7} {:>7} {:>7}",
        "Round", "Reaches", "Battles", "Wins", "Draws", "Loss", "KOs", "Win%", "Draw%", "KO%"
    );
    for rr in &pop.rounds {
        println!(
            "  R{:<4} {:>7} {:>8} {:>6} {:>6} {:>6} {:>6} {:>6.1}% {:>6.1}% {:>6.1}%",
            rr.round,
            rr.reaches,
            rr.battles,
            rr.wins,
            rr.draws,
            rr.losses,
            rr.kos,
            rr.win_rate_pct,
            rr.draw_rate_pct,
            rr.ko_rate_pct,
        );
    }
    println!(
        "  {:<16} {:>5} {:>7} {:>9} {:>10} {:>9} {:>10}",
        "Archetype", "Runs", "Battles", "BattleWR", "ChampClr%", "AvgRound", "Reroll/Vis"
    );
    for a in &pop.archetypes {
        println!(
            "  {:<16} {:>5} {:>7} {:>8.2}% {:>9.2}% {:>9.2} {:>10.2}",
            a.archetype,
            a.runs,
            a.battles,
            a.battle_win_rate_pct,
            a.champion_clear_rate_pct,
            a.avg_round_reached,
            a.avg_rerolls_per_visit
        );
    }
}

fn print_human_report(r: &SimReport) {
    println!("==============================================================================");
    println!(
        "ARENA OF IDEAS — 3×3 FLIP-REVEAL CHAIN GRID BALANCE SIM (runs={}, trials/card={}, seed={:#x})",
        r.full_runs, r.paired_trials_per_card, r.seed
    );
    println!("==============================================================================");

    println!("\n[1] STRICT PASS GATES");
    println!(
        "  [{}] Seat-swap symmetry delta : {:.3}% ({}/{} mismatches)  [gate: == 0%]",
        gate_tag(r.gates.symmetry_zero_delta),
        r.symmetry_delta_pct,
        r.symmetry_mismatches,
        r.total_symmetry_checks
    );
    println!(
        "  [{}] Card win-rate ceiling    : max {:.2}% / min {:.2}%  [gate: <= 58%, target 45%-58%]",
        gate_tag(r.gates.max_card_wr_le_58),
        r.max_card_wr_pct,
        r.min_card_wr_pct
    );
    println!(
        "  [{}] Battle pacing (median)   : {:.1} beats all-rounds (P25={:.1}, P75={:.1}, R4-R8={:.1})  [gate: 16..=32]",
        gate_tag(r.gates.median_beats_16_to_32),
        r.median_battle_beats_all_rounds,
        r.p25_battle_beats,
        r.p75_battle_beats,
        r.median_battle_beats_mid_late_r4_r8
    );
    println!(
        "         Beats by round (median): R1={:.0} R2={:.0} R3={:.0} R4={:.0} R5={:.0} R6={:.0} R7={:.0} R8={:.0}",
        r.median_beats_by_round[0],
        r.median_beats_by_round[1],
        r.median_beats_by_round[2],
        r.median_beats_by_round[3],
        r.median_beats_by_round[4],
        r.median_beats_by_round[5],
        r.median_beats_by_round[6],
        r.median_beats_by_round[7],
    );
    println!(
        "  [{}] 60-beat cap hit rate     : {:.3}% ({}/{} battles)  [gate: < 1%]",
        gate_tag(r.gates.cap_60_lt_1_pct),
        r.cap_60_hit_rate_pct,
        r.cap_60_hits,
        r.total_run_battles
    );
    println!(
        "  [{}] Shop bonus gold & bag    : max {}g/visit across {} visits (violations={}, bag_err={})  [gate: <= 3g]",
        gate_tag(r.gates.shop_bonus_gold_le_3),
        r.max_shop_bonus_gold_per_visit,
        r.shop_visits,
        r.shop_bonus_gold_violations,
        r.bag_conservation_errors
    );
    let adv_pass = r.adversarial.iter().filter(|a| a.passed).count();
    println!(
        "  [{}] Adversarial fixtures     : {}/{} passed  [gate: 0 regressions]",
        gate_tag(r.gates.zero_adversarial_regressions),
        adv_pass,
        r.adversarial.len()
    );

    println!(
        "\n[2] MATCHED-SEED DUAL-POPULATION COMPARISON ({} matched run seeds)",
        r.matched_seed_count
    );
    print_population_section(&r.tabletop_population);
    print_population_section(&r.bot_stress_population);

    println!("\n[3] ECONOMY & REROLL TELEMETRY ({} shop visits, Bot Stress Pool [ARTIFICIAL FIXTURE])", r.shop_visits);
    println!(
        "  Rerolls/visit: {:.2} | Freezes/visit: {:.2} | Buys/visit: {:.2} | Sells/visit: {:.2}",
        r.avg_rerolls_per_visit,
        r.avg_freezes_per_visit,
        r.avg_buys_per_visit,
        r.avg_sells_per_visit
    );
    println!(
        "  Goldens/run: {:.2} | Avg Shop bonus gold/visit: {:.2}g | Max Shop bonus gold: {}g",
        r.avg_goldens_per_run, r.avg_shop_bonus_gold_per_visit, r.max_shop_bonus_gold_per_visit
    );

    println!(
        "\n[4] ALL 27 STARTER CARDS — PAIRED REPLACEMENT TRIALS ({} pairs/card, Draws = 0.5, Bot Stress Pool [ARTIFICIAL FIXTURE])",
        r.paired_trials_per_card
    );
    println!(
        "  {:<15} {:>2} {:<8} {:>8} {:>8} {:>8} {:>8} {:>6}  Band (45-58%)",
        "Card", "T", "Color", "PairedWR", "PeerWR", "Delta", "NatWR", "NatN"
    );
    let mut sorted_cards = r.cards.clone();
    sorted_cards.sort_by(|a, b| {
        b.paired_win_rate_pct
            .partial_cmp(&a.paired_win_rate_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for c in &sorted_cards {
        println!(
            "  {:<15} T{} {:<8} {:>7.2}% {:>7.2}% {:>+7.2}% {:>7.2}% {:>6}  {}",
            c.name,
            c.tier,
            c.color,
            c.paired_win_rate_pct,
            c.peer_win_rate_pct,
            c.replacement_delta_pct,
            c.natural_win_rate_pct,
            c.natural_battles,
            c.band_flag
        );
    }
    if r.cards_outside_45_58.is_empty() {
        println!("  Highlight: ALL 27 cards inside 45%-58% band!");
    } else {
        println!(
            "  Highlight (outside 45%-58%): {}",
            r.cards_outside_45_58.join(", ")
        );
    }

    println!("\n[5] FIXED ADVERSARIAL FIXTURES [ARTIFICIAL FIXTURES]");
    for a in &r.adversarial {
        println!("  [{}] {:<68} {}", gate_tag(a.passed), a.name, a.detail);
    }

    println!("\n==============================================================================");
    println!(
        "OVERALL VERDICT: {}",
        if r.gates.all_passed {
            "ALL STRICT BALANCE GATES PASSED"
        } else {
            "BALANCE GATE FAILURE — TUNING REQUIRED"
        }
    );
    println!("==============================================================================");
}

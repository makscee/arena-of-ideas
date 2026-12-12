//! Deterministic 3×3 Flip-Reveal Chain Grid default catalog, Day-0 Daily Champion,
//! and 6-archetype bot ghost synthesizer for fresh rotations (`< 20` player ghosts)
//! (`makscee/games#50` §5, Slice 2 `makscee/games#52`).

use crate::grid_cards::{GridCardDef, GridCatalog};
use crate::grid_combat::{GRID_SLOTS, GridBoardInput, GridSlotInput};
use crate::grid_run::{MAX_ROUNDS, unlocked_shop_tier};

use super::protocol::{ChampionRecord, GhostRecord, GhostSource, GridBoardSnapshot};

/// The 6 named archetype bots used for fresh-rotation ghost seeding & admission simulations.
pub const ARCHETYPE_BOTS: &[(&str, &[&str])] = &[
    (
        "FlipChain",
        &[
            "cinder",
            "pyromancer",
            "unbinder",
            "war_horn",
            "clockmaker",
            "sun_idol",
        ],
    ),
    (
        "NecroFurnace",
        &[
            "vampire",
            "necromancer",
            "blood_altar",
            "soul_furnace",
            "lich",
            "soul_crucible",
        ],
    ),
    (
        "ShieldAegis",
        &[
            "sun_idol",
            "purifier",
            "bastion",
            "thorn_wall",
            "aegis_pulse",
            "tax_shrine",
        ],
    ),
    (
        "PoisonControl",
        &[
            "venom_vial",
            "hermit",
            "thorn_wall",
            "plague_rat",
            "alchemist",
            "purifier",
        ],
    ),
    (
        "DisruptSwap",
        &[
            "mirror_trap",
            "plague_rat",
            "witch",
            "assassin",
            "inquisitor",
            "cinder",
        ],
    ),
    (
        "ChampionCounter",
        &[
            "pyromancer",
            "vampire",
            "war_horn",
            "witch",
            "mimic",
            "inquisitor",
        ],
    ),
];

/// Pure-Rust default 3×3 Chain Grid [`GridCatalog`] (27 starter cards + `skeleton` token).
pub fn default_grid_catalog() -> GridCatalog {
    GridCatalog::starter()
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn hash_str(s: &str) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

fn target_cards_for_round(round: u32) -> usize {
    match round {
        1 => 2,
        2 => 3,
        3 => 4,
        4 => 5,
        5 => 6,
        6 => 7,
        7 => 8,
        _ => 7,
    }
}

/// Synthesizes a valid deterministic 3×3 board for one archetype bot within `catalog` and `round`'s
/// unlocked shop tier. Works with ANY custom/rotated catalog (never panics on missing starter IDs).
fn synthesize_archetype_board(
    catalog: &GridCatalog,
    pool_version: &str,
    round: u32,
    archetype_name: &str,
    preferred_ids: &[&str],
    seed: u64,
) -> GridBoardSnapshot {
    let max_tier = unlocked_shop_tier(round);
    let eligible: Vec<&GridCardDef> = catalog
        .shop_cards()
        .into_iter()
        .filter(|c| c.tier <= max_tier)
        .collect();
    let preferred: Vec<&GridCardDef> = preferred_ids
        .iter()
        .filter_map(|id| catalog.card(id))
        .filter(|c| !c.is_token && c.tier <= max_tier)
        .collect();

    let count = target_cards_for_round(round).min(GRID_SLOTS);
    let mut rng = splitmix64(
        seed ^ hash_str(pool_version)
            ^ hash_str(archetype_name)
            ^ u64::from(round).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );

    let mut slots: GridBoardInput = Default::default();
    let mut slot_order: Vec<usize> = (0..GRID_SLOTS).collect();
    for i in (1..slot_order.len()).rev() {
        rng = splitmix64(rng);
        let j = (rng as usize) % (i + 1);
        slot_order.swap(i, j);
    }

    for &slot in slot_order.iter().take(count) {
        rng = splitmix64(rng);
        let pool = if !preferred.is_empty() && (rng % 10) < 8 {
            &preferred
        } else {
            &eligible
        };
        if pool.is_empty() {
            break;
        }
        rng = splitmix64(rng);
        let def = pool[(rng as usize) % pool.len()];
        rng = splitmix64(rng);
        let golden = round >= 5 && rng.is_multiple_of(5);
        slots[slot] = Some(GridSlotInput {
            card_id: def.id.clone(),
            golden,
            warded: false,
        });
    }

    GridBoardSnapshot {
        round,
        pool_version: pool_version.to_string(),
        slots,
        player_tag: format!("Bot:{archetype_name}"),
    }
}

/// Generates all 6 deterministic archetype bot ghosts for `(pool_version, round)` (`1..=7`),
/// used to auto-seed fresh rotations (`< 20` player ghosts).
pub fn seeded_archetype_ghosts(
    catalog: &GridCatalog,
    pool_version: &str,
    round: u32,
) -> Vec<GhostRecord> {
    let r = round.clamp(1, MAX_ROUNDS - 1);
    ARCHETYPE_BOTS
        .iter()
        .enumerate()
        .map(|(idx, &(name, prefs))| {
            let board = synthesize_archetype_board(
                catalog,
                pool_version,
                r,
                name,
                prefs,
                0x5EED_B070 ^ (idx as u64),
            );
            GhostRecord {
                ghost_id: format!("bot-{pool_version}-r{r}-{}", name.to_ascii_lowercase()),
                round: r,
                pool_version: pool_version.to_string(),
                player_tag: board.player_tag.clone(),
                board,
                source: GhostSource::SeededBot,
            }
        })
        .collect()
}

/// Deterministic blind same-round bot ghost for Rounds 1–7 (used for offline fallback or sparse pools).
pub fn seeded_ghost_for_round(
    catalog: &GridCatalog,
    pool_version: &str,
    round: u32,
    seed: u64,
) -> GhostRecord {
    let ghosts = seeded_archetype_ghosts(catalog, pool_version, round);
    ghosts[(seed as usize) % ghosts.len()].clone()
}

fn try_build_preset_grid(
    catalog: &GridCatalog,
    pool_version: &str,
    round: u32,
    player_tag: &str,
    entries: &[(usize, &str, bool)],
) -> Option<GridBoardSnapshot> {
    let max_tier = unlocked_shop_tier(round);
    let mut slots: GridBoardInput = Default::default();
    for &(idx, id, golden) in entries {
        if idx >= GRID_SLOTS {
            return None;
        }
        let def = catalog.card(id)?;
        if def.is_token || def.tier > max_tier {
            return None;
        }
        slots[idx] = Some(GridSlotInput {
            card_id: def.id.clone(),
            golden,
            warded: false,
        });
    }
    Some(GridBoardSnapshot {
        round,
        pool_version: pool_version.to_string(),
        slots,
        player_tag: player_tag.to_string(),
    })
}

/// Builds the seeded Day-0 Daily Champion ("Archon Mira") for `(day_key, pool_version)` on Round 8.
/// Leaves clean counter angles on the 3×3 grid so counter-built Round 8 boards can deterministically
/// defeat it, and falls back to a deterministic catalog-synthesized board for custom catalogs.
pub fn seeded_daily_champion(
    catalog: &GridCatalog,
    pool_version: &str,
    day_key: &str,
    crowned_at_unix: i64,
) -> ChampionRecord {
    let board = try_build_preset_grid(
        catalog,
        pool_version,
        MAX_ROUNDS,
        "Archon Mira",
        &[
            (0, "pyromancer", false),
            (1, "bastion", false),
            (4, "sun_idol", true),
            (5, "vampire", false),
            (7, "aegis_pulse", false),
        ],
    )
    .unwrap_or_else(|| {
        let mut b = synthesize_archetype_board(
            catalog,
            pool_version,
            MAX_ROUNDS,
            "ChampionCounter",
            ARCHETYPE_BOTS[5].1,
            0xA12E_DA11,
        );
        b.player_tag = "Archon Mira".to_string();
        b
    });

    ChampionRecord {
        day_key: day_key.to_string(),
        pool_version: pool_version.to_string(),
        champion_id: format!("champ-{day_key}-{pool_version}-seed0"),
        player_tag: board.player_tag.clone(),
        board,
        crowned_at_unix,
        is_seeded_default: true,
        reign_record: "Seeded Day-0 Champion · Locked 24h".to_string(),
    }
}

/// Canonical UTC day key used by offline tabletop playtests and deterministic simulator runs.
pub const DEFAULT_TABLETOP_DAY_KEY: &str = "2026-12-12";

/// Canonical nine-card local playtest champion board (preserved from `e694e2968`), shared by
/// the Bevy tabletop, `arena_sim`, and playback regression tests.
///
/// Intentionally distinct from the five-card async PvP backend Day-0 seed champion
/// (`seeded_daily_champion`, "Archon Mira"), which stays unchanged for backend protocol tests.
pub fn default_tabletop_champion_board() -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    b[0] = Some(GridSlotInput::golden("pyromancer").with_ward());
    b[1] = Some(GridSlotInput::base("bastion"));
    b[2] = Some(GridSlotInput::golden("mirror_trap"));
    b[3] = Some(GridSlotInput::base("war_horn"));
    b[4] = Some(GridSlotInput::golden("sun_idol"));
    b[5] = Some(GridSlotInput::base("thorn_wall"));
    b[6] = Some(GridSlotInput::base("necromancer"));
    b[7] = Some(GridSlotInput::base("witch"));
    b[8] = Some(GridSlotInput::golden("aegis_pulse"));
    b
}

/// Resolved opponent for one round of a tabletop run (either a blind R1–7 ghost or the pinned R8 Champion).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabletopOpponent {
    pub round: u32,
    pub is_champion: bool,
    pub label: String,
    pub ghost_id: Option<String>,
    pub board: GridBoardInput,
}

/// Pins the single visible nine-card local playtest champion for a tabletop run (shared with
/// `arena_sim`), keeping the Round 8 playtest challenge intact while leaving the backend Day-0
/// seed champion (`seeded_daily_champion`, five-card "Archon Mira") unchanged.
/// Falls back to [`seeded_daily_champion`] only for custom catalogs missing starter cards.
pub fn tabletop_pinned_champion(
    catalog: &GridCatalog,
    pool_version: &str,
    day_key: &str,
) -> ChampionRecord {
    let slots = default_tabletop_champion_board();
    let max_tier = unlocked_shop_tier(MAX_ROUNDS);
    let all_valid = slots.iter().flatten().all(|entry| {
        catalog
            .card(&entry.card_id)
            .is_some_and(|def| !def.is_token && def.tier <= max_tier)
    });
    if !all_valid {
        return seeded_daily_champion(catalog, pool_version, day_key, 0);
    }

    let player_tag = "Tabletop Champion".to_string();
    ChampionRecord {
        day_key: day_key.to_string(),
        pool_version: pool_version.to_string(),
        champion_id: format!("champ-{day_key}-{pool_version}-tabletop9"),
        player_tag: player_tag.clone(),
        board: GridBoardSnapshot {
            round: MAX_ROUNDS,
            pool_version: pool_version.to_string(),
            slots,
            player_tag,
        },
        crowned_at_unix: 0,
        is_seeded_default: true,
        reign_record: "Local Playtest 9-Card Champion · Pinned per Run".to_string(),
    }
}

/// Canonical opponent selector shared by the Bevy tabletop (initial R1, R2–8 transitions, and New Run)
/// and `arena_sim`. Rounds `1..=7` select a blind same-round seeded ghost via [`seeded_ghost_for_round`];
/// Round `8` faces the run's pinned visible [`ChampionRecord`].
pub fn tabletop_opponent_for_round(
    catalog: &GridCatalog,
    pool_version: &str,
    round: u32,
    selection_seed: u64,
    pinned_champion: &ChampionRecord,
) -> TabletopOpponent {
    if round >= MAX_ROUNDS {
        TabletopOpponent {
            round: MAX_ROUNDS,
            is_champion: true,
            label: pinned_champion.player_tag.clone(),
            ghost_id: None,
            board: pinned_champion.board.slots.clone(),
        }
    } else {
        let r = round.clamp(1, MAX_ROUNDS - 1);
        let ghost = seeded_ghost_for_round(catalog, pool_version, r, selection_seed);
        TabletopOpponent {
            round: r,
            is_champion: false,
            label: ghost.player_tag,
            ghost_id: Some(ghost.ghost_id),
            board: ghost.board.slots,
        }
    }
}

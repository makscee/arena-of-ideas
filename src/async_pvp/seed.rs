//! Pure-Rust default Pure Mode card catalog (Slice #28 curated starter set), seeded Day-0 Daily
//! Champion, and deterministic seeded R1–R11 bot ghosts (used both when the server pool is sparse
//! and for offline fallback).

use crate::battle::LANES;
use crate::cards::starter_run_catalog;
use crate::run::{CardCatalog, MAX_ROUNDS, SnapshotCard, tier_budget};

use super::protocol::{ChampionRecord, GhostRecord, GhostSource, PlayerBoardSnapshot};

/// Pure-Rust default Pure Mode [`CardCatalog`]: Slice #28's curated Starter Card Set
/// (20 base cards across 5 colors & Tiers I–III + 10 dual-color curated fusions across Tiers II–IV),
/// with zero Bevy dependencies.
///
/// `--catalog <path>` on `arena_server` can still override with any custom [`CardCatalog`].
pub fn default_pure_catalog() -> CardCatalog {
    starter_run_catalog()
}

fn try_build_preset_board(
    catalog: &CardCatalog,
    round: u32,
    player_tag: &str,
    lane_specs: [&[(&str, bool)]; LANES],
) -> Option<PlayerBoardSnapshot> {
    let mut lanes: [Vec<SnapshotCard>; LANES] = Default::default();
    let mut budget = 0u32;
    for (lane_idx, specs) in lane_specs.iter().enumerate() {
        for &(card_id, awoken) in *specs {
            let def = catalog.card(card_id)?;
            budget += def.budget_cost();
            lanes[lane_idx].push(SnapshotCard {
                card_id: def.id.clone(),
                awoken,
            });
        }
    }
    if budget == 0 || budget > tier_budget(round) {
        return None;
    }
    Some(PlayerBoardSnapshot {
        round,
        lanes,
        tier_budget_sum: budget,
        player_tag: player_tag.to_string(),
    })
}

/// Deterministic fallback board synthesizer that works with ANY valid [`CardCatalog`]
/// (including expanded rosters from Slice 2 or minimal test catalogs).
fn synthesize_catalog_board(
    catalog: &CardCatalog,
    round: u32,
    player_tag: &str,
    seed: u64,
) -> PlayerBoardSnapshot {
    let limit = tier_budget(round);
    let mut rng = splitmix64(seed ^ u64::from(round).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut lanes: [Vec<SnapshotCard>; LANES] = Default::default();
    let mut used = 0u32;

    // Prefer cards up to effective shop tier, allowing fusions on late rounds (8+).
    let max_tier = if round >= 8 {
        4
    } else {
        catalog.effective_shop_tier(round)
    };
    let mut eligible: Vec<&crate::run::CatalogCard> = catalog
        .cards
        .iter()
        .filter(|c| c.tier <= max_tier && (!c.is_fusion || round >= 8))
        .collect();
    if eligible.is_empty() {
        eligible = catalog.cards.iter().collect();
    }

    // Fill deterministically within tier_budget(round).
    let mut attempts = 0usize;
    while used < limit && attempts < 24 && !eligible.is_empty() {
        attempts += 1;
        rng = splitmix64(rng);
        let remaining = limit - used;
        let fitting: Vec<_> = eligible
            .iter()
            .copied()
            .filter(|c| c.budget_cost() <= remaining)
            .collect();
        if fitting.is_empty() {
            break;
        }
        let card = fitting[(rng as usize) % fitting.len()];
        rng = splitmix64(rng);
        // Leave Lane 5 open on Round 12 for readable counterplay when possible.
        let lane_cap = if round == MAX_ROUNDS {
            LANES - 1
        } else {
            LANES
        };
        let lane = (rng as usize) % lane_cap;
        let awoken = round >= 6 && !card.is_fusion && (rng & 3 == 0);
        lanes[lane].push(SnapshotCard {
            card_id: card.id.clone(),
            awoken,
        });
        used += card.budget_cost();
    }

    PlayerBoardSnapshot {
        round,
        lanes,
        tier_budget_sum: used,
        player_tag: player_tag.to_string(),
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Builds the seeded Day-0 Daily Champion for `day_key` (budget `12★`, Round 12).
/// Matches `pure_mode::daily_champion` ("Archon Mira") whenever Slice #28 starter cards exist in
/// `catalog` (`1+3 + 3 + 1+4 = 12★`, leaving Lanes 4–5 open as readable counter angles),
/// and falls back to a deterministic catalog-synthesized 12★ board for custom catalogs.
pub fn seeded_daily_champion(
    catalog: &CardCatalog,
    day_key: &str,
    crowned_at_unix: i64,
) -> ChampionRecord {
    let board = try_build_preset_board(
        catalog,
        MAX_ROUNDS,
        "Archon Mira",
        [
            &[("Squire", true), ("Pack Leader", false)],
            &[("Runeguard", false)],
            &[("Hexer", true), ("Soulwarden", false)],
            &[],
            &[],
        ],
    )
    .unwrap_or_else(|| {
        synthesize_catalog_board(catalog, MAX_ROUNDS, "Archon Mira", 0xA12E_DA11_u64)
    });

    ChampionRecord {
        day_key: day_key.to_string(),
        champion_id: format!("champ-{day_key}-seed0"),
        player_tag: board.player_tag.clone(),
        board,
        crowned_at_unix,
        is_seeded_default: true,
        reign_record: "Seeded Day-0 Champion · Locked 24h".to_string(),
    }
}

type LanePreset = [&'static [(&'static str, bool)]; LANES];

/// Deterministic blind same-round bot ghost for Rounds 1–11 (used when SQLite pool is sparse or
/// when running offline). Always respects `tier_budget(round)`.
pub fn seeded_ghost_for_round(catalog: &CardCatalog, round: u32, seed: u64) -> GhostRecord {
    let r = round.clamp(1, MAX_ROUNDS - 1);
    let preset: Option<(&str, LanePreset)> = match (r, seed % 2) {
        (1, 0) => Some((
            "Squire Orin",
            [&[("Knight", false)], &[], &[("Archer", false)], &[], &[]],
        )),
        (1, _) => Some((
            "Novice Fenn",
            [
                &[("Dragon Egg", false)],
                &[],
                &[],
                &[("Dual Wielder", false)],
                &[],
            ],
        )),
        (2, 0) => Some((
            "Scout Vex",
            [
                &[("Squire", false), ("Dual Wielder", false)],
                &[],
                &[("Hexer", false)],
                &[],
                &[],
            ],
        )),
        (2, _) => Some((
            "Spearhead Lyn",
            [
                &[("Knight", false), ("Archer", false)],
                &[],
                &[("Druid", false)],
                &[],
                &[],
            ],
        )),
        (3, 0) => Some((
            "Warden Talia",
            [
                &[("Druid", false), ("Dual Wielder", false)],
                &[],
                &[("Captain", false)],
                &[],
                &[],
            ],
        )),
        (3, _) => Some((
            "Ash Stalker",
            [
                &[("Archer", false)],
                &[("Reaper", false)],
                &[],
                &[("Cultist", false)],
                &[],
            ],
        )),
        (4, _) => Some((
            "Houndmaster",
            [
                &[("Cultist", false), ("Dragon Egg", false)],
                &[("Beastmaster", false)],
                &[("Archer", false)],
                &[],
                &[],
            ],
        )),
        (5, _) => Some((
            "Crypt Keeper",
            [
                &[("Knight", false)],
                &[("Necromancer", false)],
                &[("Reaper", false)],
                &[],
                &[("Dual Wielder", false)],
            ],
        )),
        (6, _) => Some((
            "Mirror Mage",
            [
                &[("Knight", true), ("Archer", false)],
                &[("Mimic", false)],
                &[("Bannerman", false)],
                &[("Druid", false)],
                &[],
            ],
        )),
        (7, _) => Some((
            "Dusk Legion",
            [
                &[("Squire", false), ("Paladin", false)],
                &[("Reaper", false)],
                &[("Hexer", false)],
                &[("Dual Wielder", true)],
                &[],
            ],
        )),
        (8, _) => Some((
            "Alpha Caller",
            [
                &[("Cultist", false), ("Beastmaster", true)],
                &[("Vanguard", false)],
                &[("Squire", false)],
                &[("Treant", false)],
                &[],
            ],
        )),
        (9, _) => Some((
            "Iron Reliquary",
            [
                &[("Knight", true), ("Pack Leader", false)],
                &[("Thornblade", false)],
                &[("Enchanter", false)],
                &[("Archer", true)],
                &[],
            ],
        )),
        (10, _) => Some((
            "Pale Choir",
            [
                &[("Knight", true), ("Vanguard", false)],
                &[("Vampire", false)],
                &[("Cultist", false), ("Lich", false)],
                &[("Dual Wielder", true)],
                &[],
            ],
        )),
        _ => Some((
            "Gatekeeper Sol",
            [
                &[("Squire", true), ("Battle Mage", false)],
                &[("Runeguard", false)],
                &[("Doombringer", false)],
                &[("Hexer", true)],
                &[],
            ],
        )),
    };

    let board = preset
        .and_then(|(tag, lanes)| try_build_preset_board(catalog, r, tag, lanes))
        .unwrap_or_else(|| {
            let tag = format!("Ghost Bot R{r}");
            synthesize_catalog_board(catalog, r, &tag, seed ^ 0x5EED_6057)
        });

    GhostRecord {
        ghost_id: format!("seed-r{r}-{}", seed % 2),
        round: r,
        player_tag: board.player_tag.clone(),
        board,
        source: GhostSource::SeededFallback,
    }
}

//! Pure-Rust default Pure Mode card catalog, seeded Day-0 Daily Champion, and deterministic
//! seeded R1–R11 bot ghosts (used both when the server pool is sparse and for offline fallback).

use crate::battle::{
    AuraHook, AuraSpec, AuraWhen, CopyMode, Effect, Inherit, LANES, LanePlace, SummonAt, Target,
    TeamPlace, Trigger, UnitSpec,
};
use crate::run::{CardCatalog, CatalogCard, FusionRecipe, MAX_ROUNDS, SnapshotCard, tier_budget};

use super::protocol::{ChampionRecord, GhostRecord, GhostSource, PlayerBoardSnapshot};

fn shield_aura(charges: u32) -> AuraSpec {
    AuraSpec::new("Shield", Some(charges), vec![AuraHook::Absorb])
}

fn armor_aura() -> AuraSpec {
    AuraSpec::new("Armor", None, vec![AuraHook::Reduce { by: 1, min: 1 }]).while_alive()
}

fn vengeance_aura() -> AuraSpec {
    AuraSpec::new(
        "Vengeance",
        None,
        vec![AuraHook::Rally {
            when: AuraWhen::AllyDeath,
            pwr: 1,
            hp: 0,
        }],
    )
    .once_per_round()
}

/// Pure-Rust default Pure Mode [`CardCatalog`] matching the 12 Foundation cards + Vanguard Bow
/// curated fusion (`src/cards.rs` + `src/pure_mode.rs`), with zero Bevy dependencies.
///
/// Slice 6 (or `--catalog <path>`) can supply any expanded catalog (such as Slice 2's curated
/// starter roster) without changing any Async PvP logic.
pub fn default_pure_catalog() -> CardCatalog {
    let wolf = UnitSpec::new("Wolf", 1, 1);
    let wolf_double = UnitSpec::new("Wolf", 1, 1).strikes(2);
    let dragon = UnitSpec::new("Dragon", 3, 2);
    let skeleton = UnitSpec::new("Skeleton", 1, 1);

    let cards = vec![
        CatalogCard::base(
            "Knight",
            "Knight",
            1,
            UnitSpec::new("Knight", 1, 2).with(
                Trigger::StartOfBattle,
                Effect::AddLaneAura {
                    aura: shield_aura(2),
                    place: LanePlace::Mine,
                },
            ),
        ),
        CatalogCard::base(
            "Captain",
            "Captain",
            2,
            UnitSpec::new("Captain", 1, 4).with(
                Trigger::StartOfBattle,
                Effect::AddTeamAura {
                    aura: armor_aura(),
                    place: TeamPlace::Mine,
                },
            ),
        ),
        CatalogCard::base(
            "Reaper",
            "Reaper",
            2,
            UnitSpec::new("Reaper", 1, 3).with(
                Trigger::StartOfBattle,
                Effect::AddTeamAura {
                    aura: vengeance_aura(),
                    place: TeamPlace::Mine,
                },
            ),
        ),
        CatalogCard::base(
            "Beastmaster",
            "Beastmaster",
            2,
            UnitSpec::new("Beastmaster", 1, 2)
                .with(
                    Trigger::StartOfRound,
                    Effect::Summon {
                        unit: Box::new(wolf),
                        inherit: Inherit::No,
                        at: SummonAt::MyLane,
                    },
                )
                .rounds(1, 3),
        ),
        CatalogCard::base(
            "Dragon Egg",
            "Dragon Egg",
            1,
            UnitSpec::new("Dragon Egg", 0, 2).with(
                Trigger::OnDeath,
                Effect::Summon {
                    unit: Box::new(dragon),
                    inherit: Inherit::No,
                    at: SummonAt::MyLane,
                },
            ),
        ),
        CatalogCard::base(
            "Necromancer",
            "Necromancer",
            2,
            UnitSpec::new("Necromancer", 2, 3)
                .with(
                    Trigger::AllyDeath,
                    Effect::Summon {
                        unit: Box::new(skeleton.clone()),
                        inherit: Inherit::No,
                        at: SummonAt::SubjectLane,
                    },
                )
                .once_per_round(),
        ),
        CatalogCard::base(
            "Mimic",
            "Mimic",
            2,
            UnitSpec::new("Mimic", 2, 3).with(
                Trigger::StartOfBattle,
                Effect::CopyIdea {
                    from: Target::Opposite,
                    mode: CopyMode::ReplacePrinted,
                },
            ),
        ),
        CatalogCard::base(
            "Apprentice",
            "Apprentice",
            2,
            UnitSpec::new("Apprentice", 2, 4).with(
                Trigger::AllyDeath,
                Effect::CopyIdea {
                    from: Target::Subject,
                    mode: CopyMode::ReplacePrinted,
                },
            ),
        ),
        CatalogCard::base(
            "Dual Wielder",
            "Dual Wielder",
            1,
            UnitSpec::new("Dual Wielder", 2, 2).strikes(2),
        ),
        CatalogCard::base(
            "Archer",
            "Archer",
            1,
            UnitSpec::new("Archer", 2, 2).with(
                Trigger::StartOfBattle,
                Effect::Damage {
                    to: Target::Opposite,
                    amount: 1,
                },
            ),
        ),
        CatalogCard::fusion(
            "Lich",
            "Lich",
            3,
            UnitSpec::new("Lich", 2, 3)
                .with(
                    Trigger::EnemyDeath,
                    Effect::Summon {
                        unit: Box::new(skeleton),
                        inherit: Inherit::Printed,
                        at: SummonAt::MyLane,
                    },
                )
                .once_per_round(),
        ),
        CatalogCard::fusion(
            "Pack Leader",
            "Pack Leader",
            3,
            UnitSpec::new("Pack Leader", 1, 3)
                .with(
                    Trigger::StartOfRound,
                    Effect::Summon {
                        unit: Box::new(wolf_double),
                        inherit: Inherit::No,
                        at: SummonAt::MyLane,
                    },
                )
                .rounds(1, 3),
        ),
        CatalogCard::fusion(
            "Vanguard Bow",
            "Vanguard Bow",
            2,
            UnitSpec::new("Vanguard Bow", 3, 4)
                .with(
                    Trigger::StartOfBattle,
                    Effect::AddLaneAura {
                        aura: shield_aura(2),
                        place: LanePlace::Mine,
                    },
                )
                .with(
                    Trigger::StartOfBattle,
                    Effect::Damage {
                        to: Target::Opposite,
                        amount: 2,
                    },
                ),
        ),
    ];

    let fusions = vec![
        FusionRecipe::new("Knight", "Archer", "Vanguard Bow"),
        FusionRecipe::new("Beastmaster", "Dual Wielder", "Pack Leader"),
        FusionRecipe::new("Mimic", "Necromancer", "Lich"),
    ];

    CardCatalog::new(cards, fusions)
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
/// Matches `pure_mode::daily_champion` ("Archon Mira") whenever Foundation cards exist in `catalog`,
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
            &[("Knight", true), ("Pack Leader", false)],
            &[("Captain", true)],
            &[("Necromancer", false), ("Lich", false)],
            &[("Archer", true)],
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
                &[("Knight", false)],
                &[("Dragon Egg", false)],
                &[],
                &[("Dual Wielder", false)],
                &[],
            ],
        )),
        (2, _) => Some((
            "Spearhead Lyn",
            [
                &[("Knight", false), ("Archer", false)],
                &[],
                &[("Archer", false)],
                &[],
                &[],
            ],
        )),
        (3, 0) => Some((
            "Warden Talia",
            [
                &[("Knight", false), ("Dual Wielder", false)],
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
                &[("Dragon Egg", false)],
                &[],
            ],
        )),
        (4, _) => Some((
            "Houndmaster",
            [
                &[("Dragon Egg", false), ("Beastmaster", false)],
                &[],
                &[("Archer", false)],
                &[("Knight", false)],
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
                &[("Captain", false)],
                &[("Dragon Egg", false)],
                &[],
            ],
        )),
        (7, _) => Some((
            "Dusk Legion",
            [
                &[("Knight", false), ("Captain", false)],
                &[("Reaper", false)],
                &[("Necromancer", false)],
                &[("Dual Wielder", true)],
                &[],
            ],
        )),
        (8, _) => Some((
            "Alpha Caller",
            [
                &[("Dragon Egg", false), ("Beastmaster", true)],
                &[("Vanguard Bow", false)],
                &[("Captain", false)],
                &[("Apprentice", false)],
                &[],
            ],
        )),
        (9, _) => Some((
            "Iron Reliquary",
            [
                &[("Knight", true), ("Pack Leader", false)],
                &[("Captain", false)],
                &[("Necromancer", false)],
                &[("Archer", true)],
                &[("Dragon Egg", false)],
            ],
        )),
        (10, _) => Some((
            "Pale Choir",
            [
                &[("Knight", true), ("Vanguard Bow", false)],
                &[("Reaper", true)],
                &[("Necromancer", false), ("Lich", false)],
                &[("Dual Wielder", true)],
                &[],
            ],
        )),
        _ => Some((
            "Gatekeeper Sol",
            [
                &[("Knight", true), ("Pack Leader", false)],
                &[("Captain", true)],
                &[("Necromancer", false), ("Lich", false)],
                &[("Archer", true)],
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

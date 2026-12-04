//! Pure Mode tabletop helpers: locked 24h Daily Champion, blind R1–R11 ghosts,
//! Top-3 Contenders standings, pitch modal state, and starter-card presentation helpers
//! (all run economy, shop, Awaken, Fusion, and Discover rules live in `src/run.rs`).

use crate::{
    async_pvp::{ContenderRecord, ContendersResponse, PlayerBoardSnapshot, TransportMode},
    battle::{self, StackedTeam, UnitSpec},
    cards::{CardDef, Tier, starter_cards},
    layout::LANES,
    run::CardCatalog,
};

pub use crate::cards::CURATED_FUSIONS;
pub use crate::run::{
    BUY_COST, MAX_HAND, MAX_ROUNDS, SELL_VALUE, SHOP_SLOTS, STARTING_RUN_LIVES,
    next_shop_tier_unlock, round_gold, tier_budget,
};

pub const STARTING_BATTLE_HP: i32 = battle::STARTING_BATTLE_HP;

pub fn tier_num(tier: Tier) -> u8 {
    tier.num()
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

/// Pure Mode's curated Starter Card Set: 20 base cards (Tiers I–III, 4 per color)
/// plus 10 curated dual-color fusions (Tiers II–IV, all 10 dual-color pairs).
pub fn pure_card_defs() -> Vec<CardDef> {
    starter_cards()
}

/// Converts a card def into an engine `UnitSpec` using its handcrafted Awoken upgrade when Awoken.
pub fn unit_spec_for(def: &CardDef, awoken: bool) -> UnitSpec {
    let mut spec = def.unit_spec_awoken(awoken);
    if awoken {
        spec.name = format!("★ {}", spec.name);
    }
    spec
}

// ---------------------------------------------------------------------------
// Curated Seed Fusion Graph (re-exported from `src/cards.rs`)
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Undiscovered-pair Pitch UI prompt
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchPrompt {
    pub parent_a: String,
    pub parent_b: String,
    pub pitched: bool,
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
/// Budget = 12★ (`1+3 + 3 + 1+4 = 12★`). Leaves Lane 5 open as a readable counter angle.
pub fn daily_champion(defs: &[CardDef]) -> GhostBoard {
    GhostBoard {
        name: "Archon Mira".into(),
        subtitle: "Today's Champion · Locked 24h · Round 12 Crown Fight".into(),
        round: MAX_ROUNDS,
        lanes: [
            // Bottom -> Top: Awoken Squire (1★) buffing Pack Leader (3★)
            vec![gu(defs, "Squire", true), gu(defs, "Pack Leader", false)],
            // Runeguard (3★) — Gold/Cobalt Armor + Hex fusion
            vec![gu(defs, "Runeguard", false)],
            // Bottom -> Top: Awoken Hexer (1★) tucked below Soulwarden (4★)
            vec![gu(defs, "Hexer", true), gu(defs, "Soulwarden", false)],
            // Open lane — inspectable counter opportunity!
            vec![],
            // Open lane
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
                vec![("Squire", false), ("Dual Wielder", false)],
                vec![],
                vec![("Hexer", false)],
                vec![],
                vec![],
            ],
        ),
        3 => (
            "Ghost · Warden Talia",
            [
                vec![("Druid", false), ("Dual Wielder", false)],
                vec![],
                vec![("Captain", false)],
                vec![],
                vec![],
            ],
        ),
        4 => (
            "Ghost · Houndmaster",
            [
                vec![("Cultist", false), ("Dragon Egg", false)],
                vec![("Beastmaster", false)],
                vec![("Archer", false)],
                vec![],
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
                vec![("Bannerman", false)],
                vec![("Druid", false)],
                vec![],
            ],
        ),
        7 => (
            "Ghost · Dusk Legion",
            [
                vec![("Squire", false), ("Paladin", false)],
                vec![("Reaper", false)],
                vec![("Hexer", false)],
                vec![("Dual Wielder", true)],
                vec![],
            ],
        ),
        8 => (
            "Ghost · Alpha Caller",
            [
                vec![("Cultist", false), ("Beastmaster", true)],
                vec![("Vanguard", false)],
                vec![("Squire", false)],
                vec![("Treant", false)],
                vec![],
            ],
        ),
        9 => (
            "Ghost · Iron Reliquary",
            [
                vec![("Knight", true), ("Pack Leader", false)],
                vec![("Thornblade", false)],
                vec![("Enchanter", false)],
                vec![("Archer", true)],
                vec![],
            ],
        ),
        10 => (
            "Ghost · Pale Choir",
            [
                vec![("Knight", true), ("Vanguard", false)],
                vec![("Vampire", false)],
                vec![("Cultist", false), ("Lich", false)],
                vec![("Dual Wielder", true)],
                vec![],
            ],
        ),
        _ => (
            "Ghost · Gatekeeper Sol",
            [
                vec![("Squire", true), ("Battle Mage", false)],
                vec![("Runeguard", false)],
                vec![("Doombringer", false)],
                vec![("Hexer", true)],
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

/// Converts an Async PvP [`PlayerBoardSnapshot`] (from `AsyncArenaClient`) into a tabletop
/// [`GhostBoard`] mapped against `defs`.
pub fn ghost_board_from_snapshot(
    defs: &[CardDef],
    snapshot: &PlayerBoardSnapshot,
    name: impl Into<String>,
    subtitle: impl Into<String>,
) -> GhostBoard {
    let lanes = std::array::from_fn(|l| {
        snapshot.lanes[l]
            .iter()
            .map(|c| gu(defs, &c.card_id, c.awoken))
            .collect()
    });
    GhostBoard {
        name: name.into(),
        subtitle: subtitle.into(),
        round: snapshot.round,
        lanes,
    }
}

pub fn transport_badge(mode: TransportMode) -> &'static str {
    match mode {
        TransportMode::Online => "Online PvP",
        TransportMode::OfflineFallback => "Offline Fallback",
        TransportMode::OfflineOnly => "Offline Local",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContenderEntry {
    pub rank: usize,
    pub name: String,
    pub summary: String,
    pub score: String,
    pub is_you: bool,
    pub board: Option<PlayerBoardSnapshot>,
}

/// Compact front-card + stack-depth summary for a Contender row (fits cleanly in one line).
fn compact_board_summary(snap: &PlayerBoardSnapshot, catalog: &CardCatalog) -> String {
    let mut parts = Vec::new();
    for (lane_idx, stack) in snap.lanes.iter().enumerate() {
        let Some(front) = stack.last() else {
            continue;
        };
        let label = catalog
            .card(&front.card_id)
            .map_or(front.card_id.as_str(), |def| def.name.as_str());
        let star = if front.awoken { "★" } else { "" };
        if stack.len() > 1 {
            parts.push(format!("L{}: {star}{label} (+{})", lane_idx + 1, stack.len() - 1));
        } else {
            parts.push(format!("L{}: {star}{label}", lane_idx + 1));
        }
    }
    parts.join(" · ")
}

/// Converts a live [`ContendersResponse`] from [`crate::async_pvp::AsyncArenaClient`] into 3 rows
/// for the Top-3 Contenders modal (respecting the visibility gate before Today's Champion falls).
pub fn contenders_from_response(
    resp: &ContendersResponse,
    catalog: &CardCatalog,
    champion_tag: &str,
    your_contender_id: Option<&str>,
) -> Vec<ContenderEntry> {
    if !resp.champion_beaten_today {
        return vec![
            ContenderEntry {
                rank: 1,
                name: format!("{champion_tag} (Today's Champion)"),
                summary: "Inspectable from Round 1 · Beat on R12 to unlock live Top 3".into(),
                score: "Locked 24h".into(),
                is_you: false,
                board: None,
            },
            ContenderEntry {
                rank: 2,
                name: "Contender Slot #2 (Hidden)".into(),
                summary: "Revealed once Today's Champion falls".into(),
                score: "—".into(),
                is_you: false,
                board: None,
            },
            ContenderEntry {
                rank: 3,
                name: "Contender Slot #3 (Hidden)".into(),
                summary: "Revealed once Today's Champion falls".into(),
                score: "—".into(),
                is_you: false,
                board: None,
            },
        ];
    }

    let mut rows: Vec<ContenderEntry> = resp
        .top3
        .iter()
        .take(3)
        .map(|c: &ContenderRecord| {
            let is_you = your_contender_id.is_some_and(|id| id == c.contender_id);
            let name = if is_you {
                if c.player_tag.eq_ignore_ascii_case("you") {
                    "You".to_string()
                } else {
                    format!("{} (You)", c.player_tag)
                }
            } else {
                c.player_tag.clone()
            };
            let score = if c.matches_played > 0 {
                let pct = c.win_rate_bps / 100;
                format!(
                    "{pct}% · {}-{}-{} ({}★)",
                    c.wins, c.losses, c.draws, c.board.tier_budget_sum
                )
            } else {
                format!("Crown Cleared · {}★", c.board.tier_budget_sum)
            };
            ContenderEntry {
                rank: c.rank,
                name,
                summary: compact_board_summary(&c.board, catalog),
                score,
                is_you,
                board: Some(c.board.clone()),
            }
        })
        .collect();

    while rows.len() < 3 {
        let rank = rows.len() + 1;
        rows.push(ContenderEntry {
            rank,
            name: format!("Open Contender Slot #{rank}"),
            summary: "Beat Today's Champion with another build to enter the pool".into(),
            score: "—".into(),
            is_you: false,
            board: None,
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::starter_run_catalog;
    use crate::run::{FusionOutcome, RunState, unlocked_shop_tier};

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
        let cat = starter_run_catalog();
        let mut run = RunState::new(cat, 42);
        assert_eq!(run.round(), 1);
        assert_eq!(run.gold(), 4);
        assert_eq!(run.tier_budget(), 2);
        assert_eq!(run.shop().len(), SHOP_SLOTS);
        for offer in run.shop() {
            let card = run.catalog().card(&offer.card_id).unwrap();
            assert!(!card.is_fusion);
            assert_eq!(card.tier, 1);
        }

        // Freeze preserves shop across round advance.
        let frozen_ids: Vec<String> = run.shop().iter().map(|s| s.card_id.clone()).collect();
        assert!(run.toggle_freeze_shop().unwrap());
        assert!(run.is_shop_frozen());
        let empty: StackedTeam = Default::default();
        run.fight_round(&empty).unwrap();
        assert_eq!(run.advance_round().unwrap(), 2);
        assert_eq!(run.gold(), 5);
        assert_eq!(run.tier_budget(), 3);
        assert!(!run.is_shop_frozen());
        let after_ids: Vec<String> = run.shop().iter().map(|s| s.card_id.clone()).collect();
        assert_eq!(after_ids, frozen_ids);

        // Round 3 unlocks Tier II in the shop.
        run.jump_to_round(3);
        assert_eq!(run.unlocked_shop_tier(), 2);
        let pool_r3 = run.catalog().shop_pool(3);
        assert!(pool_r3.iter().all(|c| !c.is_fusion));
        assert!(pool_r3.iter().any(|c| c.tier == 2));
    }

    #[test]
    fn curated_fusions_follow_max_plus_one_and_partner_hints() {
        let cat = starter_run_catalog();
        for r in CURATED_FUSIONS {
            let a = cat.card(r.parent_a).unwrap();
            let b = cat.card(r.parent_b).unwrap();
            let res = cat.card(r.result).unwrap();
            assert_eq!(crate::run::fusion_tier(a.tier, b.tier), r.result_tier);
            assert_eq!(res.tier, r.result_tier);
            assert!(res.is_fusion);
            assert!(cat.lookup_fusion(r.parent_a, r.parent_b).is_some());
            assert!(cat.lookup_fusion(r.parent_b, r.parent_a).is_some());
        }
        assert!(cat.lookup_fusion("Knight", "Dragon Egg").is_none());
        assert_eq!(fusion_partners_for("Knight"), vec![("Archer", "Vanguard")]);

        // Tier IV fusion grants 3 Tier III base cards + 2g bonus!
        let mut run = RunState::new(cat, 99);
        let a = run.grant_card("Paladin", true).unwrap().instance_id;
        let b = run.grant_card("Vampire", true).unwrap().instance_id;
        let gold_before = run.gold();
        match run.fuse(a, b).unwrap() {
            FusionOutcome::Fused {
                card_id,
                result_tier,
                discover,
                ..
            } => {
                assert_eq!(card_id, "Soulwarden");
                assert_eq!(result_tier, 4);
                assert_eq!(discover.rolled_tier, 3);
                assert_eq!(discover.bonus_gold, 2);
            }
            other => panic!("expected Soulwarden fusion, got {other:?}"),
        }
        run.pick_discover(0).unwrap();
        assert_eq!(run.gold(), gold_before + 2);
    }

    #[test]
    fn awoken_uses_handcrafted_upgrades_and_keeps_base_tier_cost() {
        let defs = pure_card_defs();
        let knight = defs.iter().find(|d| d.name == "Knight").unwrap();
        let normal = unit_spec_for(knight, false);
        let awoken = unit_spec_for(knight, true);
        assert_eq!((normal.pwr, normal.hp), (1, 2));
        assert_eq!((awoken.pwr, awoken.hp), (2, 4));
        assert_eq!(tier_cost(knight.tier), 1);

        let dw = defs.iter().find(|d| d.name == "Dual Wielder").unwrap();
        let aw_dw = unit_spec_for(dw, true);
        assert_eq!((aw_dw.pwr, aw_dw.hp, aw_dw.strikes), (1, 4, 3));
        assert_eq!(tier_cost(dw.tier), 1);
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
        let cat = starter_run_catalog();
        let mut run = RunState::new(cat, 777);
        run.grant_card("Knight", false).unwrap();
        run.grant_card("Knight", false).unwrap();
        let out = run.grant_card("Knight", false).unwrap();
        let aw = out.awakened.expect("3 copies awaken");
        assert_eq!(aw.discover.rolled_tier, 2);
        assert_eq!(aw.discover.choices.len(), 3);
        assert_ne!(aw.discover.choices[0], aw.discover.choices[1]);
        assert_ne!(aw.discover.choices[1], aw.discover.choices[2]);
        assert_ne!(aw.discover.choices[0], aw.discover.choices[2]);
        for id in &aw.discover.choices {
            let c = run.catalog().card(id).unwrap();
            assert!(!c.is_fusion);
            assert_eq!(c.tier, 2);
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

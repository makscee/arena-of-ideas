use arena_of_ideas::{
    campaign::{LENGTHS, campaign, champion, family, opponent},
    grid_cards::{CardLintConfig, GridCatalog, GridTier, lint_catalog},
    grid_combat::{BattleOutcome, GridBoardInput, GridSlotInput, simulate},
    grid_run::{OwnedSlot, RunStatus},
};
use std::collections::BTreeSet;

#[test]
fn rotations_ignore_shop_actions_and_cover_all_families() {
    for seed in 1..=100 {
        let mut r = campaign(seed, 12);
        let c = champion(&r);
        let ids: Vec<_> = (1..=11).map(|round| family(seed, round)).collect();
        assert_eq!(ids[..6].iter().collect::<BTreeSet<_>>().len(), 6);
        assert!(ids.windows(2).all(|p| p[0] != p[1]));
        r.reroll_shop().unwrap();
        for j in 1..=12 {
            r.round = j;
            let mut other = campaign(seed, 12);
            other.round = j;
            let a = opponent(&r, &c);
            assert_eq!(a.board, opponent(&other, &c).board);
            assert_eq!(a.is_champion, j == 12);
            assert_eq!(
                a.board.iter().flatten().count(),
                [2, 3, 6, 7, 7, 8, 8, 9, 9, 9, 9, 9][j as usize - 1]
            );
            if j < 12 {
                assert!(
                    a.board.iter().flatten().all(|card| r
                        .catalog
                        .card(&card.card_id)
                        .unwrap()
                        .tier
                        <= r.max_tier())
                );
            }
        }
    }
}

#[test]
fn campaign_unlocks_two_distinct_final_tier_choices_and_settles_only_at_end() {
    for n in LENGTHS {
        for seed in 1..=40 {
            let mut r = campaign(seed, n);
            let c = champion(&r);
            for j in 1..=n {
                assert_eq!(r.round, j);
                assert_eq!(opponent(&r, &c).is_champion, j == n);
                let ids = r
                    .shop
                    .iter()
                    .flatten()
                    .filter(|o| r.catalog.card(&o.card_id).unwrap().tier == GridTier::IV)
                    .map(|o| &o.card_id)
                    .collect::<BTreeSet<_>>();
                if j < 7 {
                    assert!(ids.is_empty());
                } else if j == 7 {
                    assert!(ids.len() >= 2)
                } else {
                    assert!(!ids.is_empty())
                }
                r.check_bag_conservation().unwrap();
                r.finish_battle_to_next_shop(BattleOutcome::YouWin);
                assert_eq!(r.status == RunStatus::ChampionVictory, j == n);
            }
        }
    }
}

#[test]
fn replacing_a_card_is_atomic_even_when_short_on_gold() {
    let mut r = campaign(197, 10);
    let at = OwnedSlot::Grid(0);
    r.buy_to_slot(0, at).unwrap();
    let old = r.grid.clone();
    let shop = r.shop.clone();
    let bag = r.bag.clone();
    r.gold = 0;
    assert!(r.buy_or_replace(1, at).is_err());
    assert_eq!(r.grid, old);
    assert_eq!(r.gold, 0);
    assert_eq!(r.shop, shop);
    assert_eq!(r.bag, bag);
    r.gold = 1;
    r.buy_or_replace(1, at).unwrap();
    assert_eq!(r.gold, 0);
    assert_ne!(old, r.grid);
    r.check_bag_conservation().unwrap();
}

#[test]
fn all_campaign_cards_fit_and_pass_static_limits() {
    let c = GridCatalog::campaign();
    let reports = lint_catalog(&c, &CardLintConfig::from_repo_assets().unwrap())
        .unwrap_or_else(|e| panic!("{}", e.join("\n")));
    assert_eq!(reports.len(), 33);
}

#[test]
fn capstones_have_live_base_and_golden_effects() {
    let c = GridCatalog::campaign();
    let empty: GridBoardInput = Default::default();
    for card in c.shop_cards().iter().filter(|d| d.tier == GridTier::IV) {
        let mut b = empty.clone();
        b[4] = Some(GridSlotInput::base(&card.id));
        let base = simulate(&c, &b, &empty);
        b[4] = Some(GridSlotInput::golden(&card.id));
        let gold = simulate(&c, &b, &empty);
        assert_ne!(base.final_vitals, gold.final_vitals, "{}", card.id);
        let mirror = simulate(&c, &empty, &b);
        assert_eq!(mirror.final_vitals[1], gold.final_vitals[0]);
        assert_eq!(mirror.final_vitals[0], gold.final_vitals[1]);
    }
}

#[test]
fn tier_iv_triggers_with_real_targets() {
    use arena_of_ideas::grid_combat::ResolvedEventKind::*;
    let c = GridCatalog::campaign();
    for golden in [false, true] {
        let cap = |id: &str| {
            Some(if golden {
                GridSlotInput::golden(id)
            } else {
                GridSlotInput::base(id)
            })
        };
        let mut b: GridBoardInput = Default::default();
        let mut foe: GridBoardInput = Default::default();
        b[1] = Some(GridSlotInput::base("pyromancer"));
        b[3] = Some(GridSlotInput::base("vampire"));
        b[4] = cap("time_spiral");
        let t = simulate(&c, &b, &foe);
        assert_eq!(
            t.frames
                .iter()
                .flat_map(|f| &f.events)
                .filter(|e| matches!(
                    e.kind,
                    CardFlippedFaceDown {
                        unsealed_instead: false
                    }
                ))
                .count(),
            2
        );
        assert_eq!(
            t.frames
                .iter()
                .flat_map(|f| &f.events)
                .filter(|e| e.source.card_id.as_deref() == Some("pyromancer")
                    && matches!(e.kind, DamageDealt { .. }))
                .count(),
            2
        );
        b = Default::default();
        b[0] = Some(GridSlotInput::base("blood_altar"));
        b[3] = Some(GridSlotInput::base("pyromancer"));
        b[4] = cap("death_choir");
        let t = simulate(&c, &b, &foe);
        assert!(
            t.frames
                .iter()
                .flat_map(|f| &f.events)
                .any(|e| matches!(&e.kind,CardResurrected{card_id,..} if card_id=="pyromancer"))
        );
        assert!(
            t.frames
                .iter()
                .flat_map(|f| &f.events)
                .any(|e| matches!(e.kind, TokenSummoned { warded: true, .. }))
        );
        b = Default::default();
        b[0] = Some(GridSlotInput::base("sun_idol"));
        b[1] = cap("eternal_spring");
        foe[0] = Some(GridSlotInput::base("venom_vial"));
        let t = simulate(&c, &b, &foe);
        assert!(t.frames.iter().flat_map(|f| &f.events).any(|e| matches!(
            e.kind,
            PoisonApplied {
                effective: 2,
                transferred: true,
                ..
            }
        )));
        assert!(
            t.frames
                .iter()
                .flat_map(|f| &f.events)
                .any(|e| matches!(e.kind, PoisonCleansed { effective: 3, .. }))
        );
        b[0] = cap("ragnarok");
        b[1] = Some(GridSlotInput::base("pyromancer"));
        let t = simulate(&c, &b, &foe);
        assert!(
            t.frames
                .iter()
                .flat_map(|f| &f.events)
                .any(|e| matches!(e.kind, EchoQueued { .. }))
        );
        b[0] = cap("guardian_angel");
        let t = simulate(&c, &b, &foe);
        assert!(t.frames.iter().flat_map(|f| &f.events).any(|e| matches!(
            e.kind,
            WardGranted {
                already_warded: false
            }
        )));
    }
}

use super::*;
use arena_core::constellation::Direction::*;
use arena_core::constellation::graph::Fusion;

fn reload(h: &Host) -> Host {
    let other = Host::open(h.seed, &h.checkpoint);
    assert!(!other.failed);
    assert_eq!(h.run, other.run);
    other
}

#[test]
fn rejected_checkpoint_has_no_replacement() {
    let h = Host::open(372, "{bad");
    assert!(h.failed);
    assert!(h.checkpoint.is_empty());
    let mut h = Host::open(372, "");
    h.run.set_language("ru");
    h.edit(Edit::Buy(0));
    assert_eq!(reload(&h).run.language(), "ru");
}

#[test]
fn ordinary_house_and_reserve_paths() {
    for (seed, until, expected) in [
        (1, 5, vec![]),
        (
            2,
            7,
            vec![
                ("Morbid", "Witches"),
                ("Trickster", "Meta"),
                ("Detective", "Assassins"),
            ],
        ),
        (5, 5, vec![("Cursed", "Warlocks"), ("Hypnotist", "Witches")]),
        (6, 5, vec![("Digger", "Assassins"), ("Balista", "Mages")]),
    ] {
        let mut h = Host::open(seed, "");
        for floor in 1..=until {
            let shop = h.run.shop();
            assert_eq!(shop.floor, floor);
            let unlocked = roster::POOL
                .iter()
                .filter(|e| roster::FLOORS[e.tier as usize - 1] <= floor)
                .count();
            assert_eq!(unlocked, [10, 10, 18, 18, 26, 26, 32][floor as usize - 1]);
            for i in 0..shop.offers.len() {
                let shop = h.run.shop();
                let a = shop.purchase(i).unwrap();
                if a.price > shop.gold {
                    continue;
                }
                let o = shop.offers[i].as_ref().unwrap();
                assert!(roster::FLOORS[o.tier as usize - 1] <= floor);
                let hero = o.unit.body.hero.clone();
                let before = market::preview(shop, i);
                h.edit(Edit::Buy(i));
                let u = h
                    .run
                    .shop()
                    .team
                    .iter()
                    .find(|u| u.donor(&hero).is_some())
                    .unwrap();
                assert_eq!(u.body, before.unit.body);
                if a.target.is_some() {
                    assert_eq!(u, &before.unit);
                }
            }
            if floor == until {
                break;
            }
            h.apply(Action::Fight(Fight::Climb));
            h.exit_battle();
        }
        let len = h.run.shop().team.len();
        if seed == 1 {
            assert_eq!(len, 7);
        }
        for (hero, house) in expected {
            let from = h
                .run
                .shop()
                .team
                .iter()
                .position(|u| u.body.hero == hero)
                .unwrap();
            let unit = h.run.shop().team[from].clone();
            let to = if from == 0 { len - 1 } else { 0 };
            h.edit(Edit::Reorder { from, to });
            h = reload(&h);
            assert_eq!(unit, h.run.shop().team[to]);
            let current = entry(&unit.body.hero);
            assert_eq!(current.house(), house);
            assert_eq!(
                current.tint(),
                roster::ability_house(&unit.graph.nodes[1].key)
                    .unwrap()
                    .srgb
            );
        }
        if seed == 1 {
            let reserve = h.run.shop().reserve()[0].clone();
            h.edit(Edit::Reorder { from: 5, to: 0 });
            h = reload(&h);
            assert_eq!(h.run.shop().active()[0], reserve);
            let field = h.run.shop().active().to_vec();
            h.apply(Action::Fight(Fight::Climb));
            assert_eq!(reload(&h).run.last().unwrap().teams()[0], field);
        }
    }
}

#[test]
fn passer_third_copy_upgrades_digger_without_replacing_the_body() {
    let mut digger = entry("Digger").unit(4);
    let mut passer = entry("Passer").unit(7);
    for _ in 0..2 {
        digger.stack("Digger").unwrap();
    }
    passer.stack("Passer").unwrap();
    let mut draft = Fusion::new(&digger, &passer).unwrap();
    draft
        .place(passer.donors[0].node, digger.donors[0].node, Up)
        .unwrap();
    let mut unit = draft.confirm().unwrap();
    assert!(!unit.triple_ready());
    let mut shop = Host::open(372, "").run.shop().clone();
    shop.team.push(unit.clone());
    shop.offers[0].as_mut().unwrap().unit = entry("Passer").unit(1);
    let projection = market::preview(&shop, 0);
    assert_eq!(projection.change, "Missile 2 → 3 · Fuse");
    unit.stack("Passer").unwrap();
    assert!(unit.triple_ready());
    assert_eq!(projection.unit, unit);
    assert_eq!(unit.body, digger.body);
    assert_eq!(entry(&unit.body.hero).house(), "Assassins");
    assert_eq!(unit.graph.nodes[2].amount, 3);
}

#[test]
fn exact_copy_readers() {
    for (hero, word) in [("Deceptor", "power"), ("Trickster", "neighbour")] {
        let mut unit = entry(hero).unit(1);
        for amount in 1..=3 {
            let effect = crate::rules::effect_sentence(entry(hero).ability, amount);
            let lines = crate::read::describe_lines_with_effects(&unit.graph, false);
            assert!(effect.contains(word));
            assert!(lines.iter().any(|line| line.text.contains(&effect)));
            unit.stack(hero).unwrap();
        }
    }
}

#[test]
fn paused_fight_settles_once_and_history_preserves_the_shop() {
    let mut h = Host::open(372, "");
    h.edit(Edit::Buy(0));
    h.apply(Action::Fight(Fight::Climb));
    h.exit_battle();
    for slot in [0, 1] {
        h.edit(Edit::Buy(slot));
    }
    h.apply(Action::Fight(Fight::Climb));
    h.checkpoint_battle(1, 1.25, true);
    h.checkpoint_battle(1, 1.5, false);
    let mut h = reload(&reload(&h));
    assert!(h.viewing);
    assert_eq!(h.playhead, Some((1, 1.5)));
    h.exit_battle();
    assert_eq!(h.run.shop().floor, 3);
    h.edit(Edit::Buy(2));
    let before = h.checkpoint.clone();
    h.viewing = true;
    h.checkpoint_battle(3, 4., false);
    let mut h = reload(&reload(&h));
    assert!(h.viewing);
    assert_eq!(h.playhead.unwrap().1, 4.);
    h.exit_battle();
    assert_eq!(h.checkpoint, before);
    assert!(!reload(&h).viewing);
    for value in ["-1", "inf", "NaN", ""] {
        let invalid = Host::open(372, &format!("watch:{value}:{before}"));
        assert!(invalid.failed && invalid.checkpoint.is_empty());
    }
    let fresh = Host::open(372, "");
    assert!(Host::open(372, &format!("watch:1:{}", fresh.checkpoint)).failed);
}

#[test]
fn shield_walk_reloads_in_both_seats_with_remapped_opponents() {
    use arena_core::constellation::{ReplayId, run::Record, showcase};
    let pool = roster::pool().unwrap();
    let mut teams = showcase::prepared(false).2;
    let mut traces = Vec::new();
    for side in [0, 1] {
        let rec = Record::play(&pool, 7, Fight::Climb, ReplayId(177), 177, teams.clone()).unwrap();
        assert_eq!(rec.report().winner, Some(side));
        let copy = Record::load(&pool, &rec.save()).unwrap();
        let hero = |id| {
            rec.teams()
                .iter()
                .flatten()
                .find(|u| u.graph.owner == id)
                .unwrap()
                .body
                .hero
                .clone()
        };
        let mut trace = Vec::new();
        assert_eq!(rec.report().frames.len(), 6);
        for i in (0..6).rev() {
            assert_eq!(rec.at(i), copy.at(i));
            let (beat, _) = rec.at(i).unwrap();
            let mut hp = beat
                .hp
                .iter()
                .map(|&(id, left)| (hero(id), left))
                .collect::<Vec<_>>();
            hp.sort();
            let hits = beat
                .waves
                .iter()
                .flatten()
                .filter(|e| e.hp_delta != 0)
                .map(|e| (hero(e.source), hero(e.target), e.hp_delta))
                .collect::<Vec<_>>();
            trace.push((hp, hits));
        }
        traces.push(trace);
        teams.swap(0, 1);
    }
    assert_eq!(traces[0], traces[1]);
}

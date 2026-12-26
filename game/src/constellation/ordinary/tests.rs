use super::*;
use arena_core::constellation::Direction::*;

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

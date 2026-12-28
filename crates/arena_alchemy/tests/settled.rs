//! What Maks settled. If a change breaks one of these, the change is wrong, not the test.
//! A new decision by Maks changes the test, `alchemy/GAME.md` and the date in it together.
use arena_alchemy::*;

#[test]
fn the_shop_prices_lives_and_tiers() {
    let c = Content::default();
    assert_eq!(c.income(1), 4, "floor 1 pays for one hero");
    for floor in 2..=c.floors {
        assert!((6..=7).contains(&c.income(floor)), "6 or 7 gold on {floor}");
    }
    assert_eq!((c.cost, c.stack, c.reroll), (3, 2, 1));
    assert_eq!(c.tiers, [1, 3, 5, 7]);
    assert_eq!((c.lives, c.life_every, c.floors), (4, 5, 10));
}

#[test]
fn fusing_needs_a_fight_on_both_sides() {
    let c = Content::default();
    let hero = |n: &str, id| make(&c, id, c.hero(n).unwrap());
    let (mut a, mut b) = (hero("Fighter", 1), hero("Keeper", 2));
    assert!(!can_fuse(&c, &a, &b));
    a.battles = 1;
    assert!(!can_fuse(&c, &a, &b) && !can_fuse(&c, &b, &a));
    b.battles = 1;
    assert!(can_fuse(&c, &a, &b));
}

#[test]
fn a_stack_raises_the_level_and_nothing_else() {
    let c = Content::default();
    let a = make(&c, 1, c.hero("Keeper").unwrap());
    let mut b = a.clone();
    b.id = 2;
    b.nodes[0].key = 2;
    let s = stack(&a, &b).unwrap();
    assert_eq!((s.p, s.hp), (a.p, a.hp));
    assert_eq!(s.nodes[0].level, a.nodes[0].level + b.nodes[0].level);
}

#[test]
fn a_trigger_with_a_colour_stays_in_its_house() {
    let c = Content::default();
    let of = |t| c.triggers[&t].colour;
    assert!(of(Trigger::Ashield).is_some() && of(Trigger::Ashield) == of(Trigger::Eshield));
    assert_eq!(of(Trigger::Ashield), Some(c.abilities[&Ability::Shield].colour));
    for h in &c.heroes {
        if let Some(colour) = of(h.trigger) {
            assert_eq!(colour, c.abilities[&h.ability].colour, "{}", h.name);
        }
    }
}

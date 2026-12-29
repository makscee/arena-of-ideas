use super::*;
use Ability::*;
use Side::*;
use Trigger::*;

fn rules() -> Content {
    let c = Content::load_trial(include_str!(
        "../../../../alchemy/first-pool/frozen/weave-90.json"
    ))
    .unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../alchemy/second-playtest/rules.json"
    ))
    .unwrap();
    raw["heroes"] = serde_json::json!(c.heroes);
    Content::load_trial(&raw.to_string()).unwrap()
}

fn unit(id: u32, trigger: Trigger, nodes: &[(Ability, i8, Side, u32)]) -> Unit {
    Unit {
        id,
        trigger,
        hp: 100,
        p: 2,
        battles: 1,
        looks: vec!["test".into(); nodes.len()],
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, &(ability, parent, dir, level))| Node {
                key: id * 10 + i as u32,
                ability,
                parent,
                dir,
                level,
            })
            .collect(),
    }
}

fn play(
    c: &Content,
    team: &[Unit],
    foes: &[Unit],
    seed: u32,
) -> (BTreeMap<&'static str, bool>, Policy) {
    for u in team.iter().chain(foes) {
        u.validate(c).unwrap();
    }
    let f = fight(c, team, foes, seed, Log::Full);
    let mut p = Policy::default();
    let mut flags = events::inspect(c, &f, 1, &mut p);
    flags.extend(observed::inspect(c, &f, &mut p.amounts));
    let n = flags.len();
    let flags: BTreeMap<_, _> = flags.into_iter().collect();
    assert_eq!(flags.len(), n, "duplicate effect key");
    (flags, p)
}

#[test]
fn drain_requires_an_enemy_and_both_direct_children_have_to_work() {
    let c = rules();
    // Right from Strike would put Siphon's Self output back on the trigger.
    let u = unit(
        1,
        Dealt,
        &[
            (Siphon, -1, Up, 2),
            (Vitality, 0, Left, 3),
            (Shot, 0, Up, 2),
        ],
    );
    let front = unit(3, Start, &[(Shield, -1, Up, 1)]);
    let foe = unit(2, Start, &[(Vitality, -1, Up, 8)]);
    let (flags, p) = play(&c, &[front.clone(), u.clone()], &[foe], 0);
    assert!(
        flags["siphon_self_vitality"]
            && flags["siphon_damage_vitality"]
            && flags["siphon_enemy_fork"]
    );
    assert_eq!(p.amounts["siphon_enemy"], 6); // two damage from the first Strike
    let plain = unit(2, Start, &[(Shield, -1, Up, 1)]);
    let (flags, _) = play(&c, &[front, u], std::slice::from_ref(&plain), 0);
    assert!(flags["siphon_fired"]);
    assert!(!flags["siphon_self_vitality"] && !flags["siphon_enemy_fork"]);
    let self_drain = unit(
        1,
        Strike,
        &[
            (Siphon, -1, Up, 2),
            (Vitality, 0, Left, 3),
            (Shot, 0, Right, 2),
        ],
    );
    let ally = unit(3, Start, &[(Vitality, -1, Left, 8)]);
    let (flags, _) = play(&c, &[self_drain, ally], &[plain], 0);
    assert!(flags["siphon_fork"]); // broad historical definition
    assert!(!flags["siphon_self_vitality"] && !flags["siphon_enemy_fork"]);
}

#[test]
fn cleanse_records_each_actual_removal_and_no_spurious_hp() {
    let c = rules();
    let mut medic = unit(1, Strike, &[(Cleanse, -1, Up, 2)]);
    medic.p = 120;
    let foe = unit(
        2,
        Start,
        &[(Plague, -1, Right, 3), (Bomb, 0, Up, 2), (Expose, 1, Up, 4)],
    );
    let (flags, p) = play(&c, &[medic], &[foe], 0);
    assert!(flags["cleanse_multi"] && flags["cleanse_ally"]);
    assert!(!flags["cleanse_siphoned"] && !flags["cleanse_ally_hp"]);
    for key in ["cleanse_plague", "cleanse_bomb", "cleanse_expose"] {
        assert!(flags[key]);
        assert!(p.amounts[key] > 0);
    }
    assert_eq!(p.amounts["cleanse_plague"], 3);
    assert_eq!(p.amounts["cleanse_bomb"], 5);
}

#[test]
fn restoring_siphoned_hp_is_its_own_effect() {
    let c = rules();
    let team = [
        unit(1, Start, &[(Vitality, -1, Up, 8)]),
        unit(2, Ahp, &[(Cleanse, -1, Up, 2)]),
    ];
    let foes = [unit(3, Start, &[(Siphon, -1, Right, 2)])];
    let (flags, p) = (0..16)
        .step_by(2)
        .map(|seed| play(&c, &team, &foes, seed))
        .find(|(flags, _)| flags["eligible_cleanse_siphoned"])
        .unwrap();
    assert!(flags["cleanse_ally_hp"] && flags["cleanse_siphoned"]);
    assert!(!flags["cleanse_multi"] && !flags["cleanse_plague"]);
    assert_eq!(p.amounts["cleanse_siphoned"], 8);
}

#[test]
fn adjacent_break_needs_the_actual_recipient_and_a_positive_conversion() {
    let c = rules();
    let giver = unit(1, Start, &[(Shield, -1, Up, 8)]);
    let listener = |dir| unit(2, Ashield, &[(Break, -1, dir, 1), (Shot, 0, Right, 1)]);
    let foes = [unit(3, Start, &[(Shield, -1, Up, 5)])];
    let (yes, _) = play(&c, &[giver.clone(), listener(Right)], &foes, 0);
    assert!(yes["allied_wake_aligned"]);
    assert!(yes["shield_adjacent_break"] && yes["shield_adjacent_break_damage"]);
    let (no, _) = play(&c, &[giver, listener(Up)], &foes, 0);
    assert!(no["shield_adjacent"]); // the child shot still lands
    assert!(!no["shield_adjacent_break"] && !no["shield_adjacent_break_damage"]);
}

#[test]
fn external_shield_is_distinct_from_feeding_the_enemy() {
    let c = rules();
    let listener = unit(1, Eshield, &[(Break, -1, Up, 1), (Shot, 0, Right, 1)]);
    let foe = unit(2, Start, &[(Shield, -1, Up, 5)]);
    let (flags, _) = play(&c, std::slice::from_ref(&listener), &[foe], 0);
    assert!(flags["enemy_shield_break"] && flags["enemy_shield_break_damage"]);
    assert!(!flags["feed_enemy_shield_break_damage"]);
    let feed = unit(3, Start, &[(Shield, -1, Right, 8)]);
    let (flags, _) = play(
        &c,
        &[listener, feed],
        &[unit(2, Start, &[(Strength, -1, Up, 1)])],
        0,
    );
    assert!(!flags["allied_wake_aligned"]);
    assert!(flags["feed_enemy_shield_break_damage"] && flags["break_enemy_damage"]);
    assert!(!flags["enemy_shield_break"] && !flags["enemy_shield_wake"]);
}

#[test]
fn both_theft_orders_require_actual_changes_on_the_same_enemy() {
    let c = rules();
    let foe = [unit(2, Start, &[(Grow, -1, Up, 20), (Shield, 0, Up, 2)])];
    let chain = |a, b| unit(1, Strike, &[(a, -1, Right, 2), (b, 0, Up, 2)]);
    let (flags, _) = play(&c, &[chain(Rob, Siphon)], &foe, 0);
    assert!(flags["rob_multi"] && flags["rob_hp"] && flags["rob_power"] && flags["rob_shield"]);
    assert!(flags["rob_siphon_enemy_both"]);
    let (flags, _) = play(&c, &[chain(Siphon, Rob)], &foe, 0);
    assert!(flags["siphon_rob_enemy_both"] && !flags["rob_hp"]);
    let (flags, _) = play(
        &c,
        &[chain(Siphon, Rob)],
        &[unit(2, Start, &[(Vitality, -1, Up, 20)])],
        0,
    );
    assert!(flags["siphon_rob"] && !flags["siphon_rob_enemy_both"]);
}

#[test]
fn cleansing_an_allied_bomb_is_a_real_removal_but_not_an_enemy_counter() {
    let c = rules();
    let team = [
        unit(1, Strike, &[(Cleanse, -1, Up, 2)]),
        unit(2, Start, &[(Bomb, -1, Left, 3)]),
    ];
    let (flags, _) = play(&c, &team, &[unit(3, Start, &[(Shield, -1, Up, 1)])], 0);
    assert!(flags["cleanse_bomb"]);
    assert!(!flags["cleanse_enemy_bomb"] && !flags["cleanse_ally_hp"]);
}

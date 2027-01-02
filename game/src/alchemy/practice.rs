//! A practice attempt is a disposable local shop. Never borrow the player's Run,
//! guest transport, random stream, save machinery or actual next opponent.
use arena_alchemy::{
    Ability, Action, Change, Content, EventKind, Log, Node, Offer, Opponent, Origin, Place,
    RulesResult, Run, Side, Tower, Trigger, Unit, fight,
};

fn piece(id: u32, name: &str, p: u32, hp: u32, ability: Ability, level: u32) -> Unit {
    Unit {
        id,
        looks: vec![name.into()],
        p,
        hp,
        battles: 0,
        trigger: Trigger::Start,
        nodes: vec![Node {
            key: id,
            ability,
            level,
            parent: -1,
            dir: Side::Up,
        }],
    }
}

#[derive(Default, Debug, serde::Serialize)]
struct ResultCard {
    passed: bool,
    shield: u32,
    power: u32,
    recipient: String,
    first_hit: String,
}

// The board offers only one edit per puzzle. Reconstruct the selected arrangement
// from that edit, so resetting or backing out never needs to undo a real fight.
fn test_board(c: &Content, lesson: &str, edit: &str) -> RulesResult<ResultCard> {
    use Action::*;
    let mut pearl = piece(1, "Pearl", 1, 8, Ability::Shield, 4);
    let mut flint = piece(2, "Flint", 3, 4, Ability::Strength, 2);
    let mut slate = piece(3, "Slate", 1, 8, Ability::Strength, 1);
    slate.trigger = Trigger::Strike;
    let tower = Tower {
        floors: vec![vec![Opponent {
            team: vec![slate],
            origin: Origin {
                strategy: "practice".into(),
                wins: 0,
                losses: 0,
            },
        }]],
    };
    let mut shop = Run::new(c, &tower, 4);
    shop.offers.clear();
    shop.gold = 0;
    match lesson {
        "Buy" | "Stacking" => {
            if lesson == "Stacking" {
                shop.team.push(pearl.clone());
                pearl.id = 4;
                pearl.nodes[0].key = 4;
                shop.gold = 2;
            } else {
                shop.gold = 3;
            }
            shop.offers.push(Some(Offer {
                unit: pearl,
                frozen: false,
            }));
        }
        "Formation" | "Targeting" => shop.team = vec![flint, pearl],
        "Fusion" | "Chains" => {
            pearl.battles = 1;
            flint.battles = 1;
            shop.team = vec![pearl, flint];
            if lesson == "Chains" {
                shop.act(c, &tower, Fuse { from: 1, into: 0 })?;
                shop.act(c, &tower, Seal)?;
            }
        }
        _ => return Err("unknown challenge".into()),
    }
    let action = match (lesson, edit) {
        (_, "none") => None,
        ("Buy", "buy") => Some(Buy { offer: 0, place: 0 }),
        ("Formation", "swap") => Some(Reorder { from: 1, to: 0 }),
        ("Targeting", "ally") => Some(MoveAbility {
            unit: 1,
            key: 1,
            to: Place::Arrow {
                from: None,
                dir: Side::Left,
            },
        }),
        ("Stacking", "stack") => Some(BuyAndStack { offer: 0, into: 0 }),
        ("Fusion", "pearl") => Some(Fuse { from: 1, into: 0 }),
        ("Fusion", "flint") => Some(Fuse { from: 0, into: 1 }),
        ("Chains", "insert") => Some(MoveAbility {
            unit: 0,
            key: 2,
            to: Place::Before(1),
        }),
        ("Chains", "last") => Some(MoveAbility {
            unit: 0,
            key: 1,
            to: Place::Arrow {
                from: Some(2),
                dir: Side::Up,
            },
        }),
        _ => return Err("unexpected practice move".into()),
    };
    if let Some(action) = action {
        shop.act(c, &tower, action)?;
        if shop.fusion.is_some() {
            shop.act(c, &tower, Seal)?;
        }
    }
    let mut card = ResultCard::default();
    let Some(front) = shop.team.first() else {
        return Ok(card);
    };
    for u in &shop.team {
        u.validate(c)?;
    }
    let battle = fight(c, &shop.team, &shop.opponent.team, 4, Log::Full);
    // Read only the opening effects and the first strike. The rest of the
    // simulated fight, including its winner, has no bearing on the exercise.
    let name = |unit: &str| match unit {
        "A1" => front.looks.join(" + "),
        "A2" if shop.team.len() > 1 => shop.team[1].looks.join(" + "),
        _ => String::new(),
    };
    for event in battle.events {
        match event.kind {
            EventKind::Node { unit, targets, .. } if unit.starts_with('A') => {
                for t in targets {
                    match t.effect {
                        Change::Shield { shield } => {
                            card.shield = shield;
                            card.recipient = name(&t.unit);
                        }
                        Change::Strength { strength } => card.power = strength,
                        _ => {}
                    }
                }
            }
            EventKind::Slam { hits, .. } => {
                if let Some(hit) = hits.iter().find(|h| h.unit.starts_with('A')) {
                    card.first_hit = name(&hit.unit);
                }
                break;
            }
            _ => {}
        }
    }
    card.passed = edit != "none"
        && match lesson {
            "Buy" => front.id == 1 && shop.gold == 0,
            "Formation" => card.first_hit == "Pearl",
            "Targeting" => card.recipient == "Flint" && card.shield == 4,
            "Stacking" => card.shield == 8 && (front.p, front.hp) == (1, 8) && shop.gold == 0,
            "Fusion" => {
                shop.team.len() == 1 && front.nodes.len() == 2 && (front.p, front.hp) == (4, 12)
            }
            "Chains" => card.shield == 6 && card.power == 2,
            _ => false,
        };
    Ok(card)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn practice(lesson: &str, edit: &str) -> Result<String, String> {
    serde_json::to_string(&test_board(super::content::rules(), lesson, edit)?)
        .map_err(|e| e.to_string())
}

#[test]
fn only_the_required_move_passes() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/first-pool/frozen/weave-90.json"
    ))
    .unwrap();
    for (lesson, edit) in [
        ("Buy", "buy"),
        ("Formation", "swap"),
        ("Targeting", "ally"),
        ("Stacking", "stack"),
        ("Fusion", "pearl"),
        ("Fusion", "flint"),
        ("Chains", "insert"),
        ("Chains", "last"),
    ] {
        assert!(!test_board(&c, lesson, "none").unwrap().passed);
        let card = test_board(&c, lesson, edit).unwrap();
        assert!(card.passed, "{lesson} {edit}: {card:?}");
    }
    assert!(test_board(&c, "Targeting", "stack").is_err());
    let before = test_board(&c, "Chains", "none").unwrap();
    assert_eq!((before.shield, before.power), (4, 6));
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn puzzle(id: &str, selection: &str, play: bool) -> Result<String, String> {
    let order: Vec<usize> = serde_json::from_str(selection).map_err(|e| e.to_string())?;
    arena_alchemy::puzzles::board(super::content::rules(), id, &order, play)
}

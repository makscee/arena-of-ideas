//! Find a short witness using legal shop actions. Replay from scratch for the browser.
use arena_alchemy::{Action::*, *};
use serde_json::json;
use std::{fs, path::PathBuf};

fn witness(c: &Content, t: &Tower, seed: u32) -> Option<Vec<Action>> {
    let mut r = Run::new(c, t, seed);
    let mut prefix = vec![
        Buy { offer: 0, place: 0 },
        StartFight,
        Buy { offer: 0, place: 0 },
    ];
    for a in &prefix {
        r.act(c, t, a.clone()).unwrap();
    }
    let merge = Fuse { from: 0, into: 1 };
    assert!(!r.legal_actions(c).contains(&merge));
    assert!(r.clone().act(c, t, merge.clone()).is_err());
    let stack = r
        .legal_actions(c)
        .into_iter()
        .find(|a| matches!(a, BuyAndStack { .. }))?;
    let BuyAndStack { offer, into } = stack else {
        unreachable!()
    };
    let mut expected = r.team.clone();
    expected[into].nodes[0].level += r.offers[offer].as_ref()?.unit.nodes[0].level;
    r.act(c, t, stack.clone()).unwrap();
    assert_eq!(r.team, expected);
    prefix.push(stack);
    for a in [StartFight, merge, SwapTrigger] {
        r.act(c, t, a.clone()).ok()?;
        prefix.push(a);
    }
    for a in r.legal_actions(c) {
        if !matches!(
            a,
            MoveAbility {
                to: Place::Arrow { from: Some(_), .. },
                ..
            }
        ) {
            continue;
        }
        let mut next = r.clone();
        next.act(c, t, a.clone()).unwrap();
        if next.team == r.team {
            continue;
        }
        let view = next.team[0].view(c);
        if view
            .nodes
            .iter()
            .any(|n| c.abilities[&n.node.ability].likes != n.reach.side)
        {
            continue;
        }
        if c.rules_version >= 3 {
            // The release walk demonstrates Same on a specific, readable
            // recipient. Inspect the newly placed child, not an unrelated
            // socket that happened to fire during this fight.
            let MoveAbility { key, .. } = a else {
                unreachable!()
            };
            let Some(child) = view.nodes.iter().find(|n| n.node.key == key) else {
                continue;
            };
            if !child.reach.same
                || !matches!(child.reach.who, Target::Me | Target::Enemy | Target::Front)
                || !c.abilities[&child.node.ability].line.contains("{}")
            {
                continue;
            }
        }
        next.act(c, t, Seal).unwrap();
        let f = next.act(c, t, StartFight).unwrap().unwrap();
        if f.events.iter().any(|e|matches!(&e.kind,EventKind::Node{unit,parent,targets,fizzle:false,..} if unit=="A1" && *parent>=0 && !targets.is_empty())) {
            prefix.extend([a,Seal,StartFight]);
            while !next.over {next.act(c,t,StartFight).unwrap(); prefix.push(StartFight);}
            return Some(prefix)
        }
    }
    None
}

fn main() {
    let dir = PathBuf::from(std::env::var("ALCHEMY_TRIAL").expect("trial directory"));
    let data = fs::read_to_string(dir.join("content.json")).unwrap();
    let meta: serde_json::Value = serde_json::from_str(&data).unwrap();
    let c = Content::load(&data).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(dir.join("tower.json")).unwrap()).unwrap();
    let (seed, actions) = (1..=5000)
        .find_map(|s| witness(&c, &t, s).map(|p| (s, p)))
        .expect("no witness");
    let mut r = Run::new(&c, &t, seed);
    let mut steps = vec![];
    for a in actions {
        assert!(r.legal_actions(&c).contains(&a));
        let fight = r.act(&c, &t, a.clone()).unwrap();
        let mut step = json!({"action":a,"after":r,"fight":fight});
        if c.rules_version >= 3 && a == Seal {
            step["view"] = json!(r.team[0].view(&c));
        }
        steps.push(step);
    }
    assert!(r.over);
    println!(
        "{}",
        json!({"seed":seed,"rules_version":meta.get("rules_version").cloned().unwrap_or(json!(1)),"fingerprint":c.fingerprint(),"steps":steps})
    );
}

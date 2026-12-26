//! The two portable seed 177 review lineups, also used by battle_inspect.
use super::{
    graph::{Fusion, Unit},
    roster::lab::entry,
    *,
};

pub fn stack(name: &str, slot: u16, copies: usize) -> Unit {
    let mut u = entry(name).unit(slot);
    for _ in 1..copies {
        u.stack(name).unwrap();
    }
    u
}

pub fn fuse(host: &Unit, donor: &Unit, edges: &[(&str, &str, Direction)]) -> Unit {
    let mut draft = Fusion::new(host, donor).unwrap();
    for &(child, parent, dir) in edges {
        let node = donor.donor(child).unwrap().node;
        let parent = host
            .donor(parent)
            .or_else(|| donor.donor(parent))
            .unwrap()
            .node;
        draft.place(node, parent, dir).unwrap();
    }
    let unit = draft.confirm().unwrap();
    unit.validate().unwrap();
    unit
}

pub fn prepared(crowd: bool) -> (Unit, Unit, [Vec<Unit>; 2]) {
    use Direction::*;
    let [protector, rose, nurse, digger, passer] = if crowd {
        [51, 52, 53, 54, 55]
    } else {
        [1, 5, 6, 4, 7]
    };
    let host = fuse(
        &stack("Protector", protector, 3),
        &stack("Rose", rose, 3),
        &[("Rose", "Protector", Up)],
    );
    let host = fuse(
        &host,
        &stack("Nurse", nurse, 1),
        &[("Nurse", "Protector", Down)],
    );
    let mut donor = fuse(
        &stack("Digger", digger, 3),
        &stack("Passer", passer, 2),
        &[("Passer", "Digger", Up)],
    );
    debug_assert!(!host.triple_ready() && !donor.triple_ready());
    donor.stack("Passer").unwrap();
    debug_assert!(donor.triple_ready());
    let result = fuse(
        &host,
        &donor,
        &[("Digger", "Protector", Right), ("Passer", "Digger", Up)],
    );

    let teams = if crowd {
        [
            vec![
                stack("Balista", 1, 1),
                stack("Caster", 2, 3),
                stack("Wizard", 3, 2),
                result,
                stack("Physician", 5, 2),
            ],
            vec![
                stack("Nurse", 11, 1),
                stack("Digger", 12, 2),
                stack("Gardener", 13, 1),
                stack("Wizard", 14, 3),
                stack("Caster", 15, 2),
            ],
        ]
    } else {
        [
            vec![entry("Morbid").unit(2), result],
            vec![entry("Redirector").unit(3)],
        ]
    };
    (host, donor, teams)
}

/// Play through the same validated, ID-remapping path as an ordinary run.
pub fn record(case: &str) -> Option<run::Record> {
    use Direction::*;
    let line = |names: &[&str]| {
        names
            .iter()
            .enumerate()
            .map(|(i, name)| entry(name).unit(i as u16 + 1))
            .collect::<Vec<_>>()
    };
    let (teams, id, seed) = match case {
        "historical" => return Some(historical()),
        "effects" => (
            [
                line(&["Syren", "Deceptor", "Cursed", "Ritualist", "Detective"]),
                line(&["Trickster", "Virus", "Physician", "Hypnotist", "Guardian"]),
            ],
            18507,
            177,
        ),
        "summon" => (
            [
                line(&["Spore", "Pit", "Caster"]),
                line(&["Trickster", "Guardian", "Rose"]),
            ],
            18501,
            177,
        ),
        "sources" => {
            let first = fuse(
                &stack("Protector", 2, 1),
                &stack("Nurse", 3, 3),
                &[("Nurse", "Protector", Down)],
            );
            let wizard = stack("Wizard", 4, 3);
            let guardian = stack("Guardian", 5, 1);
            let mut draft = Fusion::new(&wizard, &guardian).unwrap();
            draft.clear();
            draft
                .place(guardian.graph.nodes[1].id, wizard.graph.nodes[0].id, Right)
                .unwrap();
            draft
                .place(wizard.graph.nodes[1].id, guardian.graph.nodes[1].id, Right)
                .unwrap();
            (
                [
                    vec![entry("Trickster").unit(1), first, draft.confirm().unwrap()],
                    line(&["Digger"]),
                ],
                18502,
                177,
            )
        }
        "dense" => {
            let team = line(&["Virus", "Nurse", "Gnat"]);
            ([team.clone(), team], 18503, 9358)
        }
        "return" => (
            [
                line(&["Victim", "Balista", "Syren"]),
                line(&["Trickster", "Balista", "Injector"]),
            ],
            18504,
            177,
        ),
        "shield-counter" => (prepared(false).2, 18505, 177),
        "crowd" => (prepared(true).2, 18506, 177),
        _ => return None,
    };
    let pool = roster::pool().unwrap();
    Some(run::Record::play(&pool, 7, run::Fight::Climb, ReplayId(id), seed, teams).unwrap())
}

/// Historical stress input from the first roster study. This pool never
/// enters an ordinary shop or the current roster's save validation.
fn historical() -> run::Record {
    let old = |name: &str, slot| {
        let mut u = entry(name).unit(slot);
        match name {
            "Virus" => {
                u.body.health = 2;
                u.graph.nodes[0].key = "wound".into();
                u.graph.nodes[1].parent = Some((u.graph.nodes[0].id, Direction::Left));
            }
            "Rose" => u.body.power = 2,
            "Balista" => u.body.health = 4,
            "Wizard" => {
                u.body.power = 1;
                u.body.health = 2;
            }
            "Spore" => {
                u.body.power = 2;
                u.body.health = 2;
            }
            _ => {}
        }
        u
    };
    let pool = run::Pool::new(
        roster::POOL
            .iter()
            .map(|e| (e.tier, old(e.hero, 1)))
            .collect(),
        roster::FLOORS,
    )
    .unwrap();
    let mut virus = old("Virus", 1);
    virus.stack("Virus").unwrap();
    virus.stack("Virus").unwrap();
    let spore = old("Spore", 4);
    let mut draft = Fusion::new(&virus, &spore).unwrap();
    draft.clear();
    draft.place(NodeId(9), NodeId(2), Direction::Up).unwrap();
    draft.place(NodeId(3), NodeId(9), Direction::Up).unwrap();
    let teams = [
        vec![old("Pit", 2), old("Physician", 3), draft.confirm().unwrap()],
        vec![old("Rose", 10), old("Balista", 11), old("Wizard", 12)],
    ];
    let record = run::Record::play(&pool, 7, run::Fight::Climb, ReplayId(186), 208, teams).unwrap();
    run::Record::load(&pool, &record.save()).unwrap()
}

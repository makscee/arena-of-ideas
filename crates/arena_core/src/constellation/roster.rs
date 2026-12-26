//! Accepted playtest roster for mission-177. See games#186 and DESIGN.md.
use super::{
    Direction::{self, *},
    Graph, Node, NodeId, SourceId,
    graph::{Body, Donor, Unit},
    run,
};
use serde::Serialize;

pub const FLOORS: [u32; 4] = [1, 3, 5, 7];

#[derive(Debug, Serialize)]
pub struct Entry {
    pub tier: u8,
    pub hero: &'static str,
    pub power: u16,
    pub health: u16,
    pub trigger: &'static str,
    pub direction: Direction,
    pub ability: &'static str,
    pub strength: u16,
}

macro_rules! roster {
    ($($tier:literal $hero:literal $power:literal / $health:literal $trigger:literal $direction:ident $ability:literal $strength:literal;)+) => {
        &[$(Entry {tier:$tier,hero:$hero,power:$power,health:$health,trigger:$trigger,direction:$direction,ability:$ability,strength:$strength}),+]
    };
}

pub const POOL: &[Entry] = roster! {
    1 "Passer"     2/4 "hurt"   Right "shot"    1;
    1 "Spore"      3/1 "death"  Down  "summon"  2;
    1 "Deceptor"   1/4 "strike" Right "betray"  1;
    1 "Digger"     1/5 "hurt"   Right "expose"  1;
    1 "Victim"     2/1 "death"  Down  "revive"  1;
    1 "Rose"       1/4 "hurt"   Up    "thorn"   1;
    1 "Trickster"  1/6 "strike" Right "swap"    1;
    1 "Bat"        3/3 "falls"  Right "feast"   2;
    1 "Cursed"     2/2 "death"  Right "bomb"    3;
    1 "Physician"  2/3 "hurt"   Up    "heal"    1;

    2 "Caster"     3/2 "falls"  Right "shot"    2;
    2 "Guardian"   2/3 "slain"  Right "shield"  2;
    2 "Planter"    2/4 "strike" Up    "summon"  1;
    2 "Ritualist"  2/3 "strike" Up    "bone"    2;
    2 "Syren"      1/6 "strike" Right "silence" 1;
    2 "Injector"   2/3 "strike" Right "plague"  1;
    2 "Morbid"     2/4 "falls"  Right "curse"   2;
    2 "Gnat"       2/4 "blood"  Right "feast"   2;

    3 "Protector"  2/3 "wound"  Right "shield"  1;
    3 "Nurse"      2/3 "wound"  Right "heal"    1;
    3 "Henchman"   3/3 "arrive" Right "bomb"    4;
    3 "Pit"        3/3 "join"   Right "bone"    2;
    3 "Vixen"      1/5 "hurt"   Right "curse"   2;
    3 "Hypnotist"  2/4 "blood"  Right "silence" 2;
    3 "Balista"    3/3 "shatter" Left "shot"    3;
    3 "Gardener"   2/4 "recovery" Right "thorn" 3;

    4 "Redirector" 2/5 "move"   Up    "swap"    1;
    4 "Sexton"     1/2 "falls"  Down  "revive"  1;
    4 "Wizard"     2/3 "wound"  Left  "shot"    1;
    4 "Detective"  2/4 "wound"  Left  "expose"  1;
    4 "Virus"      1/4 "hurt"   Right "plague"  1;
    4 "Mesmerist"  3/3 "arrive" Left "betray"   2;
};

impl Entry {
    /// Local template IDs. A lab match supplies small distinct slots. The run remaps both IDs.
    pub fn unit(&self, slot: u16) -> Unit {
        let root = NodeId(u32::from(slot) * 2);
        let node = NodeId(root.0 + 1);
        Unit {
            graph: Graph {
                owner: SourceId(slot.into()),
                nodes: vec![
                    Node {
                        id: root,
                        key: self.trigger.into(),
                        parent: None,
                        amount: 1,
                    },
                    Node {
                        id: node,
                        key: self.ability.into(),
                        parent: Some((root, self.direction)),
                        amount: self.strength,
                    },
                ],
            },
            body: Body {
                hero: self.hero.into(),
                power: self.power,
                health: self.health,
            },
            donors: vec![Donor {
                hero: self.hero.into(),
                node,
                copies: 1,
            }],
        }
    }

    pub fn house(&self) -> &'static str {
        ability_house(self.ability).expect("roster ability").name
    }

    /// The host keeps its original House even when a donor supplies the first effect.
    pub fn tint(&self) -> [u8; 3] {
        ability_house(self.ability).expect("roster ability").srgb
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct House {
    pub name: &'static str,
    pub srgb: [u8; 3],
}

pub const TRIGGER_SRGB: [u8; 3] = [0xf2; 3];

/// Current constellation affiliations, independent of the historical portrait catalog.
/// Triggers and unknown keys have no House.
pub fn ability_house(key: &str) -> Option<House> {
    let (name, srgb) = match key {
        "shot" => ("Mages", [0x1e, 0x88, 0xe5]),
        "shield" | "revive" => ("Paladins", [0xf0, 0x62, 0x92]),
        "summon" | "thorn" => ("Druids", [0xef, 0x6c, 0x00]),
        "expose" => ("Assassins", [0xff, 0xd6, 0x00]),
        "heal" => ("Medics", [0x2e, 0xd9, 0xc3]),
        "swap" | "betray" => ("Meta", [0xea, 0x80, 0xfc]),
        "bone" | "bomb" => ("Warlocks", [0x7b, 0x1f, 0xa2]),
        "plague" => ("Death Knights", [0x65, 0x8d, 0x1b]),
        "feast" => ("Vampires", [0xba, 0x00, 0x2f]),
        "curse" | "silence" => ("Witches", [0x9a, 0x8c, 0xff]),
        _ => return None,
    };
    Some(House { name, srgb })
}

/// Supply this same ordered pool to Run::start, Run::load and Record::load.
pub fn pool() -> Result<run::Pool, run::Error> {
    let templates = POOL.iter().map(|e| (e.tier, e.unit(1))).collect();
    run::Pool::new(templates, FLOORS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn accepted_shop_reloads_and_bone_cannon_scales_per_copy() {
        let run = run::Run::start(pool().unwrap(), 177, "en").unwrap();
        let restored = run::Run::load(pool().unwrap(), &run.save()).unwrap();
        assert_eq!(run.shop(), restored.shop());
        for hero in ["Ritualist", "Pit"] {
            let mut unit = POOL.iter().find(|e| e.hero == hero).unwrap().unit(1);
            assert_eq!(unit.graph.nodes[1].key, "bone");
            assert_eq!(unit.graph.nodes[1].amount, 2);
            unit.stack(hero).unwrap();
            unit.stack(hero).unwrap();
            assert!(unit.triple_ready());
            assert_eq!(unit.graph.nodes[1].amount, 4);
        }
    }

    #[test]
    fn catalog_and_library() {
        let catalog = include_str!("../../../../game/assets/visuals/catalog.rs");
        let mut heroes = BTreeSet::new();
        let mut houses = BTreeMap::<_, BTreeSet<_>>::new();
        let mut triggers = BTreeSet::new();
        let mut abilities = BTreeMap::<_, BTreeSet<_>>::new();
        for e in POOL {
            assert!(heroes.insert(e.hero) && catalog.contains(&format!("name: \"{}\"", e.hero)));
            assert!((1..=4).contains(&e.tier) && e.health > 0);
            e.unit(1).validate().unwrap();
            assert_ne!(
                (e.trigger, e.direction, e.ability),
                ("strike", Up, "shield")
            );
            houses.entry(e.house()).or_default().insert(e.ability);
            abilities.entry(e.ability).or_default().insert(e.trigger);
            triggers.insert(e.trigger);
        }
        assert_eq!(FLOORS, [1, 3, 5, 7]);
        assert_eq!(
            [1, 2, 3, 4].map(|tier| POOL.iter().filter(|e| e.tier == tier).count()),
            [10, 8, 8, 6]
        );
        assert_eq!(
            (houses.len(), triggers.len(), abilities.len()),
            (10, 12, 15)
        );
        assert!(houses.values().all(|a| a.len() <= 2));
        assert!(abilities.values().all(|t| t.len() >= 2));
        assert!(houses["Assassins"].contains("expose"));
        assert!(houses["Medics"].contains("heal"));
    }
}
pub mod lab;

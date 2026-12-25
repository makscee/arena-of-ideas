//! Preserve the first review's lineups independently of later tuning.
//! These historical and single-variable controls never enter a shop.
use super::*;
use Direction::*;

fn original(name: &str, slot: u16) -> Unit {
    let mut u = entry(name).unit(slot);
    (u.body.power, u.body.health) = match name {
        "Spore" => (2, 2),
        "Balista" => (3, 4),
        "Pit" => (3, 3),
        "Physician" | "Sexton" | "Detective" => (2, 3),
        "Wizard" => (1, 2),
        "Planter" | "Injector" | "Deceptor" | "Rose" => (2, 4),
        _ => unreachable!(),
    };
    u
}

fn virus(slot: u16, ally: bool, hp: u16) -> Unit {
    let mut u = entry("Virus").unit(slot);
    u.body.health = hp;
    if ally {
        u.graph.nodes[0].key = "wound".into();
        u.graph.nodes[1].parent = Some((u.graph.nodes[0].id, Left));
    }
    u.validate().unwrap();
    u
}

fn stress(seed: u64, ally: bool, hp: u16) -> Value {
    let mut unit = virus(1, ally, hp);
    if seed != 234 {
        let mut spore = original("Spore", 4);
        for _ in 0..2 {
            if seed == 178 {
                spore.stack("Spore").unwrap();
            } else {
                unit.stack("Virus").unwrap();
            }
        }
        let mut f = Fusion::new(&unit, &spore).unwrap();
        f.clear();
        let tree = spore.donors[0].node;
        let direction = if seed == 178 { Right } else { Up };
        f.place(tree, unit.graph.nodes[0].id, direction).unwrap();
        f.place(unit.donors[0].node, tree, Up).unwrap();
        unit = f.confirm().unwrap();
    }
    let (a, b, x, y, z) = match seed {
        178 => (
            "Detective",
            "Sexton",
            "Injector",
            "Deceptor",
            original("Planter", 12),
        ),
        208 => (
            "Pit",
            "Physician",
            "Rose",
            "Balista",
            original("Wizard", 12),
        ),
        234 => ("Pit", "Spore", "Planter", "Wizard", virus(12, true, 2)),
        _ => unreachable!(),
    };
    let team = [original(a, 2), original(b, 3), unit];
    let foe = [original(x, 10), original(y, 11), z];
    let report = fight([&team, &foe], seed).unwrap();
    let mut stats = Stats::default();
    stats.record(&report, SourceId(1));
    json!({"beats":report.frames.len(),"turn":report.frames.last().unwrap().turn,
        "casts":stats.casts,"winner":report.winner})
}

pub(super) fn compare() -> Vec<Value> {
    [178,208,234].map(|seed|json!({
        "seed": seed,
        "results": ([(true,2),(false,2),(true,4),(false,4)].map(|(ally,hp)|stress(seed,ally,hp)))
    })).to_vec()
}

#[test]
fn keep_the_long_replay_reproducible() {
    let rows = compare();
    assert_eq!(rows[1]["results"][0]["beats"], 177);
    assert_eq!(rows[1]["results"][0]["winner"], 1);
    assert_eq!(rows[2]["results"][0]["beats"], 94);
}

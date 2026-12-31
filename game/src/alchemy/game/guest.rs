//! Same hand, shop and film as local play. Only the server rolls offers and
//! advances runs. A replay uses the same film with no outgoing actions.
use super::*;
use arena_alchemy::{Log, Unit, fight};
use serde_json::{Value, from_value, json};

fn projected(mut run: Value) -> Run {
    // Empty placeholders for fields the shop never sees or uses.
    let mut current = &mut run;
    loop {
        current["seed"] = json!(0);
        current["rng"] = json!(0);
        current["opponent"] = json!({"team":[],"origin":{"strategy":"","wins":0,"losses":0}});
        if current["fusion"].is_null() {
            break;
        }
        current = &mut current["fusion"]["before"];
    }
    from_value(run).expect("guest shop")
}

impl Game {
    pub fn guest(view: Value) -> Self {
        let height = view["height"].as_u64().unwrap() as usize;
        let tower = Tower { floors: vec![vec![]; height] };
        let mut table = Table::new(projected(view["run"].clone()), tower);
        table.guest = true;
        table.path = from_value(view["path"].clone()).unwrap();
        Self::at_table(table, String::new(), height, 0)
    }

    pub(super) fn receive(&mut self) {
        let message = page::guestReceive();
        if message.is_empty() {
            return;
        }
        let view: Value = serde_json::from_str(&message).unwrap();
        self.table.tower.floors.resize(view["height"].as_u64().unwrap() as usize, vec![]);
        if view["cancelled"] == true {
            self.table.fight = None;
        }
        let battle = &view["battle"];
        if battle.is_null() {
            self.table.run = projected(view["run"].clone());
            self.table.sync();
            return;
        }
        let (a, b, replay) = if view["local"] == true && view["sandbox"] == true {
            let Ok((a, b, c)) = sandbox(battle, rules()) else { return };
            (a, b, Some(c))
        } else {
            (from_value::<Vec<Unit>>(battle["a"].clone()).unwrap(),
             from_value::<Vec<Unit>>(battle["b"].clone()).unwrap(), None)
        };
        let seed = from_value(battle["seed"].clone()).unwrap();
        if view["local"] == true {
            *self = Self::guest(view.clone());
            self.table.replay = replay;
            self.table.run.team = a.clone();
            self.table.sync();
            self.table.fight = Some(self.table.t);
        } else {
            self.table.run = projected(view["run"].clone());
        }
        let result = fight(self.table.replay.as_deref().unwrap_or_else(|| rules()), &a, &b, seed, Log::Full);
        self.call(Some((a, b, result)));
    }
}

/// Build the local film and its target labels from the same private rules copy.
/// Recorded teams have independent key spaces. Only the local projection needs
/// distinct unit IDs across both sides for per-connection overrides.
fn sandbox(v: &Value, rules: &arena_alchemy::Content) -> Result<(Vec<Unit>, Vec<Unit>, Box<arena_alchemy::Content>), String> {
    use arena_alchemy::Target;
    let mut c = Box::new(rules.clone());
    let mut id = 0;
    let mut side = |key: &str, label: &str| -> Result<Vec<Unit>, String> {
        let mut units: Vec<Unit> = from_value(v[key].clone()).map_err(|e| e.to_string())?;
        if units.len() > c.team_size {
            return Err(format!("{label} has too many units"));
        }
        for (i, unit) in units.iter_mut().enumerate() {
            id += 1;
            unit.id = id;
            for (j, n) in unit.nodes.iter().enumerate() {
                if n.parent < -1 || n.parent as i32 >= j as i32 {
                    return Err("A branch needs an earlier parent".into());
                }
                let raw = &v[key][i]["nodes"][j]["target"];
                if raw.is_null() { continue; }
                let target: Target = from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !matches!(target, Target::Same | Target::Me | Target::Source | Target::Front | Target::Ally | Target::Enemy) {
                    return Err("Unknown replay target".into());
                }
                let sides = if n.parent < 0 {
                    c.triggers.get(&unit.trigger).map(|t| &t.sides)
                } else {
                    c.abilities.get(&unit.nodes[n.parent as usize].ability).map(|a| &a.sides)
                }.ok_or("Unknown replay parent")?;
                c.replay_sides.entry((unit.id, n.parent)).or_insert_with(|| sides.clone()).insert(n.dir, target);
            }
            unit.validate_replay(&c).map_err(|e| format!("{label} {}: {e}", i + 1))?;
        }
        Ok(units)
    };
    Ok((side("a", "Attacker")?, side("b", "Defender")?, c))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn check_replay(raw: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let c = rules();
    if v["content"] != c.fingerprint() || v["rules"] != c.rules_version
        || v["engine"] != option_env!("ARENA_ENGINE").unwrap_or("development")
    {
        return Err("The original replay build is required".into());
    }
    from_value::<u32>(v["seed"].clone()).map_err(|e| e.to_string())?;
    sandbox(&v, c).map(|_| ())
}

#[test]
fn replay_edges_are_local_even_when_both_sides_share_unit_keys() {
    use arena_alchemy::{Content, Side, Target, make};
    let c = Content::load_trial(include_str!("../../../../alchemy/first-pool/frozen/weave-90.json")).unwrap();
    let unit = make(&c, 1, c.hero("Bolla").unwrap());
    let mut battle = json!({"a":[unit],"b":[unit]});
    let nodes = &mut battle["a"][0]["nodes"];
    nodes[0]["target"] = json!("front");
    for i in 1..5 {
        nodes.as_array_mut().unwrap().push(json!({"key": i+1, "ability":"grow", "level":1, "parent":i-1, "dir":"U"}));
    }
    let (a, b, local) = sandbox(&battle, &c).unwrap();
    assert!(a[0].validate(&c).is_err());
    assert_eq!(a[0].reach(&local, -1, Side::Up).who, Target::Front);
    assert_eq!(b[0].reach(&local, -1, Side::Up).who, Target::Me);
    assert_eq!(a[0].reach(&c, -1, Side::Up).who, Target::Me);
    assert_eq!(serde_json::to_value(&local).unwrap(), serde_json::to_value(&c).unwrap());

    battle["a"][0]["nodes"][2]["parent"] = json!(0);
    assert!(sandbox(&battle, &c).is_err());
    battle["a"][0]["nodes"][2]["parent"] = json!(3);
    assert!(sandbox(&battle, &c).is_err());
}

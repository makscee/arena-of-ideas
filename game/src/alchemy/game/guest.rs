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
        let a: Vec<Unit> = from_value(battle["a"].clone()).unwrap();
        let b: Vec<Unit> = from_value(battle["b"].clone()).unwrap();
        let seed = from_value(battle["seed"].clone()).unwrap();
        if view["local"] == true {
            *self = Self::guest(view.clone());
            self.table.run.team = a.clone();
            self.table.sync();
            self.table.fight = Some(self.table.t);
        } else {
            self.table.run = projected(view["run"].clone());
        }
        let result = fight(rules(), &a, &b, seed, Log::Full);
        self.call(Some((a, b, result)));
    }
}

/// Check a local draft with the exact engine bundled in the replay. The
/// editor can temporarily contain disconnected branches while rewiring.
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
    for (side, label) in [("a", "Attacker"), ("b", "Defender")] {
        let units: Vec<Unit> = from_value(v[side].clone()).map_err(|e| e.to_string())?;
        if units.len() > c.team_size {
            return Err(format!("{label} has too many units"));
        }
        for (i, unit) in units.iter().enumerate() {
            unit.validate(c).map_err(|e| format!("{label} {}: {e}", i + 1))?;
        }
    }
    Ok(())
}

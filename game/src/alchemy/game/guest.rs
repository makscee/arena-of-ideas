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

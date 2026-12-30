//! Single disposable arena for the browser walk. The loopback server owns the
//! session and supplies entropy. No database or production transport.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{self, BufRead},
};

const TITLE: usize = 6;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    guest: usize,
    entropy: u32,
    revision: Option<u64>,
    action: Option<Action>,
    #[serde(default)]
    restart: bool,
}

struct Guest {
    run: Run,
    path: Vec<Option<bool>>,
    revision: u64,
    defense: Option<Value>,
}

struct Arena {
    content: Content,
    tower: Tower,
    guests: HashMap<usize, Guest>,
    holder: Option<usize>,
    walk: bool,
}

// The rollback copy inside a fusion is private too.
fn shop(run: &Run) -> Value {
    let mut view = json!(run);
    let mut current = &mut view;
    loop {
        for key in ["seed", "rng", "opponent"] {
            current.as_object_mut().unwrap().remove(key);
        }
        if current["fusion"].is_null() {
            break;
        }
        current = &mut current["fusion"]["before"];
    }
    view
}

impl Arena {
    fn start(&self, entropy: u32) -> Run {
        // Fixture seeds only in the isolated walk, never in the HTTP request.
        let seed = match (self.walk, self.content.rules_version, self.holder) {
            (true, 2, None) => 1278,
            (true, 2, Some(_)) => 1363,
            (true, 3, None) => 869,
            (true, 3, Some(_)) => 901,
            _ => entropy,
        };
        Run::new(&self.content, &self.tower, seed)
    }

    fn handle(&mut self, req: Request) -> RulesResult<Value> {
        let id = req.guest;
        let old = self.guests.get(&id);
        let write = req.action.is_some() || req.restart;
        if write && (old.is_none() || req.revision != old.map(|g| g.revision)) {
            return Err("stale shop".into());
        }
        if req.restart && req.action.is_some() {
            return Err("one command at a time".into());
        }
        if old.is_none() || req.restart {
            let revision = old.map_or(0, |g| g.revision + 1);
            let defense = old.and_then(|g| g.defense.clone());
            let run = self.start(req.entropy);
            self.guests.insert(
                id,
                Guest {
                    run,
                    revision,
                    path: vec![],
                    defense,
                },
            );
        }
        let g = self.guests.get_mut(&id).unwrap();
        let c = &self.content;

        if let Some(action) = req.action {
            // Validate against our copy. A rejected action cannot partially mutate it.
            let mut next = g.run.clone();
            let challenge = next.floor == TITLE;
            if action == Action::StartFight {
                if next.team.is_empty()
                    && (next.gold >= c.cost || next.bench.iter().any(Option::is_some))
                {
                    return Err("choose a team".into());
                }
                if challenge && next.opponent != *self.tower.champion() {
                    g.run.opponent = self.tower.champion().clone();
                    return Err("holder changed".into());
                }
            }
            if let Some(f) = next.act(c, &self.tower, action)? {
                let won = f.winner == Winner::A;
                g.path
                    .push(if f.winner == Winner::Draw && c.rules_version >= 3 {
                        None
                    } else {
                        Some(won)
                    });
                let record = json!({
                    "floor": g.run.floor, "attacker": id, "defender": self.holder.filter(|_| challenge),
                    "a": g.run.team, "b": g.run.opponent.team, "seed": f.seed, "winner": f.winner,
                    "rules": c.rules_version, "content": c.fingerprint(),
                });
                if challenge && won {
                    self.tower.floors[TITLE - 1][0].team = g.run.team.clone();
                }
                g.run = next;
                g.revision += 1;
                if challenge
                    && won
                    && let Some(former) = self.holder.replace(id)
                    && former != id
                {
                    self.guests.get_mut(&former).unwrap().defense = Some(record.clone());
                }
                return Ok(self.view(id, Some(record)));
            }
            g.run = next;
            g.revision += 1;
        }
        Ok(self.view(id, None))
    }

    fn view(&self, id: usize, battle: Option<Value>) -> Value {
        let g = &self.guests[&id];
        json!({
            "guest": id, "revision": g.revision, "run": shop(&g.run),
            "path": g.path, "height": TITLE, "holder": self.holder,
            "boss": self.tower.champion().team, "defense": g.defense, "battle": battle
        })
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let content = Content::load_trial(&fs::read_to_string(args.next().unwrap()).unwrap()).unwrap();
    let mut tower =
        Tower::load(&content, &fs::read_to_string(args.next().unwrap()).unwrap()).unwrap();
    tower.floors.truncate(TITLE);
    let walk = args.next().as_deref() == Some("--walk");
    if walk && content.rules_version == 2 {
        tower.floors[TITLE - 1].swap(0, 3);
    }
    tower.floors[TITLE - 1].truncate(1);
    let mut arena = Arena {
        content,
        tower,
        guests: HashMap::new(),
        holder: None,
        walk,
    };
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let result = serde_json::from_str(&line)
            .map_err(|_| "invalid command".to_owned())
            .and_then(|req| arena.handle(req));
        println!("{}", result.unwrap_or_else(|error| json!({"error":error})));
    }
}

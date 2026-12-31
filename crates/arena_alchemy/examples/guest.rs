//! One disposable arena. Only the loopback transport assigns sessions and entropy.
//! Each line runs to completion before another guest can change a title.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{self, BufRead},
};

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Choice {
    floor: usize,
    version: usize,
    challenge: bool,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Request {
    guest: usize,
    entropy: u32,
    revision: Option<u64>,
    action: Option<Action>,
    choice: Option<Choice>,
    #[serde(default)]
    restart: bool,
}

struct Guest {
    run: Run,
    path: Vec<Option<bool>>,
    revision: u64,
    previous: Option<Request>,
    last: Option<usize>,
    defense: Option<usize>,
}

#[derive(Serialize)]
struct Title {
    floor: usize,
    version: usize,
    holder: Option<usize>,
    team: Vec<Unit>,
}

#[derive(Serialize)]
struct Battle {
    id: usize,
    floor: usize,
    challenge: bool,
    crown: bool,
    attacker: usize,
    defender: Option<usize>,
    a: Vec<Unit>,
    b: Vec<Unit>,
    seed: u32,
    winner: Winner,
    rules: u32,
    engine: &'static str,
    content: String,
}

struct Arena {
    content: Content,
    tower: Tower,
    guests: HashMap<usize, Guest>,
    titles: Vec<Title>,
    history: Vec<Battle>,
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
    fn new(content: Content, mut tower: Tower, walk: bool) -> Self {
        assert_eq!(tower.floors.len(), 10);
        if walk {
            tower.floors.truncate(6);
            if content.rules_version == 2 {
                tower.floors[5].swap(0, 3);
            }
        }
        let titles = (3..=tower.floors.len())
            .map(|floor| {
                let pool = &mut tower.floors[floor - 1];
                // Keep the walk's original sampling sequence on floors 1–5.
                let team = if walk {
                    pool[0].team.clone()
                } else {
                    pool.remove(0).team
                };
                assert!(!pool.is_empty());
                Title {
                    floor,
                    version: 0,
                    holder: None,
                    team,
                }
            })
            .collect();
        Self {
            content,
            tower,
            titles,
            guests: HashMap::new(),
            history: vec![],
            walk,
        }
    }

    fn summit(&self) -> &Title {
        self.titles.last().unwrap()
    }

    fn start(&self, entropy: u32) -> Run {
        let seed = match (self.walk, self.content.rules_version, self.summit().holder) {
            (true, 2, None) => 1278,
            (true, 2, Some(_)) => 1363,
            (true, 3, None) => 869,
            (true, 3, Some(_)) => 901,
            _ => entropy,
        };
        Run::new(&self.content, &self.tower, seed)
    }

    fn handle(&mut self, mut req: Request) -> RulesResult<Value> {
        let id = req.guest;
        // Transport randomness isn't part of a command's identity.
        let entropy = std::mem::take(&mut req.entropy);
        let old = self.guests.get(&id);
        if req.choice.is_some() && req.action != Some(Action::StartFight)
            || req.restart && req.action.is_some()
        {
            return Err("one command at a time".into());
        }
        if req.action.is_none() && !req.restart {
            if old.is_none() {
                self.guests.insert(
                    id,
                    Guest {
                        run: self.start(entropy),
                        revision: 0,
                        path: vec![],
                        previous: None,
                        defense: None,
                        last: None,
                    },
                );
            }
            return Ok(self.view(id, None, false));
        }
        let g = old.ok_or("unknown guest")?;
        if req.revision != Some(g.revision) {
            if g.previous.as_ref() == Some(&req) {
                return Ok(self.view(id, g.last, false));
            }
            return Err("stale shop".into());
        }

        // All fallible rules run on a private copy before committing anything.
        let mut next = g.run.clone();
        let mut battle = None;
        if req.restart {
            next = self.start(entropy);
        } else if req.action == Some(Action::StartFight) {
            if next.over || next.fusion.is_some() {
                return Err("fight requires an active run and a closed fusion".into());
            }
            if next.team.is_empty()
                && (next.gold >= self.content.cost || next.bench.iter().any(Option::is_some))
            {
                return Err("choose a team".into());
            }
            let floor = next.floor;
            let summit = floor == self.summit().floor;
            let challenge = match (&req.choice, self.walk, floor) {
                (None, true, _) => summit,
                (None, false, 1..=2) => false,
                (Some(choice), false, 3..) if choice.floor == floor => {
                    if summit && !choice.challenge {
                        return Err("challenge the champion".into());
                    }
                    if self.titles[floor - 3].version != choice.version {
                        return Ok(self.view(id, None, true));
                    }
                    choice.challenge
                }
                _ => return Err("invalid floor choice".into()),
            };
            battle = Some(self.fight(id, &mut next, challenge, entropy)?);
        } else {
            next.act(&self.content, &self.tower, req.action.clone().unwrap())?;
        }

        let g = self.guests.get_mut(&id).unwrap();
        if req.restart {
            g.path.clear();
        }
        g.run = next;
        g.revision += 1;
        g.previous = Some(req);
        g.last = battle.as_ref().map(|b| b.id);
        let last = g.last;
        if let Some(b) = battle {
            g.path.push(match b.winner {
                Winner::Draw if self.content.rules_version >= 3 => None,
                winner => Some(winner == Winner::A),
            });
            if b.challenge && b.winner == Winner::A {
                // A former summit remains a lower boss. Its meaning changed
                // even though its team didn't, so invalidate the old choice.
                self.titles[b.floor - 3].version = b.id;
                let title = Title {
                    floor: b.floor + usize::from(b.crown),
                    version: b.id,
                    holder: Some(id),
                    team: b.a.clone(),
                };
                if b.crown {
                    self.titles.push(title);
                    // The new floor needs a legal pool when the summit moves again.
                    self.tower.floors.push(self.tower.floors[9].clone());
                } else {
                    self.titles[b.floor - 3] = title;
                }
                if let Some(former) = b.defender.filter(|&d| d != id) {
                    self.guests.get_mut(&former).unwrap().defense = Some(b.id);
                }
            }
            self.history.push(b);
        }
        Ok(self.view(id, last, false))
    }

    fn fight(
        &self,
        id: usize,
        run: &mut Run,
        challenge: bool,
        entropy: u32,
    ) -> RulesResult<Battle> {
        let floor = run.floor;
        let crown = !self.walk && floor == self.summit().floor;
        let mut defender = None;
        let mut rng = Rng(entropy);
        if challenge {
            let title = &self.titles[floor - 3];
            defender = title.holder;
            run.opponent.team.clone_from(&title.team);
        } else if !self.walk {
            // As in the original Tower, prefer recent other players on climbs.
            // Sample only at commitment, independently of the visible shop.
            let players: Vec<_> = self
                .history
                .iter()
                .rev()
                .filter(|b| b.floor == floor && !b.challenge && b.attacker != id && !b.a.is_empty())
                .take(40)
                .collect();
            if rng.index(4) != 0 && !players.is_empty() {
                let b = players[rng.index(players.len())];
                run.opponent.team.clone_from(&b.a);
                defender = Some(b.attacker);
            } else {
                run.opponent = self.tower.pick(floor, &mut rng).clone();
            }
        }
        let a = run.team.clone();
        let b = run.opponent.team.clone();
        // The current floor is the last one for a challenge. Run::act
        // handles hearts, draws, battle credit and winning as at any summit.
        let end;
        let tower = if challenge {
            end = Tower {
                floors: vec![vec![]; floor],
            };
            &end
        } else {
            &self.tower
        };
        let f = run
            .act_with_log(&self.content, tower, Action::StartFight, Log::Result)?
            .unwrap();
        Ok(Battle {
            id: self.history.len() + 1,
            floor,
            challenge,
            crown,
            attacker: id,
            defender,
            a,
            b,
            seed: f.seed,
            winner: f.winner,
            rules: self.content.rules_version,
            engine: option_env!("ARENA_ENGINE").unwrap_or("development"),
            content: self.content.fingerprint(),
        })
    }

    // Transport-only facts. Derive opportunities from this roster's real rules.
    fn options(&self, id: usize) -> Value {
        let run = &self.guests[&id].run;
        let actions = run.legal_actions(&self.content);
        let moves = actions.iter().any(|action| {
            let &Action::MoveAbility { unit, key, to } = action else {
                return false;
            };
            let u = run.at(unit).unwrap();
            u.move_ability(&self.content, key, to)
                .is_ok_and(|edited| edited.nodes != u.nodes)
        });
        let fuse = actions.iter().any(|a| matches!(a, Action::Fuse { .. }));
        json!({"moves":moves, "fuse":fuse})
    }

    fn view(&self, id: usize, battle: Option<usize>, changed: bool) -> Value {
        let g = &self.guests[&id];
        let board = if self.walk {
            std::slice::from_ref(self.summit())
        } else {
            &self.titles[..]
        };
        let record = |i: usize| &self.history[i - 1];
        json!({
            "guest":id, "revision":g.revision, "run":shop(&g.run), "path":g.path,
            "height":self.summit().floor, "board":board, "walk":self.walk,
            "holder":self.summit().holder, "boss":self.summit().team,
            "defense":g.defense.map(record), "battle":battle.map(record), "changed":changed,
            "last": g.last.map(|i| json!({"crown":record(i).crown, "winner":record(i).winner})),
        })
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let content = Content::load_trial(&fs::read_to_string(args.next().unwrap()).unwrap()).unwrap();
    let tower = Tower::load(&content, &fs::read_to_string(args.next().unwrap()).unwrap()).unwrap();
    let mut arena = Arena::new(content, tower, args.next().as_deref() == Some("--walk"));
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        // Operator only. HTTP input is always serialized as a Request object.
        // This line follows all accepted commands, even if a response was lost.
        if line == "snapshot" {
            let unfinished: HashMap<_, _> = arena
                .guests
                .iter()
                .filter(|(_, g)| !g.run.over)
                .map(|(id, g)| (id, g.run.floor))
                .collect();
            let snapshot = json!({
                "board":arena.titles, "unfinished":unfinished,
                "rules":arena.content.rules_version, "content":arena.content.fingerprint(),
                "engine":option_env!("ARENA_ENGINE").unwrap_or("development"),
            });
            println!("{snapshot}");
            continue;
        }
        let result = serde_json::from_str(&line)
            .map_err(|_| "invalid command".to_owned())
            .and_then(|req: Request| {
                let id = req.guest;
                let before = arena.guests.get(&id).map(|g| g.revision);
                let mut result = arena.handle(req)?;
                let guest = &arena.guests[&id];
                if before != Some(guest.revision) {
                    result["options"] = arena.options(id);
                    result["command"] = match &guest.previous {
                        None => json!("Start"),
                        Some(r) if r.restart => json!("Restart"),
                        Some(r) => json!(r.action),
                    };
                }
                Ok(result)
            });
        println!("{}", result.unwrap_or_else(|error| json!({"error":error})));
    }
}

#[cfg(test)]
#[path = "guest/tests.rs"]
mod tests;

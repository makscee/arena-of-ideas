//! A puzzle has its own small shop, a visible opponent and a reproducible fight.
//! Only the verifier knows the solution. A player's result comes from combat.
use crate::*;
use serde::{Deserialize, Serialize};

pub const SEED: u32 = 4;
pub fn catalog() -> Vec<Puzzle> {
    serde_json::from_str(include_str!("../puzzles/catalog.json")).expect("puzzle catalog")
}

#[derive(Deserialize)]
struct Piece(u32, u32, Option<Trigger>, Vec<(Ability, u32, i8, Side)>);

impl Piece {
    fn build(&self, c: &Content, id: u32) -> RulesResult<Unit> {
        let Self(p, hp, trigger, parts) = self;
        if parts.is_empty() != trigger.is_none() || *hp == 0 || *hp > CAP || *p > CAP {
            return Err("invalid practice piece".into());
        }
        let u = Unit {
            id,
            p: *p,
            hp: *hp,
            battles: 0,
            looks: vec![String::new(); parts.len().max(1)],
            // A plain practice body has no nodes and never observes an event.
            trigger: trigger.unwrap_or(Trigger::Start),
            nodes: parts
                .iter()
                .enumerate()
                .map(|(i, &(ability, level, parent, dir))| Node {
                    key: id * 10 + i as u32,
                    ability,
                    level,
                    parent,
                    dir,
                })
                .collect(),
        };
        if !parts.is_empty() {
            u.validate(c)?;
        }
        Ok(u)
    }
}

#[derive(Deserialize)]
pub struct Puzzle {
    pub id: String,
    pub name: String,
    pieces: Vec<Piece>,
    enemy: Vec<Piece>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Order,
    Target,
    Stack,
    Fusion,
    Chains,
}

/// Only the moves that the solver is allowed to try. StartFight is a
/// permission to run battle(), never passed to Run::act on a puzzle.
#[derive(Clone, Copy, Debug)]
pub struct PuzzlePolicy(pub Mode);

impl PuzzlePolicy {
    pub fn allows(self, run: &Run, action: &Action) -> bool {
        use Action::*;
        if run.fusion.is_some() {
            return self.0 == Mode::Fusion && matches!(action, Seal | Cancel);
        }
        let n = run.team.len();
        match (self.0, action.clone()) {
            (_, StartFight) => n > 0,
            (Mode::Order, Buy { offer, place }) => {
                place <= n && n < BENCH && run.offers.get(offer).is_some_and(Option::is_some)
            }
            (Mode::Order, Reorder { from, to }) => from < n && to < n,
            (
                Mode::Target,
                MoveAbility {
                    unit: 1,
                    key: 20,
                    to: Place::Arrow { from: None, .. },
                },
            ) => true,
            (Mode::Stack, BuyAndStack { offer: 0, into: 0 }) => true,
            (Mode::Fusion, Fuse { from, into }) => from < n && into < n && from != into,
            (
                Mode::Chains,
                MoveAbility {
                    unit: 0,
                    key,
                    to: Place::Before(other),
                },
            ) => matches!((key, other), (10, 20) | (20, 10)),
            _ => false,
        }
    }
}

pub fn battle(c: &Content, run: &Run) -> Fight {
    fight(c, &run.team, &run.opponent.team, SEED, Log::Full)
}

impl Puzzle {
    pub fn symbol(&self) -> Ability {
        self.pieces
            .iter()
            .flat_map(|p| &p.3)
            .map(|p| p.0)
            .next()
            .expect("puzzle ability")
    }

    pub fn mode(&self) -> Mode {
        match self.id.as_str() {
            "target" => Mode::Target,
            "stack" => Mode::Stack,
            "fusion" => Mode::Fusion,
            "chains" => Mode::Chains,
            _ => Mode::Order,
        }
    }

    pub fn len_shop(&self) -> usize {
        self.pieces.len()
    }

    /// The order is front first. For the four guided mechanics, one selection
    /// identifies a legal edit, with an empty selection for the untouched board.
    pub fn shop(&self, c: &Content, selection: &[usize]) -> RulesResult<Run> {
        use Action::*;
        let build = |pieces: &[Piece], base: u32| {
            pieces
                .iter()
                .enumerate()
                .map(|(i, p)| p.build(c, base + i as u32))
                .collect::<RulesResult<Vec<_>>>()
        };
        let tower = Tower {
            floors: vec![vec![Opponent {
                team: build(&self.enemy, 6)?,
                origin: Origin {
                    strategy: "puzzle".into(),
                    wins: 0,
                    losses: 0,
                },
            }]],
        };
        let mut r = Run::new(c, &tower, SEED);
        r.offers.clear();
        r.gold = 0;
        let mut pieces = build(&self.pieces, 1)?;
        let offer = |unit| {
            Some(Offer {
                unit,
                frozen: false,
            })
        };
        let act = |r: &mut Run, a| {
            // Chains begins after a fixed setup fusion.
            let mode = if self.mode() == Mode::Chains && matches!(a, Fuse { .. } | Seal) {
                Mode::Fusion
            } else {
                self.mode()
            };
            if !PuzzlePolicy(mode).allows(r, &a) {
                return Err("invalid puzzle action".into());
            }
            r.act(c, &tower, a).map(|_| ())
        };
        let fuse = |r: &mut Run, from, into| {
            act(r, Fuse { from, into })?;
            act(r, Seal)
        };
        match self.mode() {
            Mode::Order => {
                r.gold = c.cost * pieces.len() as u32;
                r.offers = pieces.into_iter().map(offer).collect();
                for (place, &offer) in selection.iter().enumerate() {
                    act(&mut r, Buy { offer, place })?;
                }
            }
            mode => {
                if pieces.len() != 2 {
                    return Err("expected two practice pieces".into());
                }
                let wrong = || "invalid puzzle edit".to_string();
                if matches!(mode, Mode::Fusion | Mode::Chains) {
                    for u in &mut pieces {
                        u.battles = 1;
                    }
                }
                r.team = pieces;
                match mode {
                    Mode::Target => {
                        let dir = match selection {
                            [] => Side::Up,
                            [0] => Side::Left,
                            [1] => Side::Right,
                            _ => return Err(wrong()),
                        };
                        if dir != Side::Up {
                            act(
                                &mut r,
                                MoveAbility {
                                    unit: 1,
                                    key: 20,
                                    to: Place::Arrow { from: None, dir },
                                },
                            )?;
                        }
                    }
                    Mode::Stack => {
                        r.gold = c.stack;
                        r.offers.push(offer(r.team.pop().unwrap()));
                        match selection {
                            [] => (),
                            [0] => act(&mut r, BuyAndStack { offer: 0, into: 0 })?,
                            _ => return Err(wrong()),
                        }
                    }
                    Mode::Fusion => match selection {
                        [] => (),
                        [0] => fuse(&mut r, 1, 0)?,
                        [1] => fuse(&mut r, 0, 1)?,
                        _ => return Err(wrong()),
                    },
                    Mode::Chains => {
                        fuse(&mut r, 1, 0)?;
                        match selection {
                            [] => (),
                            [0] => act(
                                &mut r,
                                MoveAbility {
                                    unit: 0,
                                    key: 20,
                                    to: Place::Before(10),
                                },
                            )?,
                            _ => return Err(wrong()),
                        }
                    }
                    Mode::Order => unreachable!(),
                }
            }
        }
        Ok(r)
    }
}

pub fn board(c: &Content, id: &str, selection: &[usize], play: bool) -> RulesResult<String> {
    use serde_json::json;
    let puzzles = catalog();
    if id.is_empty() {
        let list: Vec<_> = puzzles
            .iter()
            .map(|p| json!({"id":p.id,"name":p.name}))
            .collect();
        return Ok(json!(list).to_string());
    }
    let p = puzzles
        .iter()
        .find(|p| p.id == id)
        .ok_or("unknown puzzle")?;
    let r = p.shop(c, selection)?;
    let view = |u: &Unit| {
        let mut v = json!(u.view(c));
        if u.nodes.is_empty() {
            v["trigger"] = json!(null);
            v["arrows"] = json!([]);
        }
        v
    };
    let offers: Vec<_> = r
        .offers
        .iter()
        .map(|o| o.as_ref().map(|o| view(&o.unit)))
        .collect();
    let team: Vec<_> = r.team.iter().map(view).collect();
    let enemy: Vec<_> = r.opponent.team.iter().map(view).collect();
    let battle = play.then(|| battle(c, &r));
    Ok(
        json!({"mode":p.mode(),"team":team,"enemy":enemy,"offers":offers,"gold":r.gold,
        "battle":battle})
        .to_string(),
    )
}

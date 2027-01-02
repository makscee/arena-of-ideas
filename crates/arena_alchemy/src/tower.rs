use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub strategy: String,
    pub wins: u32,
    pub losses: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opponent {
    pub team: Vec<Unit>,
    pub origin: Origin,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tower {
    pub floors: Vec<Vec<Opponent>>,
}

// Keep versioning at the file boundary. In-memory towers can still be sampled,
// extended by a champion and constructed from a literal in the simulator.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TowerFile<F> {
    #[serde(default = "legacy_version")]
    rules_version: u32,
    fingerprint: Option<String>,
    floors: F,
}

fn legacy_version() -> u32 {
    1
}

pub(crate) fn validate_team(c: &Content, team: &[Unit]) -> RulesResult<()> {
    if team.len() > c.team_size {
        return Err("too many team members".into());
    }
    let mut keys = std::collections::BTreeSet::new();
    for unit in team {
        unit.validate(c)?;
        if !unit.nodes.iter().any(|n| n.key == unit.id)
            || unit.nodes.iter().any(|n| !keys.insert(n.key))
        {
            return Err("duplicate or missing unit key".into());
        }
    }
    Ok(())
}
impl Default for Tower {
    fn default() -> Self {
        Self::load(&Content::default(), include_str!("../tower.json"))
            .expect("tower.json holds legal teams")
    }
}
impl Tower {
    /// At most `n` opponents a floor, taken evenly from the whole pool.
    pub fn sample(&self, n: usize) -> Self {
        let floors = self.floors.iter().map(|f| {
            let n = n.min(f.len());
            (0..n).map(|i| f[i * f.len() / n].clone()).collect()
        });
        Self {
            floors: floors.collect(),
        }
    }
    /// Deterministic scaffolding: the bots climb it first, then replace it with their own teams.
    pub fn placeholder(c: &Content) -> Self {
        let mut rng = Rng(12);
        let floors = (1..=c.floors)
            .map(|floor| {
                let pool: Vec<_> = c
                    .heroes
                    .iter()
                    .filter(|h| h.tier <= c.tier(floor))
                    .collect();
                let size = if floor == 1 {
                    1
                } else {
                    (floor + 1).min(c.team_size)
                };
                let team = (0..size)
                    .map(|i| make(c, (i + 1) as u32, pool[rng.index(pool.len())]))
                    .collect();
                vec![Opponent {
                    team,
                    origin: Origin {
                        strategy: "placeholder".into(),
                        wins: 0,
                        losses: 0,
                    },
                }]
            })
            .collect();
        Self { floors }
    }
    pub fn trial_json(&self, c: &Content) -> String {
        serde_json::to_string(&TowerFile {
            rules_version: c.rules_version,
            fingerprint: Some(c.fingerprint()),
            floors: &self.floors,
        })
        .expect("serializable tower")
    }

    pub fn load(c: &Content, json: &str) -> RulesResult<Self> {
        let file: TowerFile<Vec<Vec<Opponent>>> =
            serde_json::from_str(json).map_err(|e| format!("tower: {e}"))?;
        if file.rules_version != c.rules_version || !matches!(file.rules_version, 1..=3) {
            return Err("tower: wrong or missing rules_version".into());
        }
        if (c.rules_version >= 2 || file.fingerprint.is_some())
            && file.fingerprint != Some(c.fingerprint())
        {
            return Err("tower: wrong or missing fingerprint".into());
        }
        let tower = Self {
            floors: file.floors,
        };
        if tower.floors.is_empty() {
            return Err("empty tower".into());
        }
        for (i, f) in tower.floors.iter().enumerate() {
            if f.is_empty() {
                return Err(format!("no opponents on floor {}", i + 1));
            }
            for o in f {
                o.validate(c).map_err(|e| format!("floor {}: {e}", i + 1))?
            }
        }
        Ok(tower)
    }
    pub fn pick(&self, floor: usize, rng: &mut Rng) -> &Opponent {
        let choices = &self.floors[floor - 1];
        &choices[rng.index(choices.len())]
    }
    pub fn champion(&self) -> &Opponent {
        &self.floors.last().expect("nonempty tower")[0]
    }
    pub fn add_winner(&mut self, c: &Content, winner: Opponent) -> RulesResult<()> {
        winner.validate(c)?;
        self.floors.push(vec![winner]);
        Ok(())
    }
    pub fn promote(&mut self, c: &Content, run: &Run, strategy: &str) -> RulesResult<()> {
        if !run.won || run.floor != self.floors.len() {
            return Err("beat the current champion first".into());
        }
        self.add_winner(
            c,
            Opponent {
                team: run.team.clone(),
                origin: Origin {
                    strategy: strategy.into(),
                    wins: run.wins,
                    losses: run.losses,
                },
            },
        )
    }
}
impl Opponent {
    fn validate(&self, c: &Content) -> RulesResult<()> {
        if self.team.is_empty()
            || self.origin.strategy.trim().is_empty()
            || self.origin.wins > CAP
            || self.origin.losses > CAP
        {
            return Err("empty opponent or invalid origin".into());
        }
        validate_team(c, &self.team)
    }
}

use super::*;
use combat::{Battle, Fighter, Frame, Report};

/// Allocate in a single namespace, updating all references before the unit
/// can enter a shop or fight. Parents precede children in a validated graph.
pub(super) fn assign_ids(unit: &mut Unit, next: &mut u32) -> Result<(), Error> {
    let end = next
        .checked_add(1 + unit.graph.nodes.len() as u32)
        .ok_or(Error::Lineup)?;
    unit.graph.owner = SourceId(*next);
    let ids: std::collections::BTreeMap<_, _> = unit
        .graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id, NodeId(*next + 1 + i as u32)))
        .collect();
    for n in &mut unit.graph.nodes {
        n.id = ids[&n.id];
        n.parent = n.parent.map(|(p, dir)| (ids[&p], dir));
    }
    for donor in &mut unit.donors {
        donor.node = ids[&donor.node];
    }
    *next = end;
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recording {
    format: String,
    floor: u32,
    fight: Fight,
    id: ReplayId,
    seed: u64,
    teams: [Vec<Unit>; 2],
}

/// Keep the immutable inputs, including body and donor identities for inspection.
/// The same simulator produces frames, event details and winner on every load.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    input: Recording,
    report: std::sync::Arc<Report>,
}

impl Record {
    pub fn play(
        pool: &Pool,
        floor: u32,
        fight: Fight,
        id: ReplayId,
        seed: u64,
        mut teams: [Vec<Unit>; 2],
    ) -> Result<Self, Error> {
        if floor == 0 || (fight != Fight::Climb && floor < FLOOR_BOSS_MIN) {
            return Err(Error::Lineup);
        }
        for team in &teams {
            pool.validate_team(team, floor)?;
        }
        // Opponents may have identical original IDs from a different run.
        // Leave the player's IDs alone, including after rearrangement.
        let mut next = teams[0]
            .iter()
            .flat_map(|u| {
                std::iter::once(u.graph.owner.0).chain(u.graph.nodes.iter().map(|n| n.id.0))
            })
            .max()
            .unwrap()
            .checked_add(1)
            .ok_or(Error::Lineup)?;
        for unit in &mut teams[1] {
            assign_ids(unit, &mut next)?;
        }
        let report = combat::simulate(Battle {
            id,
            seed,
            teams: teams.each_ref().map(|line| {
                line.iter()
                    .map(|unit| Fighter {
                        graph: unit.graph.clone(),
                        power: unit.body.power,
                        hp: unit.body.health,
                    })
                    .collect()
            }),
        })
        .map_err(Error::Combat)?;
        let input = Recording {
            format: REPLAY_KEY.into(),
            floor,
            fight,
            id,
            seed,
            teams,
        };
        Ok(Self {
            input,
            report: report.into(),
        })
    }

    pub fn floor(&self) -> u32 {
        self.input.floor
    }
    pub fn fight(&self) -> Fight {
        self.input.fight
    }
    pub fn teams(&self) -> &[Vec<Unit>; 2] {
        &self.input.teams
    }
    pub fn report(&self) -> &Report {
        &self.report
    }
    /// Playback may outlive this run's last fight. Share the immutable trace.
    pub fn shared_report(&self) -> std::sync::Arc<Report> {
        self.report.clone()
    }
    pub fn at(&self, index: usize) -> Option<(&Beat, &Frame)> {
        Some((
            self.report.replay.beats.get(index)?,
            self.report.frames.get(index)?,
        ))
    }

    pub fn save(&self) -> String {
        serde_json::to_string(&self.input).unwrap()
    }
    pub fn load(pool: &Pool, data: &str) -> Result<Self, Error> {
        let r: Recording = serde_json::from_str(data).map_err(|_| Error::Format)?;
        if r.format != REPLAY_KEY {
            return Err(Error::Format);
        }
        Self::play(pool, r.floor, r.fight, r.id, r.seed, r.teams)
    }
}

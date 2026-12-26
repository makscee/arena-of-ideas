//! A single illustrative fight for a placed tree, including unfinished drafts.
use arena_core::constellation::{
    Graph, ReplayId,
    combat::{self, Battle, Fighter, Kind},
    roster::lab::entry,
};

fn example(g: &Graph) -> Battle {
    // Deceptor makes the front ally damage its neighbour, so even the
    // back-row caster can block, lose HP and retaliate. Power exceeds one
    // Shield and both sides survive long enough for the delayed branches.
    let fighter = |graph| Fighter {
        graph,
        power: 5,
        hp: 80,
    };
    let mut team = vec![fighter(entry("Morbid").unit(2).graph), fighter(g.clone())];
    if g.nodes[0].key == "hurt" {
        team.swap(0, 1);
    }
    // Fighters start at full HP, so Heal would have no event for a
    // healthy back row. An opening Deceptor survives one strike and
    // makes the front ally hurt its neighbour. With zero power it can't
    // activate the draft itself. The next opponent wounds both fronts.
    let opener = Fighter {
        graph: entry("Deceptor").unit(8).graph,
        power: 0,
        hp: 2 * team[0].power,
    };
    Battle {
        id: ReplayId(1),
        seed: 177,
        teams: [team, vec![opener, fighter(entry("Deceptor").unit(3).graph)]],
    }
}

/// Only the current draft is needed. A moving pointer never requests a
/// simulation. Replaying a draft or opening Rules reuses the same waves.
#[derive(Default)]
pub struct Preview {
    cached: Option<(Graph, Vec<Vec<usize>>)>,
}

impl Preview {
    pub fn waves(&mut self, g: &Graph) -> &[Vec<usize>] {
        self.cached.take_if(|(previous, _)| previous != g);
        &self
            .cached
            .get_or_insert_with(|| (g.clone(), first_firings(g)))
            .1
    }

    pub fn rules(&mut self, g: &Graph) -> Vec<super::ReadLine> {
        super::with_effects(g, super::Reading::Fusion, self.waves(g))
    }
}

fn first_firings(g: &Graph) -> Vec<Vec<usize>> {
    // The trigger has its own opening highlight. The engine includes it
    // alongside the first casts, and can report the same node again later
    // (e.g. a Thorns grant followed by its retaliation hit).
    let mut groups = vec![vec![0]];
    if g.nodes.len() <= 1 {
        return groups;
    }
    let mut seen = vec![false; g.nodes.len()];
    seen[0] = true;
    if let Ok(report) = combat::simulate(example(g)) {
        for wave in report.replay.beats.iter().flat_map(|b| &b.waves) {
            let mut first = Vec::new();
            for e in wave {
                if e.source != g.owner
                    || !matches!(
                        report.details[&e.id].kind,
                        Kind::Grant | Kind::Heal | Kind::Hit
                    )
                {
                    continue;
                }
                if let Some(i) = g.nodes.iter().position(|node| Some(node.id) == e.node)
                    && !seen[i]
                {
                    first.push(i);
                    seen[i] = true;
                }
            }
            if !first.is_empty() {
                groups.push(first);
            }
        }
    }
    // Preserve unobserved branches in parent-first graph order. Never
    // claim they were simultaneous without an event in the report.
    for (i, fired) in seen.into_iter().enumerate() {
        if !fired {
            groups.push(vec![i]);
        }
    }
    groups
}

#[cfg(test)]
mod tests;

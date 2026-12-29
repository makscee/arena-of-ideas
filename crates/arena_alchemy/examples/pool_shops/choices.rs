use super::*;
use Action::*;
use serde::Serialize;

pub(super) struct Shop<'a> {
    pub c: &'a Content,
    pub tower: &'a Tower,
    pub r: &'a Record,
    pub i: usize,
    pub run: &'a Run,
    pub path: &'a [bool],
    pub best: &'a (u32, String),
}

pub(super) struct Pick {
    pub key: &'static str,
    pub save: Value,
    pub shop: Value,
    pub instructions: String,
    pub result: String,
    score: usize,
    seed: u32,
}

#[derive(Default)]
pub(super) struct Picks(BTreeMap<(&'static str, u32), Pick>);

impl Picks {
    // Keep an alternative for each start so the three shops can be different runs.
    pub fn finish(self) -> RulesResult<Vec<Pick>> {
        let mut picks: Vec<_> = self.0.into_values().collect();
        picks.sort_by_key(|p| std::cmp::Reverse(p.score));
        for change in picks.iter().filter(|p| p.key == "trigger") {
            for miss in picks
                .iter()
                .filter(|p| p.key == "recovery" && p.seed != change.seed)
            {
                if let Some(trap) = picks
                    .iter()
                    .find(|p| p.key == "stack" && p.seed != change.seed && p.seed != miss.seed)
                {
                    let keys = [
                        ("trigger", change.seed),
                        ("recovery", miss.seed),
                        ("stack", trap.seed),
                    ];
                    return Ok(picks
                        .into_iter()
                        .filter(|p| keys.contains(&(p.key, p.seed)))
                        .collect());
                }
            }
        }
        let found = picks.iter().map(|p| p.key).collect::<BTreeSet<_>>();
        Err(format!(
            "need trigger, recovery and stack on three distinct starts, found {found:?}. Try another development field."
        ))
    }
}

#[derive(Serialize)]
struct Match {
    row: usize,
    seeds: [u32; 2],
    // Each line is [player first, enemy first].
    results: [[Winner; 2]; 2],
}

#[derive(Default, Serialize)]
struct Comparison {
    wins: [usize; 2],
    draws: [usize; 2],
    only_winner: [usize; 2],
    better_in_both_initiatives: [usize; 2],
    matches: Vec<Match>,
}

impl Comparison {
    fn add(&mut self, m: Match) {
        for k in 0..2 {
            let mine = m.results[k];
            self.wins[k] += mine.iter().filter(|&&w| w == Winner::A).count();
            self.draws[k] += mine.iter().filter(|&&w| w == Winner::Draw).count();
            let only = (0..2)
                .filter(|&j| mine[j] == Winner::A && m.results[1 - k][j] != Winner::A)
                .count();
            self.only_winner[k] += only;
            self.better_in_both_initiatives[k] += usize::from(only == 2);
        }
        self.matches.push(m);
    }

    fn score(&self, key: &str) -> usize {
        let [a, b] = self.wins;
        match key {
            // Require at least one opponent in each direction that flips on BOTH seeds.
            "trigger" => *self.better_in_both_initiatives.iter().min().unwrap(),
            // Recover at least half the fights, with a different result from the rival.
            "recovery"
                if a.max(b) >= self.matches.len() && 5 * a.abs_diff(b) >= self.matches.len() =>
            {
                a.abs_diff(b)
            }
            // Line 1 is the cheaper stack. The extra body must actually win more.
            "stack" if 5 * b.saturating_sub(a) >= self.matches.len() => b.saturating_sub(a),
            _ => 0,
        }
    }
}

fn name(u: &Unit) -> String {
    u.looks.join(" + ").replace('_', " ")
}

impl Shop<'_> {
    fn compare(&self, teams: [&[Unit]; 2]) -> Comparison {
        let row = &self.tower.floors[self.run.floor - 1];
        // Sample without replacement, separately from every shop and fight RNG.
        // Never grade a line against the hidden opponent of this saved run.
        let mut ids: Vec<_> = (0..row.len())
            .filter(|&i| row[i].team != self.run.opponent.team)
            .collect();
        let mut rng =
            Rng(0xc69b_e103 ^ self.r.field ^ self.r.index.rotate_left(13) ^ self.run.floor as u32);
        let mut tally = Comparison::default();
        for _ in 0..ids.len().min(32) {
            let i = ids.swap_remove(rng.index(ids.len()));
            let seed = rng.draw() & !1;
            let seeds = [seed, seed | 1];
            let results = teams.map(|team| {
                seeds.map(|s| fight(self.c, team, &row[i].team, s, Log::Result).winner)
            });
            tally.add(Match {
                row: i,
                seeds,
                results,
            });
        }
        tally
    }

    fn try_lines(
        &self,
        picks: &mut Picks,
        key: &'static str,
        question: String,
        lines: [(String, Vec<Action>); 2],
    ) -> RulesResult<()> {
        let run = self.run;
        let mut after = [run.clone(), run.clone()];
        for (next, (_, actions)) in after.iter_mut().zip(&lines) {
            for a in actions {
                next.act(self.c, self.tower, a.clone())?;
            }
            if next.fusion.is_some() || next.rng != run.rng || next.opponent != run.opponent {
                return Err("unmatched or unfinished branches".into());
            }
        }
        // Some trigger swaps automatically move a node. Keep only unchanged wiring.
        if key == "trigger"
            && after[0]
                .team
                .iter()
                .zip(&after[1].team)
                .any(|(a, b)| a.nodes != b.nodes)
        {
            return Ok(());
        }
        let comparison = self.compare([&after[0].team, &after[1].team]);
        let score = comparison.score(key);
        if comparison.matches.len() < 8
            || score == 0
            || picks
                .0
                .get(&(key, run.seed))
                .is_some_and(|p| p.score >= score)
        {
            return Ok(());
        }
        run.validate(self.c)?;
        let branches = lines.iter().zip(&after).map(|((how, actions), next)| {
            json!({"how":how, "actions":actions, "team":next.team, "gold":next.gold, "offers":next.offers})
        }).collect::<Vec<_>>();
        let hash = format!("#seed={}&try={key}", run.seed);
        let team = run.team.iter().map(name).collect::<Vec<_>>().join(" → ");
        let instructions = format!(
            "## Floor {} · {question}\n\n`{hash}` · {} run {} · {} gold · {} lives\n\nFront to back — {team}\n\n1. {}\n2. {}\n\n",
            run.floor, self.r.policy, self.r.index, run.gold, run.lives, lines[0].0, lines[1].0
        );
        let [a, b] = comparison.wins;
        let [x, y] = comparison.only_winner;
        let [p, q] = comparison.better_in_both_initiatives;
        let result = format!(
            "- **{key}** · Line 1 won {a} of {total} and line 2 won {b}. Only line 1 won in {x} matched fights, only line 2 in {y}. Across both initiatives, {p} opponents favored line 1 twice and {q} favored line 2 twice.\n",
            total = 2 * comparison.matches.len()
        );
        let shop = json!({
            "key":key, "hash":hash, "question":question,
            "policy":self.r.policy, "seed":run.seed, "index":self.r.index, "floor":run.floor,
            "gold":run.gold, "lives":run.lives, "team":run.team, "offers":run.offers, "bench":run.bench,
            "prefix_actions":self.r.actions[..self.i], "branches":branches, "comparison":comparison
        });
        let save = json!({"run":run,"path":self.path,"top":[],"best":{"hit":self.best.0,"unit":self.best.1}});
        picks.0.insert(
            (key, run.seed),
            Pick {
                key,
                save,
                shop,
                instructions,
                result,
                score,
                seed: run.seed,
            },
        );
        Ok(())
    }

    pub fn consider(&self, seen: &BTreeSet<Ability>, picks: &mut Picks) -> RulesResult<()> {
        let run = self.run;
        let action = &self.r.actions[self.i];
        let place = run.team.len();
        if let Fuse { from, into } = *action
            && from < place
            && into < place
        {
            let (guest, host) = (&run.team[from], &run.team[into]);
            if guest.trigger != host.trigger {
                let keep = &self.c.triggers[&host.trigger].name;
                let swap = &self.c.triggers[&guest.trigger].name;
                let drag = format!(
                    "Drag {} (position {}) onto the stars above {} (position {}).",
                    name(guest),
                    from + 1,
                    name(host),
                    into + 1
                );
                self.try_lines(
                    picks,
                    "trigger",
                    format!("Which trigger would you keep, {keep} or {swap}?"),
                    [
                        (
                            format!("{drag} Keep {keep} and seal."),
                            vec![action.clone(), Seal],
                        ),
                        (
                            format!("{drag} Tap the other trigger, {swap}, then seal."),
                            vec![action.clone(), SwapTrigger, Seal],
                        ),
                    ],
                )?;
            }
        }
        if place == 0
            || place >= self.c.team_size
            || run.gold < self.c.cost
            || !matches!(action, Buy { .. } | BuyAndStack { .. })
        {
            return Ok(());
        }
        let buy = |offer: usize| {
            let u = &run.offers[offer].as_ref().unwrap().unit;
            let ability = &self.c.abilities[&u.nodes[0].ability].name;
            (
                format!(
                    "Drag offer {} ({} with {ability}) to the left of the last portrait, on the ground. Spend {} gold.",
                    offer + 1,
                    name(u),
                    self.c.cost
                ),
                vec![Buy { offer, place }],
            )
        };
        for (offer, o) in run.offers.iter().enumerate() {
            let Some(o) = o else { continue };
            let n = &o.unit.nodes[0];
            for (into, host) in run.team.iter().enumerate() {
                let Some(old) = host.nodes.iter().find(|x| x.ability == n.ability) else {
                    continue;
                };
                let ability = &self.c.abilities[&n.ability].name;
                let question = format!(
                    "Save one gold and raise {ability} from {} to {}, or add another fighter?",
                    old.level,
                    old.level + n.level
                );
                let drag = format!(
                    "Drag offer {} ({}) onto the stars above {} (position {}). Spend {} gold. Only the level rises.",
                    offer + 1,
                    name(&o.unit),
                    name(host),
                    into + 1,
                    self.c.stack
                );
                self.try_lines(
                    picks,
                    "stack",
                    question,
                    [(drag, vec![BuyAndStack { offer, into }]), buy(offer)],
                )?;
            }
        }
        // A real miss: lost the first life, no exact donor in ANY row seen this
        // visit. Compare two equal-cost recruits for the last affordable buy.
        if run.floor == 2
            && self.path == [false]
            && run.gold < 2 * self.c.cost
            && let Some(starter) = run.team.iter().find(|u| u.battles > 0)
            && !seen.contains(&starter.nodes[0].ability)
            && let Buy { offer, .. } = *action
        {
            let ability = &self.c.abilities[&starter.nodes[0].ability].name;
            let question = format!(
                "Down a life and no {ability} stack for {} so far this visit. Who takes the last affordable place at the back?",
                name(starter)
            );
            for (other, o) in run.offers.iter().enumerate() {
                if let Some(o) = o
                    && o.unit.looks != run.offers[offer].as_ref().unwrap().unit.looks
                {
                    self.try_lines(
                        picks,
                        "recovery",
                        question.clone(),
                        [buy(offer), buy(other)],
                    )?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Winner::{A, B, Draw};

    fn duel(row: usize, results: [[Winner; 2]; 2]) -> Match {
        Match {
            row,
            seeds: [12, 13],
            results,
        }
    }

    #[test]
    fn an_initiative_flip_alone_does_not_make_a_trigger_example() {
        let mut c = Comparison::default();
        c.add(duel(0, [[A, B], [B, A]]));
        assert_eq!(c.only_winner, [1, 1]);
        assert_eq!(c.score("trigger"), 0);
        c.add(duel(1, [[A, A], [Draw, B]]));
        assert_eq!(c.score("trigger"), 0);
        c.add(duel(2, [[B, B], [A, A]]));
        assert_eq!(c.draws, [0, 1]);
        assert_eq!(c.better_in_both_initiatives, [1, 1]);
        assert_eq!(c.score("trigger"), 1);
    }

    #[test]
    fn a_missed_stack_needs_a_viable_replacement() {
        let mut c = Comparison::default();
        for row in 0..8 {
            c.add(duel(
                row,
                [[Draw, B], if row < 2 { [A, A] } else { [B, B] }],
            ));
        }
        assert_eq!(c.score("stack"), 4);
        assert_eq!(c.score("recovery"), 0);
        for row in 8..12 {
            c.add(duel(row, [[B, B], [A, A]]));
        }
        assert_eq!(c.score("recovery"), 12);
    }
}

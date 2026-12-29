//! Offline replay of individual, legal shops. The bot keeps both pieces of
//! state that would be lost if we started a fresh search on the next floor.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shopper {
    rng: Rng,
    pub way: Option<Way>,
    pub neutral: bool,
    pub quick: bool,
}

impl Shopper {
    pub fn new(seed: u32, neutral: bool, quick: bool) -> Self {
        Self {
            rng: Rng(mix(seed, 0x51a7_c0de ^ (Skill::Skilled as u32 + 1))),
            way: None,
            neutral,
            quick,
        }
    }

    /// Call exactly once per initial row. In the neutral policy we also
    /// turn off the potential-link bonus in Content, including in lookahead.
    pub fn see(&mut self, c: &Content, r: &Run) {
        if !self.neutral && (3..=5).contains(&r.floor) {
            self.way = pick_visible_way(r, self.way, c.law.probe.omit_node);
        }
    }

    pub fn plan(&mut self, c: &Content, examples: &Tower, r: &Run) -> Vec<Action> {
        self.plan_holding(c, examples, r, None)
    }

    pub fn plan_holding(
        &mut self,
        c: &Content,
        examples: &Tower,
        r: &Run,
        keep_node: Option<u32>,
    ) -> Vec<Action> {
        assert!(!self.neutral || (self.way.is_none() && c.law.probe.no_links));
        plan_floor_skilled(
            c,
            examples,
            r,
            self.way,
            Strategy::FreePlay,
            &mut self.rng,
            false,
            SkilledOpts {
                keep_node,
                ..SkilledOpts::default()
            },
            self.quick,
        )
        .into_iter()
        .map(|(a, _)| a)
        .collect()
    }

    /// Compare buying this *body* with passing it. Direct stacks are tested
    /// separately. When full, consider every reserve swap, or a sale on a
    /// full bench. Remainder of the turn uses the ordinary blind planner.
    /// Rank first placements on a private copy of the search RNG so neither
    /// the later bot draws nor actual combat randomness depend on their count.
    pub fn field(
        &self,
        c: &Content,
        examples: &Tower,
        r: &Run,
        offer: usize,
        stack_only: bool,
    ) -> Option<Vec<Action>> {
        let mut rng = self.rng;
        let future = sample_future_opps(examples, r.floor, 3, &mut rng);
        let seed = mix(rng.draw(), r.floor as u32 ^ 0x4242);
        let mut best: Option<(f64, Vec<Action>)> = None;
        let mut consider = |steps: Vec<Action>| {
            if let Some(after) = apply_seq(c, examples, r, &steps) {
                let v = eval_board(
                    c,
                    &after.team,
                    examples,
                    &future,
                    seed,
                    12,
                    6,
                    self.way,
                    Strategy::FreePlay,
                    r.floor,
                )
                .0;
                if best.as_ref().is_none_or(|(s, _)| v > *s) {
                    best = Some((v, steps));
                }
            }
        };
        use Action::*;
        if stack_only {
            for (into, _) in r.members() {
                consider(vec![BuyAndStack { offer, into }]);
            }
        } else if r.team.len() < c.team_size {
            for place in 0..=r.team.len() {
                consider(vec![Buy { offer, place }]);
            }
        } else {
            for to in 0..r.team.len() {
                if let Some(place) = r.bench_room() {
                    consider(vec![Buy { offer, place }, Reorder { from: place, to }]);
                } else {
                    consider(vec![Sell { unit: to }, Buy { offer, place: to }]);
                }
            }
        }
        best.map(|a| a.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_resume_even_after_learning_a_way() {
        let c = Content::default();
        let t = Tower::default();
        for seed in [11, 175] {
            let full = play_run(
                &c,
                &t,
                seed,
                BotConfig::new(Skill::Skilled, Strategy::FreePlay),
            );
            let mut r = Run::new(&c, &t, seed);
            let mut bot = Shopper::new(seed, false, std::env::var_os("ALCHEMY_QUICK").is_some());
            let mut all = vec![];
            while !r.over {
                bot.see(&c, &r);
                let mut other = r.clone();
                other.opponent = t.champion().clone();
                let mut restored: Shopper =
                    serde_json::from_slice(&serde_json::to_vec(&bot).unwrap()).unwrap();
                let actions = bot.plan(&c, &t, &r);
                assert_eq!(restored.plan(&c, &t, &other), actions);
                for a in actions {
                    r.act_with_log(&c, &t, a.clone(), Log::Result).unwrap();
                    all.push(a);
                }
            }
            assert_eq!(all, full.actions);
            assert_eq!(r, full.run);
            assert_eq!(bot.way, full.chosen_way);
        }
    }
}

#[cfg(test)]
mod mute_tests {
    use super::*;
    #[test]
    fn muting_a_verb_removes_its_preference_and_predicted_links() {
        let mut c = Content::default();
        let k = make(&c, 55, c.hero("Keeper").unwrap());
        let g = make(&c, 56, c.hero("Guardian").unwrap());
        let team = [k, g];
        assert!(!links(&c, &team).is_empty());
        let w = Way::Fortress;
        assert!(w.unit_affinity(&team[0]) > 0.0);
        assert_eq!(w.visible_affinity(&team[0], Some(55)), 0.0);
        assert_eq!(
            w.visible_affinity(&team[1], Some(56)),
            w.trigger_weight(Trigger::Ashield)
        );
        let p = |c: &Content| team_potential(c, &team, None, Strategy::FreePlay, 5);
        let full = p(&c);
        c.law.probe.omit_node = Some(55);
        let mute = p(&c);
        assert!(mute < full);
        c.law.probe.no_links = true;
        assert_eq!(p(&c), mute);
    }
}

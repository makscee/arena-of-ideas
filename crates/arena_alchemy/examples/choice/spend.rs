//! Both buyers pay three gold to recruit in the same actual shop.
//! Keep the shopper's existing plan, but never use a future action to select an offer.
use super::*;
use serde_json::{Value, json};

fn offers(c: &Content, r: &Run) -> Option<[usize; 2]> {
    assert_eq!(c.cost, 3);
    if !(3..=4).contains(&r.gold)
        || r.fusion.is_some()
        || r.over
        || (r.team.len() >= c.team_size && r.bench_room().is_none())
    {
        return None;
    }
    let mut left = None;
    for (i, o) in r.offers.iter().enumerate() {
        let Some(v) = o else { continue };
        if r.members().any(|(_, u)| stack(u, &v.unit).is_ok()) {
            continue;
        }
        match left {
            None => left = Some((i, &v.unit.looks)),
            Some((j, hero)) if hero != &v.unit.looks => return Some([j, i]),
            _ => (),
        }
    }
    None
}

fn find(c: &Content, t: &Tower, s: &Snapshot) -> Option<(Run, [usize; 2], Shopper)> {
    assert!(s.run.opponent.team.is_empty());
    let mut c = c.clone();
    c.law.probe.no_links = s.bot.neutral;
    let mut r = s.run.clone();
    let mut bot = s.bot;
    bot.see(&c, &r);
    let known = bot;
    let mut chosen = None;
    let mut bought = vec![];
    let plan = bot.plan(&c, t, &r);
    assert_eq!(plan.last(), Some(&Action::StartFight));
    for a in plan {
        if chosen.is_none()
            && let Some(pair) = offers(&c, &r)
        {
            chosen = Some((r.clone(), pair, known))
        }
        if matches!(a, Action::StartFight) {
            break;
        }
        if let Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } = a {
            bought.push(r.offers[offer].as_ref().unwrap().unit.looks[0].clone());
        }
        r.act_with_log(&c, t, a, Log::Result).unwrap();
    }
    assert_eq!(bought, s.bought, "the recorded prefix changed");
    chosen
}

fn names(r: &Run, slots: [usize; 2]) -> [String; 2] {
    slots.map(|j| r.offers[j].as_ref().unwrap().unit.looks[0].clone())
}

fn commit(r: &Run, skip: &str, bot: Shopper, seed: u32) -> Snapshot {
    let mut shopper = Shopper::new(seed, bot.neutral, bot.quick);
    shopper.way = bot.way;
    let mut state = r.clone();
    for offer in &mut state.offers {
        if offer.as_ref().is_some_and(|o| o.unit.looks[0] == skip) {
            *offer = None;
        }
    }
    Snapshot {
        run: state,
        bot: shopper,
        bought: vec![],
    }
}

fn replay(lab: &Study, r: &Run, slots: [usize; 2], bot: Shopper, seed: u32, panel: usize) -> Value {
    let pair = names(r, slots);
    let mut rng = Rng(seed);
    let mut trials = vec![];
    for _ in 0..2 {
        let plan = rng.draw();
        let outcomes = rng.draw();
        let draws = futures(outcomes, 3);
        let mut sides = vec![];
        for k in [0, 1] {
            let s = commit(r, &pair[1 - k], bot, plan);
            let j = Job {
                index: 0,
                slot: slots[k],
                peer: String::new(),
                seed: outcomes,
                arms: vec![],
                reps: 1,
                panel,
                quick: bot.quick,
                short: false,
                trace: false,
                story: false,
                stat_factor: None,
            };
            let mut results = vec![];
            for arm in [Arm::Buy, Arm::Blank, Arm::Hold, Arm::HoldBlank] {
                let result = lab
                    .continue_shop(&s, &j, arm, &draws, false)
                    .expect("a legal first recruit");
                assert_eq!(result.turns[0].buys[0], pair[k]);
                results.push(result.turns);
            }
            sides.push(results);
        }
        trials.push(sides);
    }
    json!({"run":r,"slots":slots,"names":pair,"draw":seed,"replays":trials})
}

pub(super) fn sample(
    lab: &Study,
    rows: &[Snapshot],
    seed: u32,
    threads: usize,
    out: &mut impl Write,
) {
    let mut i = 0;
    let mut groups = vec![];
    while i < rows.len() {
        let first = i;
        let run = rows[i].run.seed;
        assert_eq!(rows[i].run.floor, 1);
        while i < rows.len() && rows[i].run.seed == run {
            assert_eq!(i - first + 1, rows[i].run.floor);
            assert!(!rows[i].bot.quick, "use full shops");
            i += 1;
        }
        groups.push(&rows[first..i]);
    }
    for (batch, part) in groups.chunks(16).enumerate() {
        let result = parallel_map(&(0..part.len()).collect::<Vec<_>>(), threads, |&k| {
            let trials = part[k];
            let seen = trials.iter().filter(|s| (5..=6).contains(&s.run.floor));
            let selected = seen
                .filter_map(|s| find(lab.content, lab.practice, s))
                .next();
            let draw = seed.wrapping_add((16 * batch + k) as u32);
            json!({"seed":trials[0].run.seed,"shop":selected.map(|(r,j,bot)|replay(lab,&r,j,bot,draw,20))})
        });
        for row in result {
            line(&mut *out, &row)
        }
        out.flush().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn offered(c: &Content, id: u32, name: &str) -> Option<Offer> {
        Some(Offer {
            unit: make(c, id, c.hero(name).unwrap()),
            frozen: false,
        })
    }

    #[test]
    fn four_gold_and_two_different_non_stackable_purchases() {
        let c = Content::default();
        let t = Tower::default();
        let mut r = Run::new(&c, &t, 32);
        r.team = vec![make(&c, 111, c.hero("Fighter").unwrap())];
        r.offers = vec![
            offered(&c, 12, "Fighter"),
            None,
            offered(&c, 13, "Virus"),
            offered(&c, 14, "Virus"),
            offered(&c, 15, "Gaffer"),
        ];
        r.gold = 4;
        assert_eq!(offers(&c, &r), Some([2, 4]));
        r.gold = 2;
        assert_eq!(offers(&c, &r), None);
        r.gold = 5;
        assert_eq!(offers(&c, &r), None);
        let b = Shopper::new(1, false, true);
        let snap = commit(&r, "Virus", b, 7012);
        assert!(snap.run.offers[2..4].iter().all(Option::is_none));
        assert!(snap.run.offers[4].is_some());
        assert_eq!(r.offers.iter().flatten().count(), 4);
    }

    #[test]
    fn purchases_use_the_same_first_draw_and_are_blind_to_the_old_random_state() {
        let c = Content::default();
        let t = Tower::default();
        let lab = Study {
            content: &c,
            practice: &t,
            test: &t,
            check: &t,
            quiet: quiet_slot(&c),
        };
        for neutral in [false, true] {
            let mut active = c.clone();
            active.law.probe.no_links = neutral;
            let (mut r, pair, bot) = (10..90)
                .find_map(|seed| {
                    let steps = observe(&active, &t, seed, neutral, true);
                    steps
                        .iter()
                        .filter(|q| (5..=6).contains(&q.run.floor))
                        .find_map(|q| find(&active, &t, q))
                })
                .unwrap();
            let a = replay(&lab, &r, pair, bot, 271828, 3);
            r.rng = Rng(0);
            let b = replay(&lab, &r, pair, bot, 271828, 3);
            assert_eq!(a["replays"], b["replays"]);
            for draws in a["replays"].as_array().unwrap() {
                for i in [0, 1] {
                    assert_eq!(draws[i][0][0]["buys"][0], a["names"][i]);
                    assert_eq!(draws[i][2][0]["field"], true);
                    assert_eq!(draws[i][3][0]["field"], true);
                    assert_eq!(draws[i][1][0]["work"], false);
                }
            }
        }
    }
}

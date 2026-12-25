//! Try to buy one exact recipe in each independent run. A successful purchase
//! need not reproduce the allies or the positioning in a synthetic matchup.
use super::*;

fn pursuit(mut run: Run, build: Build) -> (Option<u32>, u32) {
    let tier = entry(build.triple).tier.max(entry(build.single).tier);
    let unlock = FLOORS[usize::from(tier - 1)];
    let mut made = None;
    while run.phase() == Phase::Shop && run.shop().floor <= 7 {
        let shop = run.shop();
        let find = |name| shop.team.iter().position(|u| u.body.hero == name);
        let triple = find(build.triple);
        let single = find(build.single);
        let ready = triple.is_some_and(|i| shop.team[i].triple_ready());
        if let (Some(left), Some(right)) = (triple.filter(|_| ready), single) {
            let graph = build.assemble(&shop.team[left], &shop.team[right]).graph;
            run.apply(Action::Shop(Edit::Fuse { left, right, graph }))
                .unwrap();
            made = Some(run.shop().floor);
            break;
        }
        let extras =
            shop.team.len() - usize::from(triple.is_some()) - usize::from(single.is_some());
        let next = shop
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, offer)| {
                let hero = offer.as_ref()?.unit.body.hero.as_str();
                let purchase = shop.purchase(i)?;
                if purchase.price > shop.gold {
                    return None;
                }
                let priority = if hero == build.triple && !ready {
                    0
                } else if hero == build.single && single.is_none() {
                    1
                } else if purchase.target.is_none() && extras < 3 {
                    2
                } else {
                    return None;
                };
                Some((priority, i))
            })
            .min();
        if let Some((_, slot)) = next {
            run.apply(Action::Shop(Edit::Buy(slot))).unwrap();
        } else if shop.floor >= unlock && shop.gold >= 4 && shop.can_reroll() {
            run.apply(Action::Shop(Edit::Reroll)).unwrap();
        } else if shop.floor == 7 {
            break;
        } else {
            run.apply(Action::Fight(Fight::Climb)).unwrap();
            run.apply(Action::Settle).unwrap();
        }
    }
    // Keep playing after success to count actual arrivals, even for
    // recipes made early. No more targeted rerolls or fusions.
    while run.phase() == Phase::Shop && run.shop().floor < 7 {
        buy(&mut run, false);
        run.apply(Action::Fight(Fight::Climb)).unwrap();
        run.apply(Action::Settle).unwrap();
    }
    (made, run.shop().floor)
}

pub(super) fn report() -> Vec<Value> {
    let pool = Pool::new(templates(), FLOORS).unwrap();
    let starts: Vec<_> = (SEED..SEED + N)
        .map(|seed| (seed, Run::start(pool.clone(), seed, "en").unwrap()))
        .collect();
    let mut rows = vec![];
    for (focus, response) in cases() {
        let builds: Vec<_> = [focus, response]
            .into_iter()
            .chain(alternate_build(focus))
            .collect();
        let mut counts = vec![0; builds.len()];
        let mut first = vec![None; builds.len()];
        let mut at_unlock = vec![0; builds.len()];
        let mut reached = vec![[0; 3]; builds.len()];
        let mut eliminated_after_buy = vec![0; builds.len()];
        for &(seed, ref run) in &starts {
            for (i, build) in builds.iter().copied().enumerate() {
                let (made, last) = pursuit(run.clone(), build);
                for (n, floor) in reached[i].iter_mut().zip([3, 5, 7]) {
                    *n += u32::from(last >= floor);
                }
                if let Some(floor) = made {
                    counts[i] += 1;
                    eliminated_after_buy[i] += u32::from(last < 7);
                    let tier = entry(build.triple).tier.max(entry(build.single).tier);
                    at_unlock[i] += u32::from(floor == FLOORS[usize::from(tier - 1)]);
                    first[i] = Some(first[i].unwrap_or((floor, seed)).min((floor, seed)));
                }
            }
        }
        rows.push(
            json!({"counts":counts, "first":first, "at_unlock":at_unlock, "reached":reached,
                   "eliminated_after_buy":eliminated_after_buy}),
        );
    }
    rows
}

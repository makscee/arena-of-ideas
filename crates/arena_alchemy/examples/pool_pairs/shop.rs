use super::*;
use Action::*;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

const KINDS: [&str; 5] = ["wide", "stack", "fuse", "reroll", "pass"];

#[derive(Default, Serialize)]
pub struct Shops {
    prefixes: usize,
    pub decisions: usize,
    unclassified: usize,
    tied_best: usize,
}

#[derive(Default, Serialize)]
pub struct ActionAudit {
    available: usize,
    selected: usize,
    unselected: usize,
    candidates: usize,
    strict_best: usize,
    tied_best: usize,
    best_share_pct: Margin,
    vs_rival: Margin,
    vs_check_best: Margin,
    now_vs_rival: Margin,
    remaining_gold_sum: f64,
}

// No seeds, hidden opponents, bank, replay suffix, lives or game outcome.
struct Visible<'a> {
    team: &'a [Unit],
    bench: &'a [Option<Unit>],
    offers: &'a [Option<Offer>],
    gold: u32,
}

impl<'a> From<&'a Run> for Visible<'a> {
    fn from(r: &'a Run) -> Self {
        Self {
            team: &r.team,
            bench: &r.bench,
            offers: &r.offers,
            gold: r.gold,
        }
    }
}

#[derive(Serialize)]
struct Line {
    kind: &'static str,
    actions: Vec<Action>,
    offer: Option<usize>,
}

fn class(a: &Action) -> &'static str {
    match a {
        Buy { place, .. } if *place < BENCH => "wide",
        BuyAndStack { .. } | Stack { .. } => "stack",
        Fuse { .. } => "fuse",
        Reroll => "reroll",
        StartFight => "pass",
        _ => "other",
    }
}

fn first(a: Action) -> Line {
    let offer = match a {
        Buy { offer, .. } | BuyAndStack { offer, .. } => Some(offer),
        _ => None,
    };
    Line {
        kind: class(&a),
        actions: vec![a],
        offer,
    }
}

// A modest independent continuation. Compare printed bodies, levels and
// visible links. The ranker never simulates a roll or a fight.
fn strength(c: &Content, team: &[Unit]) -> i64 {
    let mut total = 4 * links(c, team).len() as i64;
    for (i, u) in team.iter().enumerate() {
        let timing = match u.trigger {
            Trigger::Start => 5,
            Trigger::Strike | Trigger::Taken if i == 0 => 6,
            Trigger::Adeath | Trigger::Edeath => 3,
            _ => 1,
        };
        total += i64::from(u.p) * 2 + i64::from(u.hp) + timing * u.nodes.len() as i64;
        for n in &u.nodes {
            total += 2 * i64::from(n.level);
        }
    }
    total
}

fn merges(c: &Content, s: &Visible) -> Vec<Line> {
    let mut options = vec![];
    let mut board = s.team.to_vec();
    for (from, donor) in s.team.iter().enumerate().skip(1) {
        for into in 0..from {
            let base = &s.team[into];
            if !can_fuse(c, base, donor) {
                continue;
            }
            for swap in [false, true] {
                if swap && base.trigger == donor.trigger {
                    continue;
                }
                let t = if swap { donor.trigger } else { base.trigger };
                board[into] = fuse(c, base, donor, t).unwrap();
                let removed = board.remove(from);
                // V3 promotes a reserve on the fuse itself, including when
                // ranking possible fusions before the continuation plays.
                let reserve = s
                    .bench
                    .first()
                    .and_then(Option::as_ref)
                    .filter(|_| c.rules_version >= 3);
                if let Some(u) = reserve {
                    board.push(u.clone());
                }
                let value = strength(c, &board);
                if reserve.is_some() {
                    board.pop();
                }
                board.insert(from, removed);
                board[into] = base.clone();
                options.push((value, from, into, swap));
            }
        }
    }
    options.sort_by_key(|x| std::cmp::Reverse(x.0));
    options
        .into_iter()
        .take(3)
        .map(|(_, from, into, swap)| {
            let mut line = first(Fuse { from, into });
            if swap {
                line.actions.push(SwapTrigger);
            }
            line.actions.push(Seal);
            line
        })
        .collect()
}

fn compatible(team: &[Unit], donor: &Unit) -> Option<usize> {
    if donor.nodes.len() != 1 {
        return None;
    }
    team.iter()
        .enumerate()
        .filter(|(_, u)| {
            u.id != donor.id && u.nodes.iter().any(|n| n.ability == donor.nodes[0].ability)
        })
        .max_by_key(|(_, u)| u.nodes.len())
        .map(|(i, _)| i)
}

fn can_roll(c: &Content, s: &Visible) -> bool {
    s.gold >= c.reroll + c.stack
        && s.offers
            .iter()
            .any(|o| o.as_ref().is_none_or(|o| !o.frozen))
}

fn lines(c: &Content, s: Visible) -> Vec<Line> {
    let mut out = vec![];
    for (offer, o) in s.offers.iter().enumerate() {
        let Some(o) = o else { continue };
        if s.gold >= c.cost && s.team.len() < c.team_size {
            out.push(first(Buy {
                offer,
                place: s.team.len(),
            }));
        }
        if s.gold >= c.stack
            && let Some(into) = compatible(s.team, &o.unit)
        {
            out.push(first(BuyAndStack { offer, into }));
        }
    }
    let bench = s
        .bench
        .iter()
        .enumerate()
        .filter_map(|(i, o)| Some((BENCH + i, o.as_ref()?)));
    if let Some((from, into)) = bench
        .chain(s.team.iter().enumerate().rev())
        .find_map(|(i, u)| Some((i, compatible(s.team, u)?)))
    {
        out.push(first(Stack { from, into }));
    }
    out.extend(merges(c, &s));
    if can_roll(c, &s) {
        out.push(first(Reroll));
    }
    out.push(Line {
        kind: "pass",
        actions: vec![],
        offer: None,
    });
    out
}

fn act(c: &Content, r: &mut Run, a: Action) {
    r.act_with_log(c, &Tower { floors: vec![] }, a, Log::Result)
        .expect("legal shop action");
}

fn buy(c: &Content, s: &Visible) -> Option<Action> {
    if s.team.len() < c.team_size && s.gold >= c.cost {
        let mut team = s.team.to_vec();
        let best = s
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                team.push(o.as_ref()?.unit.clone());
                let value = strength(c, &team);
                team.pop();
                Some((value, i))
            })
            .max();
        if let Some((_, offer)) = best {
            return Some(Buy {
                offer,
                place: s.team.len(),
            });
        }
    }
    if s.gold >= c.stack {
        return s
            .offers
            .iter()
            .enumerate()
            .filter_map(|(offer, o)| {
                let u = &o.as_ref()?.unit;
                let into = compatible(s.team, u)?;
                Some((u.nodes[0].level, offer, into))
            })
            .max()
            .map(|(_, offer, into)| BuyAndStack { offer, into });
    }
    None
}

fn finish(c: &Content, r: &mut Run) {
    let (mut merged, mut rolled) = (false, false);
    loop {
        let s = Visible::from(&*r);
        if c.rules_version < 3
            && s.team.len() < c.team_size
            && let Some(i) = s.bench.iter().position(Option::is_some)
        {
            let to = s.team.len();
            act(
                c,
                r,
                Reorder {
                    from: BENCH + i,
                    to,
                },
            );
        } else if let Some(a) = buy(c, &s) {
            act(c, r, a);
        } else if !merged
            && s.team.len() == c.team_size
            && s.gold >= c.cost
            && s.offers.iter().any(Option::is_some)
            && let Some(line) = merges(c, &s).into_iter().next()
        {
            for a in line.actions {
                act(c, r, a);
            }
            merged = true;
        } else if !rolled && can_roll(c, &s) {
            act(c, r, Reroll);
            rolled = true;
        } else {
            break;
        }
    }
}

struct Score {
    // Each draw crosses two initiatives on floor f with two on floor f+1.
    points: i32,
    now: Vec<i32>,
    gold: f64,
}

impl Score {
    fn delta(&self, other: &Self) -> f64 {
        (self.points - other.points) as f64 * 12.5 / self.now.len() as f64
    }

    fn instant(&self, other: &Self) -> f64 {
        (self.now.iter().sum::<i32>() - other.now.iter().sum::<i32>()) as f64 * 50.
            / self.now.len() as f64
    }
}

// Use the native floor transition for income, battle eligibility, slots,
// frozen offers and new IDs. The empty opponent is an unscored placeholder.
// The actual probability of getting to play floor two is applied below.
fn advance(c: &Content, r: &mut Run, dummy: &Tower, market: u32) {
    r.rng = Rng(market);
    r.lives = c.lives;
    r.act_with_log(c, dummy, StartFight, Log::Result).unwrap();
    debug_assert!(!r.over);
}

fn score(c: &Content, prefix: &Run, dummy: &Tower, line: &Line, panel: &Panel) -> Score {
    let mut score = Score {
        points: 0,
        now: vec![],
        gold: 0.,
    };
    for group in panel.0.chunks(4) {
        let mut r = prefix.clone();
        r.rng = Rng(group[0].rolls);
        if line.kind == "skip" {
            r.offers[line.offer.unwrap()] = None;
        }
        for a in &line.actions {
            act(c, &mut r, a.clone());
        }
        if line.kind != "pass" {
            finish(c, &mut r);
        }
        score.gold += f64::from(r.gold) * group.len() as f64 / panel.0.len() as f64;
        let team = r.team.clone();
        if group[0].later.is_some() {
            advance(c, &mut r, dummy, group[0].market);
            finish(c, &mut r);
        }
        for d in group {
            let w = d.now.wins(c, &team);
            score.now.push(w);
            score.points += if let Some(foe) = &d.later {
                let survived = if prefix.lives == 1 { w } else { 2 };
                2 * w + survived * foe.wins(c, &r.team)
            } else {
                4 * w
            };
        }
    }
    score
}

struct Candidate {
    line: Line,
    screen: i32,
    check: Score,
}

fn leader<'a>(candidates: impl Iterator<Item = &'a Candidate>) -> Option<&'a Candidate> {
    candidates.max_by_key(|x| x.screen)
}

fn counters(
    c: &Content,
    hero: &str,
    a: &mut Audit,
    at: At,
    panel: &Panel,
    buy: &Score,
    skip: &Score,
) {
    use Ability::*;
    let ability = c.hero(hero).unwrap().ability;
    let tags: [(&str, &[Ability]); 9] = [
        ("all", &[]),
        ("fortress", &[Shield]),
        ("berserk", &[Strength]),
        ("grove", &[Treant]),
        ("plague", &[Plague]),
        ("gunline", &[Shot, Split, Ricochet]),
        ("sacrifice", &[Bone, Reanimate]),
        ("lifeblood", &[Grow, Vitality]),
        ("theft", &[Siphon, Rob, Break]),
    ];
    let rows = a.route_counters.entry(ability).or_default();
    for (tag, kit) in tags {
        let mut n = 0;
        let mut diff = 0;
        for (i, d) in panel.0.iter().enumerate() {
            if kit.is_empty()
                || d.now
                    .team
                    .iter()
                    .flat_map(|u| &u.nodes)
                    .any(|x| kit.contains(&x.ability))
            {
                n += 1;
                diff += buy.now[i] - skip.now[i];
            }
        }
        if n > 0 {
            rows.entry(tag)
                .or_default()
                .add(at.start, diff as f64 * 50. / n as f64);
        }
    }
}

pub fn audit(c: &Content, r: &Run, actual: &Action, panels: &[Panel; 2], at: At, a: &mut Audit) {
    a.shops.prefixes += 1;
    let lines = lines(c, r.into());
    if lines.iter().map(|l| l.kind).collect::<BTreeSet<_>>().len() < 3 {
        return;
    }
    a.shops.decisions += 1;
    let selected = class(actual);
    let [screen, check] = panels;
    let mut prefix = r.clone();
    prefix.seed = 0;
    prefix.rng = Rng(0);
    prefix.opponent = Opponent {
        team: vec![],
        origin: Origin {
            strategy: "unused".into(),
            wins: 0,
            losses: 0,
        },
    };
    let dummy = Tower {
        floors: vec![vec![prefix.opponent.clone()]; c.floors],
    };
    let trials: Vec<_> = lines
        .into_iter()
        .map(|line| Candidate {
            screen: score(c, &prefix, &dummy, &line, screen).points,
            check: score(c, &prefix, &dummy, &line, check),
            line,
        })
        .collect();
    let best = |kind| leader(trials.iter().filter(|x| x.line.kind == kind));
    let choices: Vec<_> = KINDS.iter().filter_map(|&k| best(k)).collect();
    let top = choices.iter().map(|x| x.check.points).max().unwrap();
    let tied = choices.iter().filter(|x| x.check.points == top).count();
    a.shops.tied_best += usize::from(tied > 1);
    a.shops.unclassified += usize::from(!choices.iter().any(|x| x.line.kind == selected));
    for kind in KINDS {
        let m = a.actions.entry(kind).or_default();
        let Some(me) = best(kind) else {
            m.best_share_pct.add(at.start, 0.);
            continue;
        };
        let rival = leader(choices.iter().copied().filter(|x| x.line.kind != kind)).unwrap();
        let check_best = choices
            .iter()
            .filter(|x| x.line.kind != kind)
            .max_by_key(|x| x.check.points)
            .unwrap();
        let won = me.check.points == top;
        let pp = me.check.delta(&rival.check);
        m.available += 1;
        m.selected += usize::from(selected == kind);
        m.unselected += usize::from(selected != kind);
        m.candidates += trials.iter().filter(|x| x.line.kind == kind).count();
        m.strict_best += usize::from(won && tied == 1);
        m.tied_best += usize::from(won && tied > 1);
        m.best_share_pct
            .add(at.start, if won { 100. / tied as f64 } else { 0. });
        m.vs_rival.add(at.start, pp);
        m.vs_check_best
            .add(at.start, me.check.delta(&check_best.check));
        m.now_vs_rival.add(at.start, me.check.instant(&rival.check));
        m.remaining_gold_sum += me.check.gold;
        let detail = || {
            json!({"gold":r.gold,"actual":actual,"choice":me.line,"rival":rival.line,
                              "delta_pp":pp,"remaining_gold":me.check.gold,"rival_gold":rival.check.gold})
        };
        if won && tied == 1 {
            a.example(kind, at, detail);
        }
        if (me.line.actions.as_slice() == std::slice::from_ref(actual)
            || (kind == "pass" && *actual == StartFight))
            && pp <= -10.
        {
            a.example("tempting_mistake", at, detail);
        }
    }

    // Skipping one offer preserves the player's full budget. The other
    // offers, including a second copy, remain available to the shopper.
    for (offer, o) in r.offers.iter().enumerate() {
        let Some(o) = o else { continue };
        let candidate = |kind| {
            leader(
                trials
                    .iter()
                    .filter(|x| x.line.offer == Some(offer) && x.line.kind == kind),
            )
        };
        let wide = candidate("wide");
        let stack = candidate("stack");
        if wide.is_none() && stack.is_none() {
            continue;
        }
        let hero = &o.unit.looks[0];
        let skip = score(
            c,
            &prefix,
            &dummy,
            &Line {
                kind: "skip",
                actions: vec![],
                offer: Some(offer),
            },
            check,
        );
        let h = a.heroes.get_mut(hero).unwrap();
        if let Some(x) = stack {
            h.stack_minus_skip.add(at.start, x.check.delta(&skip));
        }
        if let Some(x) = wide {
            let buy = &x.check;
            h.buy_minus_bank
                .add(at.start, buy.delta(&best("pass").unwrap().check));
            h.buy_minus_skip.add(at.start, buy.delta(&skip));
            if let Some(other) = leader(
                trials
                    .iter()
                    .filter(|t| t.line.kind == "wide" && t.line.offer != Some(offer)),
            ) {
                h.buy_minus_other_buy.add(at.start, buy.delta(&other.check));
            }
            if let Some(other) = best("stack") {
                h.buy_minus_stack.add(at.start, buy.delta(&other.check));
            }
            if let Some(other) = best("fuse") {
                h.buy_minus_fuse.add(at.start, buy.delta(&other.check));
            }
            counters(c, hero, a, at, check, buy, &skip);
        }
    }
}

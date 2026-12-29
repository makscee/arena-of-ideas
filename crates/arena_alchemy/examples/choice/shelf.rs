//! Separate opportunity cost from the value of the offers themselves.
//! All conditions face the same fixed original opponents. A fresh tower
//! per library is a separate analysis in theory/pool.py.

use super::*;
use partners::Profile;
use std::collections::{BTreeMap, BTreeSet};

fn shells(c: &Content, colour: Colour) -> Content {
    let mut copy = c.clone();
    let mut listeners = BTreeMap::new();
    let mut verbs = BTreeMap::new();
    for h in &c.heroes {
        if c.abilities[&h.ability].colour != colour {
            continue;
        }
        listeners.entry(h.trigger).or_insert_with(|| {
            let t = quiet_slot(&copy);
            let mut d = c.triggers[&h.trigger].clone();
            d.hear = None;
            copy.triggers.insert(t, d);
            t
        });
        verbs.entry(h.ability).or_insert_with(|| {
            // Use one diagnostic alias per ability to keep stack compatibility
            // and layouts but avoid giving a silent verb a strategy bonus.
            let a = Ability::ALL
                .iter()
                .rev()
                .copied()
                .find(|a| *a >= Ability::Y0 && !copy.abilities.contains_key(a))
                .unwrap();
            let mut d = c.abilities[&h.ability].clone();
            d.acts.clear();
            copy.abilities.insert(a, d);
            a
        });
    }
    for h in &mut copy.heroes {
        if let Some(&v) = verbs.get(&h.ability) {
            h.trigger = listeners[&h.trigger];
            h.ability = v;
        }
    }
    copy.law.probe.mute_colour = Some(colour);
    copy
}

struct Condition {
    group: Option<Colour>,
    mode: &'static str,
    neutral: bool,
    c: Content,
}
#[derive(Default, Serialize)]
struct ResultRow {
    seed: u32,
    mode: &'static str,
    group: Option<Colour>,
    neutral: bool,
    clear: bool,
    fights: usize,
    wins: usize,
    offers: BTreeMap<Colour, usize>,
    purchases: BTreeMap<Colour, usize>,
    late: BTreeSet<Ability>,
    joined: bool,
    plays: usize,
    fixed: usize,
    // All floor-nine tests and wins in each disjoint half of the profile.
    habits: [[[usize; 2]; 2]; 3],
    used_budget: usize,
    late_fights: usize,
}

fn options(c: &Content, groups: &[Colour]) -> Vec<Condition> {
    let mut out = vec![];
    for neutral in [false, true] {
        let mut base = c.clone();
        base.law.probe.no_links = neutral;
        out.push(Condition {
            mode: "all",
            neutral,
            group: None,
            c: base.clone(),
        });
        for &g in groups {
            for (m, mode) in [
                (Shelf::Pass, "pass"),
                (Shelf::Refill, "refill"),
                (Shelf::SameTier, "tier"),
            ] {
                let mut x = base.clone();
                x.law.probe.shelf = Some((g, m));
                out.push(Condition {
                    mode,
                    neutral,
                    group: Some(g),
                    c: x,
                });
            }
            out.push(Condition {
                mode: "shell",
                neutral,
                group: Some(g),
                c: shells(&base, g),
            });
        }
    }
    out
}

fn climb(lab: &Study<'_>, condition: &Condition, profiles: &[Profile], seed: u32) -> ResultRow {
    let c = &condition.c;
    let mut r = Run::new(c, lab.practice, seed);
    let mut bot = Shopper::new(seed, condition.neutral, false);
    let mut row = ResultRow {
        seed,
        group: condition.group,
        mode: condition.mode,
        neutral: condition.neutral,
        ..ResultRow::default()
    };
    let colour = |o: &Offer| c.abilities[&o.unit.nodes[0].ability].colour;
    for d in futures(seed ^ 0x4ab6f1c9, c.floors) {
        if r.over {
            break;
        }
        let floor = r.floor;
        row.fights += 1;
        r.opponent.team.clear();
        r.opponent.origin = Origin {
            wins: 0,
            losses: 0,
            strategy: String::new(),
        };
        for o in r.offers.iter().flatten() {
            *row.offers.entry(colour(o)).or_default() += 1;
        }
        r.rng = Rng(d.roll);
        bot.see(c, &r);
        let actions = bot.plan(c, lab.practice, &r);
        assert_eq!(actions.last(), Some(&Action::StartFight));
        for a in actions {
            if a == Action::StartFight {
                break;
            }
            if let Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } = a {
                let group = colour(r.offers[offer].as_ref().unwrap());
                *row.purchases.entry(group).or_default() += 1;
            }
            r.act_with_log(c, lab.test, a, Log::Result).unwrap();
        }
        r.validate(c).unwrap();
        if floor == 9 {
            let pool = &lab.check.floors[8];
            let mut check = Rng(d.check);
            for (o, tag) in pool.iter().zip(profiles) {
                let x = check.draw() & !1;
                for initiative in [x, x | 1] {
                    let f = fight(c, &r.team, &o.team, initiative, Log::Result);
                    let w = usize::from(f.winner == Winner::A);
                    row.fixed += w;
                    row.plays += 1;
                    for (i, &hot) in tag.habits.iter().enumerate() {
                        let group = &mut row.habits[i][usize::from(hot)];
                        group[0] += 1;
                        group[1] += w;
                    }
                }
            }
        }
        r.opponent = lab.test.pick(floor, &mut Rng(d.opponent)).clone();
        r.rng = Rng(d.fight);
        let log = if floor >= 7 { Log::Full } else { Log::Result };
        let f = r
            .act_with_log(c, lab.test, Action::StartFight, log)
            .unwrap()
            .unwrap();
        row.wins += usize::from(f.winner == Winner::A);
        if floor >= 7 {
            row.late_fights += 1;
            row.used_budget += usize::from(f.spent);
            for e in f.events {
                match e.kind {
                    EventKind::Summon { unit, .. } => row.joined |= unit.starts_with('A'),
                    EventKind::Node {
                        unit,
                        targets,
                        ability,
                        fizzle: false,
                        ..
                    } => {
                        if unit.starts_with('A') && !targets.is_empty() {
                            row.late.insert(ability);
                        }
                        row.joined |= targets.iter().any(|t| {
                            t.unit.starts_with('A') && matches!(t.effect, Change::Summon { .. })
                        });
                    }
                    _ => (),
                }
            }
        }
    }
    row.clear = r.won;
    row
}

pub(super) fn sample(
    lab: &Study<'_>,
    groups: &[Colour],
    seed: u32,
    count: usize,
    threads: usize,
    out: &mut impl Write,
) {
    let cases = options(lab.content, groups);
    let ratings = partners::profiles(lab);
    for jobs in (0..count * cases.len()).collect::<Vec<_>>().chunks(48) {
        let tested = parallel_map(jobs, threads, |&i| {
            climb(
                lab,
                &cases[i % cases.len()],
                &ratings[8],
                seed + (i / cases.len()) as u32,
            )
        });
        for row in tested {
            line(out, &row);
        }
        out.flush().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_preserves_every_other_draw_and_refills_with_legal_tiers() {
        let c = Content::default();
        let t = Tower::default();
        for condition in options(&c, &[Colour::Pink]) {
            if condition.neutral || condition.group.is_none() {
                continue;
            }
            let mut seen = 0;
            for seed in 1..25 {
                let mut normal = Run::new(&c, &t, seed);
                let mut other = Run::new(&condition.c, &t, seed);
                for i in 0..10 {
                    assert_eq!(normal.rng, other.rng);
                    for (left, right) in normal.offers.iter().zip(&other.offers) {
                        let a = left.as_ref().unwrap();
                        let name = &a.unit.looks[0];
                        let before = c.hero(name).unwrap();
                        if c.abilities[&before.ability].colour != Colour::Pink {
                            assert_eq!(left, right);
                            continue;
                        }
                        seen += 1;
                        if condition.mode == "pass" {
                            assert!(right.is_none());
                            continue;
                        }
                        let b = right.as_ref().unwrap();
                        assert_eq!(a.unit.id, b.unit.id);
                        let after = c.hero(&b.unit.looks[0]).unwrap();
                        if condition.mode == "shell" {
                            assert_eq!(before, after);
                            assert_eq!(a.unit.p, b.unit.p);
                            assert_eq!(a.unit.hp, b.unit.hp);
                            assert_eq!(a.unit.nodes[0].level, b.unit.nodes[0].level);
                            assert!(b.unit.trigger >= Trigger::X0);
                            assert!(b.unit.nodes[0].ability >= Ability::Y0);
                        } else {
                            assert_ne!(c.abilities[&after.ability].colour, Colour::Pink);
                            if condition.mode == "tier" {
                                assert_eq!(before.tier, after.tier);
                            }
                        }
                    }
                    if i < 9 {
                        for (x, r) in [(&c, &mut normal), (&condition.c, &mut other)] {
                            r.floor += 1;
                            r.gold = 7;
                            r.act(x, &t, Action::Reroll).unwrap();
                        }
                    }
                }
            }
            assert!(seen > 20);
        }
    }
    #[test]
    fn a_shell_can_stack_without_muting_the_enemy_or_either_body() {
        let c = Content::default();
        let x = shells(&c, Colour::Pink);
        let create = |h: &str, i| make(&x, i, x.hero(h).unwrap());
        let keeper = create("Keeper", 1);
        let stronger = stack(&keeper, &create("Guardian", 2)).unwrap();
        assert_eq!(stronger.nodes[0].level, 8);
        let f = fight(
            &x,
            &[stronger],
            &[make(&c, 1, c.hero("Keeper").unwrap())],
            46,
            Log::Full,
        );
        assert_eq!(f.stats[0].triggers, 0);
        assert!(f.stats[1].triggers > 0);
        assert_eq!(x.law.probe.no_links, c.law.probe.no_links);
    }
}

//! Separate from the historical one-edit estimates. Compare the deployed unit
//! with a reachable layout, first choosing by screen score only. Check actual
//! targets and useful effects on disjoint opponents, without renominating.
use super::*;

#[derive(Default, Serialize)]
pub struct Summary {
    options: usize,
    nominated: usize,
    wrong_side: usize,
    inactive: usize,
    verified: usize,
    screened: Margin,
    swing10: usize,
    swing10_pct: Margin,
    better10: usize,
    worse10: usize,
    context_pairs: usize,
    context_rejected: usize,
    context_ties: usize,
    context_flips: usize,
    context_flips10: usize,
    context_flip_pct: Margin,
}

#[derive(Clone)]
struct Layout {
    unit: Unit,
    swap_at: Option<usize>,
    moves: Vec<Action>,
}

fn plausible(c: &Content, u: &Unit) -> bool {
    build::aligned(c, u)
        && !u.nodes.iter().any(|n| {
            u.trigger == Trigger::Start && u.reach(c, n.parent, n.dir).who == Target::Source
        })
}

// Enumerate two drags from either the deployed layout or the alternate seal.
// Intermediate arrangements may need repair before combat. Never take a
// trigger from an earlier, closed fusion. Stacking after a seal edits levels
// only, so carry those levels by stable key across the alternate trigger.
fn alternatives(c: &Content, u: &Unit, i: usize, (other, seal): (&Unit, usize)) -> Vec<Layout> {
    let mut layouts = vec![Layout {
        unit: u.clone(),
        swap_at: None,
        moves: vec![],
    }];
    if other.trigger != u.trigger {
        let mut v = other.clone();
        for n in &mut v.nodes {
            n.level = u.nodes.iter().find(|x| x.key == n.key).unwrap().level;
        }
        layouts.push(Layout {
            unit: v,
            swap_at: Some(seal),
            moves: vec![],
        });
    }
    let identity = |v: &Unit| {
        (
            v.trigger,
            v.nodes
                .iter()
                .map(|n| (n.key, n.parent, n.dir))
                .collect::<Vec<_>>(),
        )
    };
    let mut seen: BTreeSet<_> = layouts.iter().map(|x| identity(&x.unit)).collect();
    let mut index = 0;
    while index < layouts.len() && layouts[index].moves.len() < 2 {
        let path = layouts[index].clone();
        index += 1;
        for node in &path.unit.nodes {
            let key = node.key;
            let bare = path.unit.without(c, key).unwrap();
            let arrows = bare.open(c).into_iter().map(|a| Place::Arrow {
                from: a.from,
                dir: a.dir,
            });
            for to in arrows.chain(bare.nodes.iter().map(|n| Place::Before(n.key))) {
                let v = path.unit.move_ability(c, key, to).unwrap();
                if seen.insert(identity(&v)) {
                    let mut moves = path.moves.clone();
                    moves.push(Action::MoveAbility { unit: i, key, to });
                    layouts.push(Layout {
                        unit: v,
                        swap_at: path.swap_at,
                        moves,
                    });
                }
            }
        }
    }
    layouts
        .into_iter()
        .skip(1)
        .filter(|x| plausible(c, &x.unit))
        .collect()
}

#[derive(Default)]
struct Observations {
    wins: i32,
    wrong: bool,
    inactive: bool,
}

// Check both versions on every held-out draw. A nominally aligned Source
// can be an ally after friendly fire. A completely idle node cannot justify
// a win swing. An empty conversion and an unlanded hit don't count.
fn observe(c: &Content, team: &[Unit], i: usize, check: &Panel) -> Observations {
    let mut out = Observations::default();
    let id = format!("A{}", i + 1);
    let mut seen = vec![false; team[i].nodes.len()];
    // With no Source (including inherited Same), every resolved target
    // has a fixed team. Once all nodes have landed, later draws still score
    // both initiatives but need no further event allocation.
    let conditional = team[i]
        .nodes
        .iter()
        .any(|n| team[i].reach(c, n.parent, n.dir).who == Target::Source);
    for d in &check.0 {
        for seed in [d.now.seed, d.now.seed | 1] {
            let log = if conditional || seen.contains(&false) {
                Log::Full
            } else {
                Log::Result
            };
            let f = fight(c, team, d.now.team, seed, log);
            out.wins += i32::from(f.winner == Winner::A);
            for e in &f.events {
                let EventKind::Node {
                    unit,
                    node,
                    ability,
                    targets,
                    fizzle: false,
                    ..
                } = &e.kind
                else {
                    continue;
                };
                if unit != &id {
                    continue;
                }
                for t in targets {
                    if target::landed(&f, e, unit, *node, t) {
                        if target::right_side(c, *ability, &t.unit) {
                            seen[*node] = true;
                        } else {
                            out.wrong = true;
                        }
                    }
                }
            }
        }
    }
    out.inactive = seen.contains(&false);
    out
}

pub(super) fn pair(
    c: &Content,
    team: &mut [Unit],
    i: usize,
    alt: &Unit,
    check: &Panel,
) -> (f64, bool, bool) {
    let actual = observe(c, team, i, check);
    let original = std::mem::replace(&mut team[i], alt.clone());
    let other = observe(c, team, i, check);
    team[i] = original;
    (
        check.pp(other.wins - actual.wins),
        actual.wrong || other.wrong,
        actual.inactive || other.inactive,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn audit(
    c: &Content,
    team: &mut [Unit],
    i: usize,
    seal: (&Unit, usize),
    panels: &[Panel; 2],
    base: [i32; 2],
    at: At,
    a: &mut Audit,
) {
    let [screen, check] = panels;
    let original = team[i].clone();
    let mut winner = None;
    let s = &mut a.building.sensible;
    if plausible(c, &original) {
        for path in alternatives(c, &original, i, seal) {
            s.options += 1;
            team[i] = path.unit.clone();
            let diff = screen.score(c, team) - base[0];
            if winner
                .as_ref()
                .is_none_or(|(prev, _): &(i32, Layout)| diff.abs() > prev.abs())
            {
                winner = Some((diff, path));
            }
        }
    }
    team[i] = original.clone();
    let Some((screen_diff, choice)) = winner else {
        s.swing10_pct.add(at.start, 0.);
        return;
    };
    s.nominated += 1;
    let (pp, wrong, inactive) = pair(c, team, i, &choice.unit, check);
    s.wrong_side += usize::from(wrong);
    s.inactive += usize::from(inactive);
    if wrong || inactive {
        s.swing10_pct.add(at.start, 0.);
        return;
    }
    s.verified += 1;
    s.screened.add(at.start, pp);
    let swing = pp.abs() >= 10. && pp * f64::from(screen_diff) > 0.;
    s.swing10 += usize::from(swing);
    s.better10 += usize::from(swing && pp > 0.);
    s.worse10 += usize::from(swing && pp < 0.);
    s.swing10_pct.add(at.start, if swing { 100. } else { 0. });
    let mut context = None;
    if team.len() >= 2 {
        let j = if i == 0 { 1 } else { i - 1 };
        team.swap(i, j);
        let (after, bad, idle) = pair(c, team, j, &choice.unit, check);
        team.swap(i, j);
        if bad || idle {
            s.context_rejected += 1;
        } else {
            let flip = pp * after < 0.;
            let strong = flip && pp.abs().min(after.abs()) >= 10.;
            s.context_pairs += 1;
            s.context_ties += usize::from(pp * after == 0.);
            s.context_flips += usize::from(flip);
            s.context_flips10 += usize::from(strong);
            s.context_flip_pct
                .add(at.start, if flip { 100. } else { 0. });
            if strong {
                context = Some((Action::Reorder { from: i, to: j }, after));
            }
        }
    }
    let detail = || {
        json!({
            "unit":i,"heroes":original.looks,"swap_before_seal":choice.swap_at,
            "moves":choice.moves,"alternative":choice.unit,"screen_pp":screen.pp(screen_diff),
            "delta_pp":pp,"context":context
        })
    };
    if swing {
        a.example(
            if pp > 0. {
                "sensible_better"
            } else {
                "sensible_worse"
            },
            at,
            detail,
        );
    }
    if context.is_some() {
        a.example("sensible_context_flip", at, detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ability::*;
    use Side::*;

    fn solo(c: &Content, key: u32, t: Trigger, a: Ability, d: Side) -> Unit {
        let h = c.heroes.iter().find(|h| h.ability == a).unwrap();
        let mut u = make(c, key, h);
        u.battles = 1;
        u.trigger = t;
        u.hp = 50;
        u.nodes[0].dir = d;
        u.validate(c).unwrap();
        u
    }

    fn rules() -> Content {
        Content::load_trial(include_str!(
            "../../../../alchemy/first-pool/frozen/weave-90.json"
        ))
        .unwrap()
    }

    #[test]
    fn nominal_source_alignment_can_still_damage_a_friend() {
        let c = rules();
        let mut t = Tower::placeholder(&c);
        for row in &mut t.floors {
            row[0].team = vec![solo(&c, 4, Trigger::Start, Strength, Up)];
            let mut other = row[0].clone();
            other.origin.strategy = "other".into();
            row.push(other);
        }
        let check = &Bank::new(&t).unwrap().panels(88, 3, 1)[1];
        let team = [
            solo(&c, 2, Trigger::Start, Shot, Left),
            // The enemy strikes only the front. The rear listener takes
            // damage from the other player unit, so its Source is friendly.
            solo(&c, 1, Trigger::Taken, Shot, Right),
        ];
        assert!(build::aligned(&c, &team[1]));
        assert!(observe(&c, &team, 1, check).wrong);
        let empty = [solo(&c, 3, Trigger::Start, Break, Up)];
        assert!(observe(&c, &empty, 0, check).inactive);
    }

    #[test]
    fn alternate_trigger_uses_actual_swap_then_reachable_drags_and_preserves_stacks() {
        let c = rules();
        let a = solo(&c, 1, Trigger::Start, Shot, Right);
        let b = solo(&c, 2, Trigger::Dealt, Strength, Left);
        let base = fuse(&c, &a, &b, a.trigger).unwrap();
        let other = base
            .swap(&c, &fuse(&c, &a, &b, b.trigger).unwrap(), &[])
            .unwrap();
        let donor = solo(&c, 3, Trigger::Start, Shot, Right);
        let deployed = stack(&base, &donor).unwrap();
        let paths = alternatives(&c, &deployed, 0, (&other, 42));
        assert!(paths.iter().any(|x| x.swap_at == Some(42)));
        assert!(paths.iter().any(|x| x.moves.len() == 2));
        for path in paths {
            let mut u = if path.swap_at.is_some() {
                stack(&other, &donor).unwrap()
            } else {
                deployed.clone()
            };
            for m in path.moves {
                let Action::MoveAbility { key, to, .. } = m else {
                    unreachable!()
                };
                u = u.move_ability(&c, key, to).unwrap();
            }
            assert_eq!(u, path.unit);
            u.validate(&c).unwrap();
            assert!(plausible(&c, &u));
        }
    }
}

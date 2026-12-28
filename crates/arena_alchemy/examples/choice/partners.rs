//! Offline mechanism checks. First replay a purchase exactly. Only after the
//! team has been selected, rematch with its sources and listeners muted.
//! The shopper cannot see these results or enemy profiles.
use super::*;
use serde_json::{Value, json};

pub(super) struct Board {
    pub floor: usize,
    pub team: Vec<Unit>,
    pub key: u32,
    pub owner: Option<Trigger>,
    pub seed: u32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Profile {
    pub(super) band: usize,
    // At least half of independent games actually summoned / shielded /
    // survived a hit on the current front. Classify before the test game.
    pub(super) habits: [bool; 3],
}
fn habits(f: &Fight) -> [bool; 3] {
    let (mut joins, mut shields, mut front) = (false, false, false);
    for e in &f.events {
        match &e.kind {
            EventKind::Summon { unit, .. } => joins |= unit.starts_with('B'),
            EventKind::Node { targets, .. } => {
                for t in targets.iter().filter(|t| t.unit.starts_with('B')) {
                    joins |= matches!(t.effect, Change::Summon { .. });
                    shields |= matches!(t.effect,Change::Shield{shield} if shield>0);
                }
            }
            EventKind::Slam { kind, hits } if kind != "plague" => {
                front |= hits.iter().any(|h| {
                    h.total > 0
                        && h.unit.starts_with('B')
                        && e.after
                            .get(&h.unit)
                            .is_some_and(|s| s.rank == 0 && s.hp > 0)
                });
            }
            _ => (),
        }
    }
    [joins, shields, front]
}

pub(super) fn profiles(lab: &Study<'_>) -> Vec<Vec<Profile>> {
    lab.check
        .floors
        .iter()
        .enumerate()
        .map(|(i, floor)| {
            let training = &lab.practice.floors[i];
            let sample = record::panel(training.len(), 16, 15034117 + i as u32 * 717);
            let tests = 2 * sample.len();
            floor
                .iter()
                .map(|b| {
                    let mut wins = 0;
                    let mut seen = [0usize; 3];
                    for &(j, s) in &sample {
                        for x in [s, s | 1] {
                            let f = fight(lab.content, &training[j].team, &b.team, x, Log::Full);
                            wins += usize::from(f.winner == Winner::B);
                            for (n, v) in seen.iter_mut().zip(habits(&f)) {
                                *n += usize::from(v);
                            }
                        }
                    }
                    Profile {
                        band: usize::from(wins * 3 >= tests) + usize::from(wins * 3 >= tests * 2),
                        habits: seen.map(|v| v * 2 >= tests),
                    }
                })
                .collect()
        })
        .collect()
}

#[derive(Default, Clone, Copy)]
struct Game {
    win: i32,
    capped: bool,
    fired: [i32; 7],
    done: [i32; 7],
}
type Opponents<'a> = Vec<(&'a [Unit], u32, Profile)>;
fn against<'a>(
    pool: &'a [Opponent],
    n: usize,
    seed: u32,
    profiles: Option<&[Profile]>,
) -> Opponents<'a> {
    let mut list = Vec::new();
    for (i, s) in record::panel(pool.len(), n, seed) {
        for x in [s, s | 1] {
            list.push((
                pool[i].team.as_slice(),
                x,
                profiles.map(|p| p[i]).unwrap_or_default(),
            ));
        }
    }
    list
}
fn play(c: &Content, team: &[Unit], tests: &Opponents<'_>) -> Vec<Game> {
    tests
        .iter()
        .map(|(b, x, _)| {
            let f = fight(c, team, b, *x, Log::Result);
            let mut a = Game {
                win: i32::from(f.winner == Winner::A),
                capped: f.spent,
                ..Game::default()
            };
            for (i, t) in f.stats.iter().take(team.len()).enumerate() {
                a.fired[i] = t.triggers as i32;
                a.done[i] = t.completed_nodes as i32;
            }
            a
        })
        .collect()
}

fn wins(data: &[Game]) -> i32 {
    data.iter().map(|t| t.win).sum()
}

fn author<'a>(c: &Content, u: &'a Unit, a: Ability) -> &'a str {
    // A unit has at most one node of a given colour. A later stack does
    // not supply a new node or portrait.
    u.looks
        .iter()
        .find(|h| c.hero(h).unwrap().ability == a)
        .unwrap()
}

fn listener<'a>(c: &Content, u: &'a Unit) -> Option<&'a str> {
    let mut people = u
        .looks
        .iter()
        .filter(|h| c.hero(h).unwrap().trigger == u.trigger);
    let first = people.next()?;
    people.next().is_none().then_some(first)
}

#[derive(Serialize)]
struct LinkTest<'a> {
    incoming: bool,
    same: bool,
    source: &'a str,
    ability: Ability,
    receiver: Option<&'a str>,
    trigger: Trigger,
    no_source: i32,
    no_trigger: i32,
    neither: i32,
    rescued: usize,
    redundant: usize,
    lost_both: usize,
    fired: i32,
    completed: i32,
    fewer_others: i32,
    cap_loss: usize,
}

// Y11, Y01, Y10 and Y00. The source loses its action and keeps its
// incoming number and level. The listener loses the whole trigger.
// No reserve, position, opponent or initiative changes within a comparison.
fn link<'a>(
    c: &Content,
    team: &'a [Unit],
    from: usize,
    to: usize,
    node: &Node,
    incoming: bool,
    y: [&[Game]; 4],
) -> LinkTest<'a> {
    let [live, no_node, no_trigger, both] = y;
    let mut out = LinkTest {
        incoming,
        same: from == to,
        source: author(c, &team[from], node.ability),
        ability: node.ability,
        receiver: listener(c, &team[to]),
        trigger: team[to].trigger,
        no_source: wins(no_node),
        no_trigger: wins(no_trigger),
        neither: wins(both),
        rescued: 0,
        redundant: 0,
        lost_both: 0,
        fired: 0,
        completed: 0,
        fewer_others: 0,
        cap_loss: 0,
    };
    for k in 0..live.len() {
        let (a, b, t, z) = (live[k], no_node[k], no_trigger[k], both[k]);
        out.rescued += usize::from((a.win, b.win, t.win, z.win) == (1, 0, 0, 0));
        out.redundant += usize::from((a.win, b.win, t.win, z.win) == (1, 1, 1, 0));
        out.lost_both += usize::from((a.win, b.win, t.win, z.win) == (0, 1, 1, 1));
        out.fired += a.fired[to] - b.fired[to];
        out.completed += a.done[to] - b.done[to];
        let other = |g: &Game| g.done.iter().sum::<i32>() - g.done[to];
        let fewer = a.capped && other(&a) < other(&t);
        out.fewer_others += i32::from(fewer);
        out.cap_loss += usize::from(fewer && a.win < t.win);
    }
    out
}

fn control(
    c: &Content,
    team: &[Unit],
    to: usize,
    hero: &str,
    tests: &Opponents<'_>,
    off: &[Game],
) -> Option<Value> {
    let supplier = match (hero, team[to].trigger) {
        ("Guardian", Trigger::Ashield) => "Keeper",
        ("Ritualist", Trigger::Asummon) => "Planter",
        _ => return None,
    };
    if c.law.pipe {
        return None;
    }
    let mut mask = 0u8;
    for (i, u) in team.iter().enumerate() {
        if i != to && u.looks.iter().any(|n| n == supplier) {
            mask |= 1 << i;
        }
    }
    let mut gated = c.clone();
    gated.law.probe.limit_sources = Some((to, mask));
    let g = play(&gated, team, tests);
    let fires = g.iter().filter(|v| v.fired[to] > 0).count();
    if mask == 0 {
        assert_eq!(fires, 0);
        assert!(g.iter().zip(off).all(|(a, b)| a.win == b.win));
    }
    Some(json!({"supplier":supplier,"present":mask!=0,"fires":fires,
                "gain":wins(&g)-wins(off)}))
}

// Try swapping with every other position. Training is on the independent
// practice field only. Keep the original in a tie. Test the chosen order
// on the same hidden panel as the unmodified board.
fn position(lab: &Study<'_>, b: &Board, i: usize, tests: &Opponents<'_>, live: &[Game]) -> Value {
    let practice = against(
        &lab.practice.floors[b.floor - 1],
        12,
        b.seed ^ 0x7f55_cf33,
        None,
    );
    let mut best = wins(&play(lab.content, &b.team, &practice));
    let mut target = i;
    let mut swapped = b.team.clone();
    for j in 0..b.team.len() {
        if j == i {
            continue;
        }
        swapped.swap(i, j);
        let score = wins(&play(lab.content, &swapped, &practice));
        swapped.swap(i, j);
        if score > best {
            best = score;
            target = j;
        }
    }
    swapped.swap(i, target);
    let lift = if i == target {
        0
    } else {
        wins(&play(lab.content, &swapped, tests)) - wins(live)
    };
    json!({"from":i,"to":target,"gain":lift})
}

fn study(lab: &Study<'_>, b: &Board, hero: &str, panel: usize, profiles: &[Profile]) -> Value {
    let team = &b.team;
    let mut c = lab.content.clone();
    c.law.probe.count_nodes = true;
    let tests = against(
        &lab.check.floors[b.floor - 1],
        panel,
        b.seed,
        Some(profiles),
    );
    let live = play(&c, team, &tests);
    let mut edges = Vec::new();
    let mut gated = None;
    let mut heard = None;
    let mut moved = None;
    let idx = team
        .iter()
        .position(|u| u.nodes.iter().any(|n| n.key == b.key));
    let mut alone = live.clone();
    let mut payload = live.clone();
    let mut quiet = live.clone();
    if let Some(i) = idx {
        let retained = Some(team[i].trigger) == b.owner;
        if retained {
            heard = Some(live.iter().filter(|v| v.fired[i] > 0).count());
        }
        moved = Some(position(lab, b, i, &tests, &live));
        let mut mute = c.clone();
        mute.law.probe.omit_node = Some(b.key);
        payload = play(&mute, team, &tests);
        quiet = payload.clone();
        for (j, receiver) in team.iter().enumerate() {
            let mine = j == i && retained;
            let mut muted_c = muted(&c, lab.quiet, receiver.trigger);
            let mut no = team.clone();
            no[j].trigger = lab.quiet;
            let off = play(&muted_c, &no, &tests);
            if mine {
                alone = off.clone();
                gated = control(&c, team, j, hero, &tests, &off);
                muted_c.law.probe.omit_node = Some(b.key);
                quiet = play(&muted_c, &no, &tests);
            }
            for (s, u) in team.iter().enumerate() {
                for node in &u.nodes {
                    // In: who raises the value of my original trigger?
                    // Out: whose trigger gets more from my original action?
                    if mine == (node.key == b.key) {
                        continue;
                    }
                    muted_c.law.probe.omit_node = Some(node.key);
                    let neither = play(&muted_c, &no, &tests);
                    let no_src;
                    let scores = if mine {
                        mute.law.probe.omit_node = Some(node.key);
                        no_src = play(&mute, team, &tests);
                        &no_src
                    } else {
                        &payload
                    };
                    edges.push(link(
                        &c,
                        team,
                        s,
                        j,
                        node,
                        mine,
                        [&live, scores, &off, &neither],
                    ));
                }
            }
        }
    }
    // Enemy profiles use independent battles against the practice tower.
    // Preserve floor and opponent-strength band for matched comparisons.
    let mut strata = std::collections::BTreeMap::new();
    for (k, (_, _, p)) in tests.iter().enumerate() {
        let key = p.band * 8
            + usize::from(p.habits[0])
            + 2 * usize::from(p.habits[1])
            + 4 * usize::from(p.habits[2]);
        let cell = strata.entry(key).or_insert([0i32; 5]);
        cell[0] += 1;
        cell[1] += live[k].win;
        cell[2] += live[k].win - quiet[k].win;
        cell[3] += live[k].win - alone[k].win;
        cell[4] += live[k].win - payload[k].win;
    }
    json!({"floor":b.floor,"n":tests.len(),"wins":wins(&live),"node":wins(&live)-wins(&payload),
           "listener":wins(&live)-wins(&alone),"together":wins(&live)-wins(&quiet),
           "heard":heard,"edges":edges,"control":gated,"position":moved,"strata":strata})
}

pub(super) fn evaluate(lab: &Study<'_>, s: &Snapshot, j: &Job, fields: &[Vec<Profile>]) -> Value {
    let hero = &s.run.offers[j.slot].as_ref().unwrap().unit.looks[0];
    let draws = futures(Rng(j.seed).draw(), lab.content.floors);
    let request = Job {
        trace: true,
        story: false,
        short: false,
        panel: 0,
        ..j.clone()
    };
    let run = lab.play(s, &request, Arm::Buy, &draws).unwrap();
    let trials: Vec<_> = run
        .boards
        .iter()
        .map(|b| study(lab, b, hero, j.panel, &fields[b.floor - 1]))
        .collect();
    json!({"index":j.index,"slot":j.slot,"hero":hero,"run":s.run.seed,"seed":j.seed,
           "turns":run.turns,"trials":trials})
}

//! Restrict by visible suppliers, never by whether a listener fires or wins.
//! Each trigger can choose its own order. Also play both in the one order
//! that performed best on average against the separate training panel.
use super::*;

#[derive(Clone, Copy, Serialize, Default)]
struct Outcomes {
    wins: u64,
    heard: u64,
    turns: u32,
    times: u32,
    others: u32,
    first: u32,
    dropped: u32,
    late: u32,
    front_moves: u32,
    front_lives: u64,
    turn_damage: u64,
}
impl Outcomes {
    fn add(&mut self, f: &Fight, slot: usize, k: usize) {
        assert!(k < 64);
        self.wins |= u64::from(f.winner == Winner::A) << k;
        self.heard |= u64::from(f.stats[slot].triggers != 0) << k;
        self.turns += f.turns;
        self.times += f.stats[slot].triggers;
        self.others += f
            .stats
            .iter()
            .enumerate()
            .filter(|(i, s)| s.side == 0 && *i != slot)
            .map(|(_, s)| s.triggers)
            .sum::<u32>();
        if f.events.is_empty() {
            return;
        }
        let listener = format!("A{}", slot + 1);
        let mut alive = true;
        let mut early = false;
        for e in f.events.iter().take_while(|e| e.turn <= 1) {
            match &e.kind {
                EventKind::Trigger { unit, .. } if unit == &listener => early = true,
                EventKind::Spent { dropped } => {
                    self.dropped += dropped.iter().filter(|p| p.starts_with('A')).count() as u32;
                }
                EventKind::Death { unit, .. } if unit == "A1" => alive = false,
                EventKind::Node { unit, targets, .. } if unit == &listener => {
                    self.front_moves += targets
                        .iter()
                        .filter(|z| {
                            z.unit == listener && matches!(z.effect, Change::Shift { rank: 0 })
                        })
                        .count() as u32;
                }
                EventKind::Slam { hits, .. } => {
                    self.turn_damage += hits
                        .iter()
                        .filter(|h| h.unit.starts_with('B'))
                        .map(|h| u64::from(h.lost))
                        .sum::<u64>();
                }
                _ => {}
            }
        }
        self.first += u32::from(early);
        self.late += u32::from(!early && f.stats[slot].triggers > 0);
        self.front_lives |= u64::from(alive) << k;
    }
}

#[derive(Serialize)]
struct Choice {
    order: Vec<usize>,
    a: Outcomes,
    b: Outcomes,
    mute: Outcomes,
    // Same exact formation and attacks with voluntary movement removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    stay: Option<[Outcomes; 2]>,
}

#[derive(Serialize)]
pub(super) struct Study {
    seed: u32,
    allies: Vec<String>,
    fights: usize,
    // Both in the joint order, then both in A's order and both in B's order.
    layouts: [Choice; 3],
}

fn place(r: &Run, p: &[usize]) -> Vec<Unit> {
    p.iter().map(|&i| r.team[i].clone()).collect()
}

pub(super) fn prefer(c: &Content, train: &Tower, pair: &[Run; 2], plan: &Plan) -> [usize; 3] {
    assert_eq!(plan.layout.len(), 120);
    let mut high = [(0, 0); 3];
    for (j, p) in plan.layout.iter().enumerate() {
        let w: [usize; 2] = std::array::from_fn(|a| {
            let team = place(&pair[a], p);
            let mut n = 0;
            for (i, foe) in train.floors[3].iter().enumerate() {
                for coin in [0, 1] {
                    let s = 7_050_000 + i as u32 * 2 + coin;
                    n +=
                        usize::from(fight(c, &team, &foe.team, s, Log::Result).winner == Winner::A);
                }
            }
            n
        });
        for (i, v) in [w[0] + w[1], w[0], w[1]].into_iter().enumerate() {
            if v > high[i].0 {
                high[i] = (v, j);
            }
        }
    }
    high.map(|(_, j)| j)
}

pub(super) fn trial(
    c: &Content,
    train: &Tower,
    t: &Tower,
    seed: u32,
    plan: &Plan,
    require_both: bool,
) -> Option<Study> {
    let (pair, allies, _) = paired_seals(c, train, t, seed, true)?;
    let names = |x: &str, y: &str| allies.iter().any(|a| a == x || a == y);
    if require_both && (!names("Physician", "Bat") || !names("Injector", "Virus")) {
        return None;
    }
    let selected = prefer(c, train, &pair, plan);
    let mut content = c.clone();
    let quiet = Trigger::X23;
    assert!(!content.triggers.contains_key(&quiet));
    content
        .triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let fights = 2 * t.floors[3].len();
    let mut still = content.clone();
    let mut motion = false;
    for k in [Ability::Y21, Ability::Y22] {
        let a = &mut still.abilities.get_mut(&k).unwrap().acts;
        let n = a.len();
        a.retain(|v| !matches!(v.verb, Verb::Advance | Verb::Retreat));
        motion |= n != a.len();
        assert!(!a.is_empty());
    }
    let layouts = std::array::from_fn(|which| {
        let j = selected[which];
        let order = plan.layout[j].clone();
        let pos = order.iter().position(|&i| i == 1).unwrap();
        let mut a = place(&pair[0], &order);
        let b = place(&pair[1], &order);
        a[pos].trigger = Trigger::X21;
        assert_eq!(a, b);
        let score = |config: &Content, trigger| {
            let mut team = a.clone();
            team[pos].trigger = trigger;
            let mut record = Outcomes::default();
            for (i, foe) in t.floors[3].iter().enumerate() {
                for coin in [0, 1] {
                    let s = seed.wrapping_mul(273).wrapping_add(i as u32 * 2) & !1;
                    let log = if which == 0 { Log::Full } else { Log::Result };
                    let f = fight(config, &team, &foe.team, s | coin, log);
                    record.add(&f, pos, 2 * i + coin as usize);
                }
            }
            record
        };
        let mute = score(&content, quiet);
        assert_eq!(mute.heard, 0);
        Choice {
            order,
            a: score(&content, Trigger::X20),
            b: score(&content, Trigger::X21),
            mute,
            stay: (motion && which == 0)
                .then(|| [score(&still, Trigger::X20), score(&still, Trigger::X21)]),
        }
    });
    Some(Study {
        seed,
        allies,
        fights,
        layouts,
    })
}

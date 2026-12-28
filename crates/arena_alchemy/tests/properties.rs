use arena_alchemy::*;

fn random_team(c: &Content, r: &mut Rng, extreme: bool) -> Vec<Unit> {
    (0..=r.index(c.max_side))
        .map(|i| {
            let id = i as u32 * 100;
            let mut u = make(c, id, &c.heroes[r.index(c.heroes.len())]);
            for k in 1..=r.index(7) {
                let mut v = make(c, id + k as u32, &c.heroes[r.index(c.heroes.len())]);
                u.battles = 1;
                v.battles = 1;
                if can_fuse(c, &u, &v) {
                    let t = if r.index(2) == 0 {
                        u.trigger
                    } else {
                        v.trigger
                    };
                    u = fuse(c, &u, &v, t).unwrap()
                }
            }
            if extreme {
                u.hp = CAP;
                u.p = if r.index(2) == 0 { CAP } else { 0 };
                for n in &mut u.nodes {
                    n.level = CAP
                }
            }
            u.validate(c).unwrap();
            u
        })
        .collect()
}
#[test]
fn fights_end_repeat_mirror_and_obey_caps() {
    let mut c = Content::default();
    let mut r = Rng(620);
    let lethal_turn = c.fatigue_turn - 1 + 100u32.div_ceil(c.fatigue_percent);
    for i in 0..1024 {
        c.budget = 1 + r.index(15) as u32;
        let a = random_team(&c, &mut r, i % 7 == 0);
        let b = random_team(&c, &mut r, i % 7 == 0);
        let seed = r.draw();
        let mut f = fight(&c, &a, &b, seed, Log::Full);
        assert!(f.turns <= lethal_turn);
        assert_eq!(f, fight(&c, &a, &b, seed, Log::Full));
        let mut used = vec![0; f.turns as usize];
        for (index, e) in f.events.iter().enumerate() {
            assert_eq!(e.i, index);
            assert!(e.cause.is_none_or(|i| i < index));
            if matches!(e.kind, EventKind::Trigger { .. }) {
                used[e.turn as usize - 1] += 1;
            }
            if let EventKind::Node { a, c, .. } = e.kind {
                assert!(u64::from(a) * u64::from(c) <= u64::from(CAP))
            }
            assert!(e.budget <= c.budget);
            for state in e.after.values() {
                assert!(state.hp.unsigned_abs() <= CAP && state.hp <= state.max as i32);
                assert!(
                    [
                        state.p,
                        state.max,
                        state.plague,
                        state.bomb,
                        state.sh,
                        state.expose
                    ]
                    .iter()
                    .all(|&x| x <= CAP)
                );
                assert!(state.rank < 7)
            }
        }
        assert_eq!(used, f.triggers_per_turn);
        assert!(used.iter().all(|&n| n <= c.budget));
        assert_eq!(f.spent, used.contains(&c.budget));
        assert!(f.biggest_hit <= CAP && f.stats.iter().all(|s| s.damage <= CAP));
        if i % 50 == 0 {
            let json = serde_json::to_string(&f).unwrap();
            assert_eq!(f, serde_json::from_str(&json).unwrap())
        }
        f.events.clear();
        f.units.clear();
        f.name.clear();
        assert_eq!(f, fight(&c, &a, &b, seed, Log::Result));
        let g = fight(&c, &b, &a, seed ^ 1, Log::Result);
        assert_eq!(
            f.winner,
            match g.winner {
                Winner::A => Winner::B,
                Winner::B => Winner::A,
                Winner::Draw => Winner::Draw,
            }
        );
        assert_eq!(f.turns, g.turns);
        assert_eq!(f.triggers_per_turn, g.triggers_per_turn);
        assert_eq!(f.biggest_hit, g.biggest_hit);
        assert_eq!(f.survivors, [g.survivors[1], g.survivors[0]]);
        for side in 0..2 {
            let stats = |out: &Fight, s: usize| {
                out.stats
                    .iter()
                    .filter(|x| x.side == s)
                    .map(|x| (x.index, x.damage, x.triggers))
                    .collect::<Vec<_>>()
            };
            assert_eq!(stats(&f, side), stats(&g, 1 - side))
        }
    }
}

#[test]
fn random_builds_remain_connected_and_keep_their_keys() {
    let c = Content::default();
    let mut rng = Rng(1);
    for _ in 0..500 {
        let team = random_team(&c, &mut rng, false);
        let mut reversed = team.clone();
        reversed.reverse();
        let sorted = |t: &[Unit]| {
            let mut x = links(&c, t);
            x.sort_by_key(|l| (l.from, l.node, l.to));
            x
        };
        assert_eq!(sorted(&team), sorted(&reversed));
        for mut u in team {
            let keys = |u: &Unit| {
                let mut x = u.nodes.iter().map(|n| n.key).collect::<Vec<_>>();
                x.sort();
                x
            };
            let before = keys(&u);
            for _ in 0..4 {
                let n = u.nodes[rng.index(u.nodes.len())];
                let bare = u.without(&c, n.key).unwrap();
                let to = if !bare.nodes.is_empty() && rng.index(2) == 0 {
                    Place::Before(bare.nodes[rng.index(bare.nodes.len())].key)
                } else {
                    let fr = bare.open(&c);
                    let a = &fr[rng.index(fr.len())];
                    Place::Arrow {
                        from: a.from,
                        dir: a.dir,
                    }
                };
                u = u.move_ability(&c, n.key, to).unwrap();
                u.validate(&c).unwrap();
                assert_eq!(keys(&u), before);
                let view = u.view(&c);
                for x in &u.nodes {
                    assert_eq!(
                        view.arrows
                            .iter()
                            .filter(|a| a.child == Some(x.key) && !a.free)
                            .count(),
                        1
                    )
                }
            }
        }
    }
}

#[test]
fn legal_actions_roundtrip_and_replay() {
    let c = Content::default();
    let tower = Tower::default();
    let mut rng = Rng(60);
    for seed in 0..256 {
        let mut run = Run::new(&c, &tower, seed);
        let mut actions = vec![];
        for i in 0..120 {
            let list = run.legal_actions(&c);
            if run.over {
                assert!(list.is_empty());
                break;
            }
            if i % 13 == 0 {
                for x in &list {
                    let mut trial = run.clone();
                    trial
                        .act_with_log(&c, &tower, x.clone(), Log::Result)
                        .unwrap();
                    trial.validate(&c).unwrap()
                }
            }
            let action = list[rng.index(list.len())].clone();
            run.act_with_log(&c, &tower, action.clone(), Log::Result)
                .unwrap();
            run.validate(&c).unwrap();
            actions.push(action);
            if i % 9 == 0 {
                let s = serde_json::to_string(&run).unwrap();
                assert_eq!(run, serde_json::from_str(&s).unwrap())
            }
        }
        let encoded = serde_json::to_string(&actions).unwrap();
        let decoded: Vec<Action> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(run, Run::replay(&c, &tower, seed, &decoded).unwrap());
    }
}

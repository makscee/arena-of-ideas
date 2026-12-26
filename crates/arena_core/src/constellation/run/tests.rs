//! Test templates only. All shop actions use real seed 177 draws.
use super::*;
use Action::{Fight as Submit, Settle, Shop as EditShop};
use Direction::*;
use Edit::*;
use combat::Kind;
use graph::{Body, Donor};
use serde_json::{Value, json};

const SEED: u64 = 177;
fn single(
    key: &str,
    power: u16,
    health: u16,
    trigger: &str,
    direction: Direction,
    ability: &str,
    amount: u16,
) -> Unit {
    Unit {
        body: Body {
            hero: key.into(),
            power,
            health,
        },
        donors: vec![Donor {
            hero: key.into(),
            node: NodeId(1),
            copies: 1,
        }],
        graph: Graph {
            owner: SourceId(1),
            nodes: vec![
                Node {
                    id: NodeId(0),
                    key: trigger.into(),
                    parent: None,
                    amount: 0,
                },
                Node {
                    id: NodeId(1),
                    key: ability.into(),
                    parent: Some((NodeId(0), direction)),
                    amount,
                },
            ],
        },
    }
}

fn pool(units: Vec<Unit>) -> Pool {
    Pool::new(units.into_iter().map(|u| (1, u)).collect(), [1, 3, 5, 7]).unwrap()
}

fn roster() -> Pool {
    pool(vec![
        single("A", 2, 4, "strike", Right, "expose", 1),
        single("B", 1, 3, "wound", Left, "shot", 2),
        single("C", 1, 2, "hurt", Up, "heal", 1),
    ])
}

fn reload(r: &Run) -> Run {
    let saved = r.save();
    let loaded = Run::load(r.pool.clone(), &saved).unwrap();
    assert_eq!(&loaded, r);
    assert_eq!(loaded.save(), saved);
    loaded
}

fn buy(r: &mut Run, slots: &[usize]) {
    for &slot in slots {
        r.apply(EditShop(Buy(slot))).unwrap();
    }
}

fn climb(r: &mut Run) {
    r.apply(Submit(Fight::Climb)).unwrap();
    r.apply(Settle).unwrap();
    assert_eq!(r.phase(), Phase::Shop);
}

#[test]
fn normal_offers_are_unforced_tiered_and_paid() {
    let a = single("A", 1, 1, "hurt", Right, "shot", 1);
    let b = single("B", 1, 1, "hurt", Right, "shot", 1);
    let c = single("C", 1, 1, "hurt", Right, "shot", 1);
    let p = Pool::new(vec![(1, a), (1, b), (2, c)], [1, 3, 5, 7]).unwrap();
    let mut draws = std::collections::BTreeSet::new();
    for seed in 1..=256 {
        let s = Shop::new(seed, &p);
        assert!(s.team.is_empty());
        assert_eq!(s.gold, 4);
        draws.insert(
            s.offers
                .iter()
                .flatten()
                .map(|o| o.unit.body.hero.as_str())
                .collect::<String>(),
        );
    }
    assert_eq!(draws.len(), 16); // every ordered 4-tuple, including four identical draws
    let mut r = Run::start(p, SEED, "en").unwrap();
    assert!(r.apply(Submit(Fight::Climb)).is_err());
    r.apply(EditShop(Freeze(1))).unwrap();
    let kept = r.shop.offers[1].clone();
    r.apply(EditShop(Reroll)).unwrap();
    assert!(!r.shop.can_reroll());
    assert_eq!(r.shop.gold, 3);
    buy(&mut r, &[0]);
    assert!(!r.shop.can_sell(0));
    climb(&mut r);
    assert_eq!(r.shop.gold, 6);
    assert_eq!(r.shop.offers[1], kept);
    r.apply(EditShop(Sell(0))).unwrap();
    assert_eq!(r.shop.gold, 7);
    buy(&mut r, &[0]);
    climb(&mut r);
    assert_eq!(r.shop.floor, 3);
    assert_eq!(r.shop.offers[1], kept);
    assert!(r.can_challenge());
    assert_eq!(r.tower[0].challengers.len(), 2);
    assert_eq!(r.tower[1].challengers.len(), 2);
    r.apply(Submit(Fight::Boss)).unwrap();
    r.apply(Settle).unwrap();
    assert_eq!(r.phase(), Phase::Over);
    r.apply(Action::NewRun(188)).unwrap();
    assert_eq!(r.shop.floor, 1);
    assert_eq!(reload(&r).tower[0].challengers.len(), 2);
}

#[test]
fn dead_end_submission_preserves_shop_and_ready_triple() {
    let templates = pool(vec![
        single("A", 2, 4, "strike", Right, "plague", 1),
        single("B", 1, 3, "death", Down, "revive", 1),
        single("C", 1, 2, "hurt", Up, "heal", 1),
    ]);
    let mut r = Run::start(templates, SEED, "en").unwrap();
    buy(&mut r, &[2]); // A
    climb(&mut r);
    buy(&mut r, &[1, 3]); // B twice
    climb(&mut r);
    buy(&mut r, &[1]); // B unlocks fusion
    assert!(r.shop.team[0].triple_ready());

    let before = r.clone();
    let mut draft = r.shop.draft(1, 0).unwrap();
    let root = draft.graph().nodes[0].id;
    let plague = draft.graph().nodes[1].id;
    let revive = draft.inventory()[0].id;
    let submit = |draft: &Fusion| {
        EditShop(Fuse {
            left: 1,
            right: 0,
            graph: draft.graph().clone(),
        })
    };

    // Above the trigger, Plague's corpse output points back into it.
    draft.clear();
    assert_eq!(
        draft.place(plague, root, Up),
        Ok(graph::Completion::Impossible)
    );
    assert_eq!(
        r.apply(submit(&draft)),
        Err(Error::Graph(graph::Error::Impossible))
    );
    assert_eq!(r, before);
    assert!(reload(&r).shop.team[0].triple_ready());

    draft.remove(plague).unwrap();
    draft.place(plague, root, Right).unwrap();
    draft.place(revive, plague, Down).unwrap();
    r.apply(submit(&draft)).unwrap();
    assert_eq!(r.shop.team.len(), 1);
    assert!(!r.shop.team[0].triple_ready());
}

#[test]
fn two_triples_reload_and_copy_four() {
    let mut r = Run::start(roster(), SEED, "en").unwrap();
    buy(&mut r, &[2]); // A
    climb(&mut r);
    buy(&mut r, &[1]); // B
    assert_eq!(r.shop.purchase(3).unwrap().target, Some(0));
    buy(&mut r, &[3]);
    climb(&mut r);
    assert!(r.shop.purchase(1).unwrap().unlocks_fusion);
    buy(&mut r, &[0, 1]); // A, B
    climb(&mut r);
    buy(&mut r, &[0, 2]); // A, C
    assert!(r.shop.team[1..].iter().all(Unit::triple_ready));
    let mut draft = r.shop.draft(1, 2).unwrap();
    draft.switch();
    let expose = draft.graph().nodes[1].id;
    let shot = draft.inventory()[0].id;
    draft.place(shot, expose, Up).unwrap();
    let mut stale = draft.graph().clone();
    stale.nodes[2].amount = 2;
    let before = r.clone();
    assert!(
        r.apply(EditShop(Fuse {
            left: 1,
            right: 2,
            graph: stale
        }))
        .is_err()
    );
    assert_eq!(r, before);
    r.apply(EditShop(Fuse {
        left: 1,
        right: 2,
        graph: draft.graph().clone(),
    }))
    .unwrap();
    r.set_language("ru");
    let mut r = reload(&r);
    assert_eq!(r.language(), "ru");
    let fused = &r.shop.team[1];
    assert!(fused.triple_ready());
    assert_eq!(fused.body.hero, "A");
    assert_eq!(fused.graph.nodes[2].amount, 4); // base 2 plus two copies
    assert_eq!(fused.donor("B").unwrap().copies, 3);
    let mut second = r.shop.draft(1, 0).unwrap();
    second
        .place(second.inventory()[0].id, second.graph().nodes[0].id, Up)
        .unwrap();
    r.apply(EditShop(Fuse {
        left: 1,
        right: 0,
        graph: second.graph().clone(),
    }))
    .unwrap();
    assert!(!r.shop.team[0].triple_ready());
    assert!(!r.shop.purchase(1).unwrap().unlocks_fusion);
    buy(&mut r, &[1]);
    let u = &r.shop.team[0];
    assert!(!u.triple_ready());
    assert_eq!(u.donor("A").unwrap().copies, 4);
    assert_eq!(u.graph.nodes[1].id, expose);
    assert_eq!(u.graph.nodes[2].id, shot);
    assert_eq!(u.graph.nodes[2].amount, 4);
    // B gave up its body two fusions ago. It still receives its own stack.
    assert_eq!(r.shop.purchase(3).unwrap().target, Some(0));
    buy(&mut r, &[3]);
    let u = &r.shop.team[0];
    assert_eq!(u.graph.nodes[2].amount, 5);
    assert_eq!(u.donor("B").unwrap().copies, 4);
    assert!(!u.triple_ready());
    let team = r.shop.active().to_vec();
    r.apply(Submit(Fight::Climb)).unwrap();
    let mut r = reload(&r);
    assert_eq!(r.last().unwrap().teams()[0], team);
    r.apply(Settle).unwrap();
    reload(&r);
}

#[test]
fn reserve_and_seek_across_next_shop() {
    let p = pool(
        ("ABCDEFG")
            .chars()
            .map(|k| single(&k.to_string(), 1, 1, "join", Up, "heal", 1))
            .collect(),
    );
    let mut r = Run::start(p, SEED, "ru").unwrap();
    buy(&mut r, &[0]); // C
    climb(&mut r);
    buy(&mut r, &[0, 1]); // G D
    climb(&mut r);
    buy(&mut r, &[0, 1]); // B E
    climb(&mut r);
    let active = r.shop.active().to_vec();
    buy(&mut r, &[0]); // A
    assert_eq!(r.shop.active(), active);
    assert_eq!(r.shop.reserve()[0].body.hero, "A");
    assert_eq!(r.shop.purchase(1).unwrap().target, Some(5));
    buy(&mut r, &[1]);
    assert_eq!(r.shop.reserve()[0].donors[0].copies, 2);
    r.apply(EditShop(Reorder { from: 5, to: 0 })).unwrap();
    assert_eq!(r.shop.reserve(), &active[4..]);
    let mut r = reload(&r);
    r.apply(Submit(Fight::Climb)).unwrap();
    assert!(r.apply(EditShop(Sell(0))).is_err());
    assert!(r.apply(Submit(Fight::Climb)).is_err());
    let record = r.last().unwrap().clone();
    assert_eq!(record.teams()[0], r.shop.active());
    assert_eq!(record.teams()[0][0].body.hero, "A");
    let end = record.report().frames.len() - 1;
    assert!(end > 0);
    for i in [end, 0, end - 1] {
        r.seek(i).unwrap();
        let saved = reload(&r);
        assert_eq!(saved.last().unwrap().at(saved.beat()), record.at(i));
    }
    assert!(r.seek(end + 1).is_err());
    r.apply(Settle).unwrap();
    assert!(r.apply(Settle).is_err());
    assert_eq!(r.shop.floor, 5);
    assert_eq!(r.recoveries(), 1);
    assert_eq!(reload(&r).last(), Some(&record));
}

fn line(p: &Pool, keys: &str) -> Vec<Unit> {
    let mut next = 1;
    keys.chars()
        .map(|k| {
            let mut u = p
                .entries
                .iter()
                .find(|(_, u)| u.body.hero == k.to_string())
                .unwrap()
                .1
                .clone();
            assign_ids(&mut u, &mut next).unwrap();
            u
        })
        .collect()
}

fn pair(p: &Pool, keys: &str, dir: Direction) -> Unit {
    let mut units = line(p, keys);
    for _ in 0..2 {
        units[0].stack(&keys[..1]).unwrap();
    }
    let mut draft = Fusion::new(&units[0], &units[1]).unwrap();
    draft
        .place(draft.inventory()[0].id, draft.graph().nodes[1].id, dir)
        .unwrap();
    draft.confirm().unwrap()
}

fn roundtrip(p: &Pool, teams: [Vec<Unit>; 2]) -> Record {
    let record = Record::play(p, 5, Fight::Climb, ReplayId(177), SEED, teams).unwrap();
    let loaded = Record::load(p, &record.save()).unwrap();
    assert_eq!(loaded, record);
    assert_eq!(
        loaded.report().frames.len(),
        loaded.report().replay.beats.len()
    );
    loaded
}

#[test]
fn mirrored_sources_and_remaining_branches() {
    let p = pool(vec![
        single("A", 1, 5, "join", Up, "heal", 1),
        single("B", 1, 4, "wound", Right, "shield", 1),
        single("C", 1, 2, "hurt", Up, "heal", 1),
    ]);
    let mut front = line(&p, "A").remove(0);
    assign_ids(&mut front, &mut 20).unwrap();
    let team = vec![front, pair(&p, "BC", Down)];
    let record = roundtrip(&p, [team.clone(), team]);
    let report = record.report();
    let grants = report
        .replay
        .beats
        .iter()
        .find(|b| b.statuses.len() == 2)
        .unwrap();
    for side in record.teams() {
        let owner = &side[1].graph;
        let s = grants
            .statuses
            .iter()
            .find(|s| s.source == owner.owner)
            .unwrap();
        assert_eq!(s.bearer, side[0].graph.owner);
        assert_eq!(s.root, owner.nodes[1].id);
        assert_eq!(s.remaining, [owner.nodes[2].id]);
        assert!(graph::describe_status(owner, s).unwrap().contains("Heal"));
        assert!(
            report
                .replay
                .beats
                .iter()
                .flat_map(|b| &b.waves)
                .flatten()
                .any(|e| e.source == s.source
                    && e.node == Some(s.remaining[0])
                    && report.details[&e.id].application == Some(s.id))
        );
    }
}

#[test]
fn status_outlives_caster() {
    let p = pool(vec![
        single("A", 0, 1, "death", Right, "expose", 1),
        single("B", 1, 3, "wound", Left, "shot", 2),
        single("C", 1, 3, "join", Up, "heal", 1),
        single("D", 1, 6, "join", Up, "heal", 1),
    ]);
    let caster = pair(&p, "AB", Down);
    let mut ally = line(&p, "C").remove(0);
    assign_ids(&mut ally, &mut 20).unwrap();
    let record = roundtrip(&p, [vec![caster.clone(), ally], line(&p, "D")]);
    let report = record.report();
    let beat = report
        .replay
        .beats
        .iter()
        .find(|b| !b.statuses.is_empty())
        .unwrap();
    let s = &beat.statuses[0];
    assert!(
        beat.hp.contains(&(caster.graph.owner, 0))
            || !beat.hp.iter().any(|(id, _)| *id == caster.graph.owner)
    );
    assert_eq!(s.source, caster.graph.owner);
    // The triple upgraded Expose to 3. After the strike spends the
    // first charge, the delayed Missile itself spends the second.
    assert_eq!(s.charges, 3);
    assert!(
        report
            .replay
            .beats
            .iter()
            .flat_map(|b| &b.waves)
            .flatten()
            .any(|e| e.node == Some(caster.graph.nodes[2].id)
                && e.hp_delta == -4
                && e.consumed.iter().any(|c| c.status == s.id)
                && report.details[&e.id].application == Some(s.id))
    );
}

#[test]
fn ordered_hits_and_killer_in_both_orientations() {
    let p = pool(vec![
        single("A", 0, 8, "join", Up, "heal", 1),
        single("B", 0, 5, "wound", Left, "shot", 1),
        single("C", 0, 5, "wound", Left, "shot", 3),
        single("D", 0, 5, "wound", Left, "expose", 1),
        single("E", 1, 16, "join", Up, "heal", 1),
        single("F", 1, 3, "death", Right, "shot", 1),
        single("G", 0, 5, "wound", Left, "shot", 2),
    ]);
    for mirror in [false, true] {
        let play = |a, b| {
            let mut teams = [line(&p, a), line(&p, b)];
            if mirror {
                teams.swap(0, 1);
            }
            roundtrip(&p, teams)
        };
        for (keys, expected) in [("ABCD", [-2, -3]), ("ACBD", [-6, -1])] {
            let rec = play(keys, "E");
            let r = rec.report();
            let wave = r
                .replay
                .beats
                .iter()
                .flat_map(|b| &b.waves)
                .find(|w| w.iter().any(|e| !e.consumed.is_empty()))
                .unwrap();
            let hits: Vec<_> = wave.iter().filter(|e| e.hp_delta < 0).collect();
            assert_eq!(
                hits.iter().map(|e| e.hp_delta).collect::<Vec<_>>(),
                expected
            );
            assert_eq!(hits[0].consumed[0].charges, 1);
            assert!(hits[1].consumed.is_empty());
        }
        let rec = play("ABG", "F");
        let killer = rec.teams()[mirror as usize][2].graph.owner;
        let victim = rec.teams()[!mirror as usize][0].graph.owner;
        let r = rec.report();
        let events: Vec<_> = r
            .replay
            .beats
            .iter()
            .flat_map(|b| &b.waves)
            .flatten()
            .collect();
        let death = events
            .iter()
            .find(|e| r.details[&e.id].kind == Kind::Death)
            .unwrap();
        assert_eq!(r.details[&death.id].actor, Some(killer));
        assert_eq!(r.details[&death.id].contributors.len(), 2);
        assert!(
            events
                .iter()
                .any(|e| e.source == victim && e.target == killer && e.hp_delta == -1)
        );
    }
}

#[test]
fn isolated_versions_and_roster_checks() {
    use crate::chains::{ChainBattleRecord, ChainEconomy, ChainRun, production_roster};
    let p = roster();
    let mut r = Run::start(p.clone(), SEED, "ru").unwrap();
    buy(&mut r, &[0]);
    r.apply(Submit(Fight::Climb)).unwrap();
    let save = r.save();
    let replay = r.last().unwrap().save();
    let old = ChainRun::new(SEED, ChainEconomy::default(), production_roster());
    let old_record = ChainRun::build_replay_record(
        "old",
        1,
        Fight::Climb,
        "L",
        "R",
        [
            ChainRun::stack_fixture().shop.team,
            ChainRun::stack_fixture().shop.team,
        ],
        177,
        0,
    );
    for data in [
        serde_json::to_string(&old).unwrap(),
        serde_json::to_string(&old_record).unwrap(),
        include_str!("../../../../../game/fixtures/constellation/shield-counter.json").into(),
        save.replace(SAVE_KEY, "arena.constellation.run.v0"),
        replay.replace(REPLAY_KEY, "arena.constellation.replay.v0"),
    ] {
        assert!(Run::load(p.clone(), &data).is_err());
        assert!(Record::load(&p, &data).is_err());
    }
    for data in [&save, &replay] {
        assert!(serde_json::from_str::<ChainRun>(data).is_err());
        assert!(serde_json::from_str::<ChainBattleRecord>(data).is_err());
    }
    assert!(Run::load(p.clone(), &replay).is_err());
    assert!(Record::load(&p, &save).is_err());
    let mut changed = p.clone();
    changed.entries[1].1.body.power += 1;
    assert_eq!(Run::load(changed, &save), Err(Error::Roster));
    for (path, value) in [
        ("/teams/0/0/body/health", json!(10)),
        ("/teams/0/0/graph/nodes/0/key", json!("hurt")),
        ("/teams/0/0/graph/nodes/1/key", json!("expose")),
        ("/teams/0/0/graph/nodes/1/amount", json!(3)),
        ("/teams/0/0/donors/0/hero", json!("A")),
        ("/teams/0/0/donors/0/copies", json!(2)),
    ] {
        let mut bad: Value = serde_json::from_str(&replay).unwrap();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(Record::load(&p, &bad.to_string()).is_err(), "{path}");
    }
    let mut bad: Value = serde_json::from_str(&save).unwrap();
    bad["actions"][0] = json!({"Shop":{"Buy":100}});
    assert_eq!(Run::load(p, &bad.to_string()), Err(Error::Slot));
}

#[test]
fn summit_grows_with_the_winning_lineup() {
    // At 177 the first offer is index 12, absent from the ten bot shops.
    let p = pool(
        (0..36)
            .map(|i| {
                single(
                    &i.to_string(),
                    1,
                    if i == 12 { 6 } else { 1 },
                    "join",
                    Up,
                    "heal",
                    1,
                )
            })
            .collect(),
    );
    let mut r = Run::start(p, SEED, "en").unwrap();
    assert_eq!(r.height(), 10);
    buy(&mut r, &[0]);
    assert!(r.apply(Submit(Fight::Boss)).is_err());
    assert!(r.apply(Submit(Fight::Champion)).is_err());
    for _ in 1..10 {
        climb(&mut r);
    }
    assert_eq!(r.streak(), 9);
    assert_eq!(r.recoveries(), 2);
    assert!(r.apply(Submit(Fight::Climb)).is_err());
    r.apply(Submit(Fight::Champion)).unwrap();
    let mut r = reload(&r);
    r.apply(Settle).unwrap();
    assert_eq!(r.phase(), Phase::Over);
    assert_eq!(r.height(), 11);
    assert_eq!(r.crown(), r.shop.active());
    assert_eq!(r.shop.floor, 10);
    r.apply(Action::NewRun(178)).unwrap();
    assert_eq!(reload(&r).height(), 11);
}

#[test]
fn explicit_opt_in_only_reads_the_playtest_slot() {
    assert_eq!(
        Run::open_local(false, roster(), SEED, "en", |_| panic!("unexpected read")),
        Ok(None)
    );
    let mut store = std::collections::BTreeMap::from([
        ("arena-review-v1", "guided".to_string()),
        ("chains", "old run".to_string()),
        (REPLAY_KEY, "recording".to_string()),
    ]);
    let open = |store: &std::collections::BTreeMap<&str, String>| {
        Run::open_local(true, roster(), SEED, "en", |key| store.get(key).cloned())
            .unwrap()
            .unwrap()
    };
    let mut first = open(&store);
    assert!(first.shop().team.is_empty());
    first.set_language("ru");
    buy(&mut first, &[0]);
    store.insert(SAVE_KEY, first.save());
    assert_eq!(open(&store), first);
    assert_eq!(store["arena-review-v1"], "guided");
    assert_eq!(store["chains"], "old run");
    assert_eq!(store[REPLAY_KEY], "recording");
}

// Record reassigns the away IDs. Also reverse the home IDs in place
// without changing the order of the fighters or the nodes on their graphs.
fn mirrored_records(p: &Pool, seed: u64, a: &str, b: &str) -> Option<usize> {
    let play = |left, right, renumber| {
        let mut teams = [line(p, left), line(p, right)];
        if renumber {
            let mut next = 30;
            for u in teams[0].iter_mut().rev() {
                assign_ids(u, &mut next).unwrap();
            }
        }
        let r = Record::play(p, 9, Fight::Climb, ReplayId(186), seed, teams).unwrap();
        assert_eq!(Record::load(p, &r.save()).unwrap(), r);
        let report = r.report();
        (report.winner, report.frames.len(), report.details.len())
    };
    let result = play(a, b, false);
    assert_eq!(play(a, b, true), result, "renumbered seed {seed}");
    let (winner, beats, events) = play(b, a, false);
    assert_eq!(
        (winner.map(|side| 1 - side), beats, events),
        result,
        "swapped seed {seed}"
    );
    result.0
}

#[test]
fn equal_rank_kill_survives_opponent_id_remap() {
    // Both fronts survive. Passer's Missile and Ritualist's sacrifice
    // compete for Ritualist's last HP. Both actions still fire.
    let p = pool(vec![
        single("P", 2, 4, "hurt", Right, "shot", 1),
        single("D", 1, 4, "strike", Right, "betray", 1),
        single("R", 2, 3, "strike", Up, "bone", 2),
        single("C", 3, 2, "falls", Right, "shot", 2),
    ]);
    let mut won = [false; 2];
    for seed in 177..=304 {
        if let Some(side) = mirrored_records(&p, seed, "PD", "RC") {
            won[side] = true;
        }
    }
    assert_eq!(won, [true, true]);
}

#[test]
fn seed_10308_summon_and_swap_survive_opponent_id_remap() {
    let p = pool(vec![
        single("T", 1, 6, "strike", Right, "swap", 1),
        single("M", 3, 3, "arrive", Left, "betray", 2),
        single("P", 2, 4, "hurt", Right, "shot", 1),
        single("S", 2, 4, "strike", Up, "summon", 1),
    ]);
    for seed in 10300..=10320 {
        mirrored_records(&p, seed, "TM", "PS");
    }
}

#[test]
fn feast_seed_9358_virus_gnat_nurse_and_variants_finish() {
    let p = pool(vec![
        single("V", 1, 4, "hurt", Right, "plague", 1),
        single("N", 2, 3, "wound", Right, "heal", 1),
        single("G", 2, 4, "blood", Right, "feast", 2),
        single("R", 2, 3, "strike", Up, "bone", 2),
        single("W", 2, 3, "wound", Left, "shot", 1),
        single("M", 3, 3, "arrive", Left, "betray", 2),
        single("B", 3, 3, "falls", Right, "feast", 2),
        single("P", 3, 3, "join", Right, "bone", 2),
        single("C", 2, 2, "death", Right, "bomb", 3),
        single("F", 2, 4, "falls", Right, "curse", 2),
    ]);
    for (seed, team) in [
        (9358, "VNG"),
        (9358, "VGN"),
        (12818, "WVGMN"),
        (24566, "BPVGN"),
        (26924, "VNGCF"),
    ] {
        mirrored_records(&p, seed, team, team);
    }
    for (seed, team, opponent) in [
        (9358, "VNG", "VNGR"),
        (12818, "WVGMN", "WVGMR"),
        (24566, "BPVGN", "BPVGR"),
        (26924, "VNGCF", "VNGCR"),
    ] {
        mirrored_records(&p, seed, team, opponent);
    }
}

#[test]
fn identical_pit_teams_have_no_fixed_seat_priority() {
    let p = pool(vec![
        single("S", 3, 1, "death", Down, "summon", 2),
        single("P", 3, 3, "join", Right, "bone", 2),
        single("H", 2, 3, "hurt", Up, "heal", 1),
        single("C", 3, 2, "falls", Right, "shot", 2),
        single("M", 2, 4, "hurt", Right, "shot", 1),
    ]);
    let team = line(&p, "SPHCM");
    let mut won = [false; 2];
    for seed in 1600..1728 {
        let r = Record::play(
            &p,
            7,
            Fight::Climb,
            ReplayId(186),
            seed,
            [team.clone(), team.clone()],
        )
        .unwrap();
        assert_eq!(Record::load(&p, &r.save()).unwrap(), r);
        if let Some(side) = r.report().winner {
            won[side] = true;
        }
    }
    assert_eq!(won, [true, true]);
}

#[test]
fn shielded_nurse_replays_every_application_at_floor_seven() {
    let p = pool(vec![
        single("V", 1, 4, "hurt", Right, "plague", 1),
        single("N", 2, 3, "wound", Right, "heal", 1),
        single("S", 2, 3, "slain", Right, "shield", 2),
        single("G", 2, 4, "blood", Right, "feast", 2),
    ]);
    let team = |(nurse, gnat)| {
        let [virus, mut guardian, healer, mut observer]: [Unit; 4] =
            line(&p, "VSNG").try_into().unwrap();
        for _ in 1..3 {
            guardian.stack("S").unwrap();
        }
        let mut f = Fusion::new(&guardian, &healer).unwrap();
        f.switch();
        f.clear();
        let root = f.graph().nodes[0].id;
        f.place(guardian.donors[0].node, root, Up).unwrap();
        f.place(healer.donors[0].node, root, Right).unwrap();
        let mut unit = f.confirm().unwrap();
        for _ in 1..nurse {
            unit.stack("N").unwrap();
        }
        for _ in 1..gnat {
            observer.stack("G").unwrap();
        }
        vec![virus, unit, observer]
    };
    let play = |a, b, seed| {
        let r = Record::play(&p, 7, Fight::Climb, ReplayId(186), seed, [team(a), team(b)]).unwrap();
        let report = r.report();
        let reload = Record::load(&p, &r.save()).unwrap();
        for i in (0..report.frames.len()).rev() {
            assert!(r.at(i).unwrap() == reload.at(i).unwrap());
        }
        assert!(r == reload);
        (
            report.winner,
            report.frames.last().unwrap().turn,
            report.frames.len(),
            report.details.len(),
            report
                .replay
                .beats
                .iter()
                .map(|b| b.statuses.len())
                .max()
                .unwrap(),
        )
    };
    for seed in [177, 9358] {
        assert_eq!(play((3, 2), (3, 2), seed), (None, 73, 332, 106088, 17938));
        assert_eq!(play((4, 1), (4, 1), seed), (None, 74, 340, 105786, 17938));
    }
    // Scale on either side of the old cut-off. Each tuple pins the
    // ending and history against the unoptimized simulation.
    assert_eq!(play((3, 1), (3, 1), 177), (None, 72, 320, 98404, 17906));
    assert_eq!(play((3, 3), (3, 3), 177), (None, 74, 342, 111970, 17934));
    assert_eq!(play((4, 2), (4, 2), 177), (None, 75, 352, 112752, 17938));
    for (a, b) in [
        ((3, 2), (4, 1)),
        ((3, 2), (3, 1)),
        ((4, 1), (3, 1)),
        ((4, 2), (2, 1)),
    ] {
        let (winner, turn, beats, events, marks) = play(a, b, 177);
        if (a, b) == ((3, 2), (4, 1)) {
            assert_eq!(
                (winner, turn, beats, events, marks),
                (Some(1), 73, 361, 105817, 17936)
            );
        }
        assert_eq!(
            play(b, a, 177),
            (winner.map(|s| 1 - s), turn, beats, events, marks)
        );
    }
}

//! Replay selected high-win layouts against unfused lines and two 10g responses.
//! The cases were found by exploration. These are not estimates of optimal play.
use super::*;
use Direction::*;

#[derive(Clone, Copy)]
enum Parent {
    Triple,
    Single,
}
#[derive(Clone, Copy)]
enum Position {
    Front,
    Back,
}
#[derive(Clone, Copy)]
enum Edge {
    Chain(Direction),
    Fork(Direction),
}
use {Edge::*, Parent::*, Position::*};

#[derive(Clone, Copy)]
struct Build {
    triple: &'static str,
    single: &'static str,
    host: Parent,
    slot: Position,
    first: Parent,
    direction: Direction,
    second: Edge,
}

fn build(
    triple: &'static str,
    single: &'static str,
    host: Parent,
    slot: Position,
    first: Parent,
    direction: Direction,
    second: Edge,
) -> Build {
    Build {
        triple,
        single,
        host,
        slot,
        first,
        direction,
        second,
    }
}

impl Build {
    fn unit(self, slot: u16) -> Unit {
        let mut a = entry(self.triple).unit(slot);
        for _ in 0..2 {
            a.stack(self.triple).unwrap();
        }
        let b = entry(self.single).unit(slot + 30);
        let mut u = self.assemble(&a, &b);
        u.graph.owner = SourceId(slot.into());
        u.validate().unwrap();
        u
    }

    fn assemble(self, a: &Unit, b: &Unit) -> Unit {
        let mut f = Fusion::new(a, b).unwrap();
        if matches!(self.host, Single) {
            f.switch();
        }
        f.clear();
        let root = f.graph().nodes[0].id;
        let mut ids = [a.donors[0].node, b.donors[0].node];
        if matches!(self.first, Single) {
            ids.swap(0, 1);
        }
        f.place(ids[0], root, self.direction).unwrap();
        let (parent, direction) = match self.second {
            Chain(d) => (ids[0], d),
            Fork(d) => (root, d),
        };
        f.place(ids[1], parent, direction).unwrap();
        f.confirm().unwrap()
    }

    fn team(self, unit: &Unit, pool: &[&Entry]) -> Vec<Unit> {
        let mut line = vec![unit.clone()];
        let base = unit.graph.owner.0 as u16;
        line.extend(
            pool.iter()
                .filter(|e| ![self.single, self.triple].contains(&e.hero))
                .take(2)
                .enumerate()
                .map(|(i, e)| e.unit(base + 1 + i as u16)),
        );
        assert_eq!(line.len(), 3);
        if matches!(self.slot, Back) {
            line.rotate_left(1);
        }
        line
    }

    fn description(self, unit: &Unit) -> Value {
        json!({"host":unit.body.hero,"triple":self.triple,"single":self.single,
               "front":matches!(self.slot, Front),"nodes":unit.graph.nodes})
    }
}

// Keep the reserve host, allies, opponent selection and seed stream from
// the main table. Test a second response without a Shield or Treant donor.
fn alternate_build(focus: Build) -> Option<Build> {
    Some(match (focus.triple, focus.single) {
        ("Guardian", "Nurse") => build(
            "Gnat",
            "Trickster",
            Single,
            Front,
            Single,
            Right,
            Chain(Right),
        ),
        ("Guardian", "Detective") => {
            build("Bat", "Sexton", Triple, Back, Single, Down, Fork(Right))
        }
        ("Guardian", "Wizard") => build("Vixen", "Digger", Single, Front, Triple, Right, Chain(Up)),
        _ => return None,
    })
}

fn alternate(focus: Build, unit: &Unit, tier: u8) -> Option<Value> {
    let answer = alternate_build(focus)?;
    assert!(entry(answer.single).tier.max(entry(answer.triple).tier) <= tier);
    let enemy = answer.unit(10);
    let samples = [SEED, 5000].map(|start| {
        let mut stats = Stats::default();
        for seed in start..start + N {
            let mut pool = field(tier);
            Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
            let team = focus.team(unit, &pool[3..]);
            let opposition = answer.team(&enemy, &pool);
            stats.record(&fight([&team, &opposition], seed).unwrap(), SourceId(1));
        }
        stats
    });
    Some(json!({"build":answer.description(&enemy),"samples":samples}))
}

#[path = "access.rs"]
mod access;
#[path = "rivals.rs"]
pub(super) mod rivals;

fn cases() -> [(Build, Build); 13] {
    let screen = build("Spore", "Protector", Single, Back, Triple, Right, Fork(Up));
    let plague = build(
        "Ritualist",
        "Injector",
        Single,
        Front,
        Triple,
        Up,
        Chain(Right),
    );
    let heal = build(
        "Physician",
        "Digger",
        Single,
        Front,
        Triple,
        Up,
        Fork(Right),
    );
    [
        (
            build("Spore", "Bat", Single, Back, Triple, Up, Fork(Right)),
            build(
                "Deceptor",
                "Trickster",
                Triple,
                Front,
                Single,
                Right,
                Chain(Up),
            ),
        ),
        (
            build(
                "Deceptor",
                "Ritualist",
                Triple,
                Front,
                Single,
                Up,
                Chain(Right),
            ),
            build(
                "Ritualist",
                "Injector",
                Single,
                Front,
                Triple,
                Up,
                Chain(Right),
            ),
        ),
        (
            screen,
            build(
                "Deceptor",
                "Henchman",
                Single,
                Back,
                Triple,
                Left,
                Fork(Right),
            ),
        ),
        (
            build("Deceptor", "Pit", Triple, Front, Single, Up, Chain(Right)),
            build("Pit", "Injector", Single, Front, Triple, Up, Chain(Right)),
        ),
        (
            build("Guardian", "Nurse", Single, Back, Triple, Up, Fork(Right)),
            screen,
        ),
        (
            build(
                "Guardian",
                "Detective",
                Single,
                Back,
                Triple,
                Up,
                Fork(Left),
            ),
            screen,
        ),
        (
            build("Guardian", "Wizard", Single, Back, Triple, Up, Fork(Left)),
            screen,
        ),
        (
            build("Spore", "Detective", Single, Back, Triple, Up, Fork(Left)),
            build(
                "Passer",
                "Mesmerist",
                Single,
                Back,
                Triple,
                Left,
                Fork(Right),
            ),
        ),
        (
            build(
                "Ritualist",
                "Syren",
                Single,
                Front,
                Triple,
                Up,
                Chain(Right),
            ),
            plague,
        ),
        (
            build(
                "Ritualist",
                "Trickster",
                Single,
                Front,
                Triple,
                Up,
                Fork(Right),
            ),
            heal,
        ),
        (
            build(
                "Ritualist",
                "Digger",
                Single,
                Front,
                Triple,
                Up,
                Chain(Right),
            ),
            plague,
        ),
        (
            build("Pit", "Syren", Single, Front, Triple, Up, Chain(Right)),
            plague,
        ),
        (
            build(
                "Ritualist",
                "Protector",
                Single,
                Back,
                Triple,
                Up,
                Fork(Right),
            ),
            build("Physician", "Digger", Single, Back, Triple, Up, Fork(Right)),
        ),
    ]
}

pub(super) fn access() -> Vec<Value> {
    access::report()
}

pub(super) fn compare() -> Vec<Value> {
    let burst = build("Passer", "Digger", Triple, Front, Single, Right, Chain(Up));
    let pass = burst.unit(10);
    let mut rows = vec![];
    for (focus, response) in cases() {
        let tier = entry(focus.single).tier.max(entry(focus.triple).tier);
        assert!(entry(response.single).tier.max(entry(response.triple).tier) <= tier);
        let unit = focus.unit(1);
        let counter = response.unit(10);
        let mut totals = [Stats::default(); 3];
        let mut first_turn = 0;
        let mut lower_wins = [0; 3];
        let mut lower_first = 0;
        let mut quick_wins = 0;
        let mut full_wins = 0;
        let mut host_wins = 0;
        for seed in SEED..SEED + N {
            let mut pool = field(tier);
            Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
            let team = focus.team(&unit, &pool[3..]);
            let opposition = [
                vec![pool[0].unit(10), pool[1].unit(11), pool[2].unit(12)],
                burst.team(&pass, &pool),
                response.team(&counter, &pool),
            ];
            for (i, foe) in opposition.iter().enumerate() {
                let report = fight([&team, foe], seed).unwrap();
                totals[i].record(&report, SourceId(1));
                if i == 0 && report.winner == Some(0) {
                    let turn = report.frames.last().unwrap().turn;
                    first_turn += u32::from(turn == 1);
                    quick_wins += u32::from(turn <= 2);
                }
            }
            if focus.triple == "Ritualist" || focus.triple == "Pit" {
                // Sensitivity check only. Change one value in the focus
                // graph, keeping the price, bodies, partners and replies.
                let mut lower = team.clone();
                let shard = lower
                    .iter_mut()
                    .find(|u| u.graph.owner == SourceId(1))
                    .unwrap()
                    .graph
                    .nodes
                    .iter_mut()
                    .find(|n| n.key == "bone")
                    .unwrap();
                assert_eq!(shard.amount, 4);
                shard.amount -= 1;
                for (i, foe) in opposition.iter().enumerate() {
                    let report = fight([&lower, foe], seed).unwrap();
                    if report.winner == Some(0) {
                        lower_wins[i] += 1;
                        lower_first += u32::from(i == 0 && report.frames.last().unwrap().turn == 1);
                    }
                }
                let mut host = team.clone();
                let index = host
                    .iter()
                    .position(|u| u.graph.owner == SourceId(1))
                    .unwrap();
                host[index] = entry(&unit.body.hero).unit(1);
                host_wins +=
                    u32::from(fight([&host, &opposition[0]], seed).unwrap().winner == Some(0));
                let mut five = vec![unit.clone()];
                five.extend(
                    pool[5..]
                        .iter()
                        .filter(|e| ![focus.single, focus.triple].contains(&e.hero))
                        .take(4)
                        .enumerate()
                        .map(|(i, e)| e.unit(i as u16 + 2)),
                );
                if matches!(focus.slot, Back) {
                    five.rotate_left(1);
                }
                let foes: Vec<_> = pool[..5]
                    .iter()
                    .enumerate()
                    .map(|(i, e)| e.unit(10 + i as u16))
                    .collect();
                full_wins += u32::from(fight([&five, &foes], seed).unwrap().winner == Some(0));
            }
        }
        rows.push(
            json!({"floor":FLOORS[usize::from(tier-1)],"focus":focus.description(&unit),
                         "lower_wins":lower_wins,"lower_first":lower_first,"first_turn":first_turn, "quick":quick_wins, "five":full_wins, "host_wins":host_wins,"response":response.description(&counter),"totals":totals, "alternate":alternate(focus,&unit,tier)}),
        );
    }
    rows
}

#[test]
fn reserve_shields_target_the_right_ally_or_attacker() {
    for case in compare() {
        let focus = &case["focus"];
        if focus["triple"] != "Guardian" {
            continue;
        }
        assert_eq!(focus["nodes"][1]["parent"][1], "Up");
        let last = &focus["nodes"][2];
        let expected = if focus["host"] == "Nurse" {
            "Right"
        } else {
            "Left"
        };
        assert_eq!(last["parent"][1], expected, "{}", focus["host"]);
        assert_eq!(last["parent"][0], focus["nodes"][0]["id"]);
        for sample in case["alternate"]["samples"].as_array().unwrap() {
            assert_eq!(sample["fights"], N);
        }
    }
}

#[test]
fn responses_win_more_than_the_standard_burst_against_selected_layouts() {
    for case in compare() {
        let totals = &case["totals"];
        let losses =
            |row: &Value| N - row["wins"].as_u64().unwrap() - row["draws"].as_u64().unwrap();
        assert!(losses(&totals[2]) > losses(&totals[1]), "{}", case["focus"]);
    }
}

#[test]
fn sexton_treant_revive_finishes_against_bombs() {
    let line = |heroes: &[&str], start: u16| {
        heroes
            .iter()
            .enumerate()
            .map(|(i, h)| entry(h).unit(start + i as u16))
            .collect::<Vec<_>>()
    };
    for tree in ["Spore", "Planter"] {
        let host = build(tree, "Sexton", Single, Back, Triple, Down, Chain(Down)).unit(1);
        for (mut team, enemy) in [
            (
                line(&["Victim", "Balista"], 2),
                line(&["Guardian", "Henchman"], 10),
            ),
            (
                line(&["Hypnotist", "Deceptor", "Victim", "Balista"], 2),
                line(&["Guardian", "Protector", "Vixen", "Henchman", "Nurse"], 10),
            ),
        ] {
            team.push(host.clone());
            for sides in [
                [team.as_slice(), enemy.as_slice()],
                [enemy.as_slice(), team.as_slice()],
            ] {
                fight(sides, 182).unwrap();
            }
        }
    }
}

// Both donors really reach the shop. The scripted buys are zero-based, with
// no extra gold, offers or rerolls. These are separate from the seed 182 fight.
#[test]
fn buy_sexton_and_a_treant_triple_then_reload() {
    let spore: &[&[usize]] = &[
        &[0],
        &[1, 0],
        &[1, 0],
        &[3, 0, 1],
        &[0, 1],
        &[2, 4, 0],
        &[2, 4, 5, 0],
        &[1, 0],
        &[0, 2, 3, 5],
    ];
    let planter: &[&[usize]] = &[
        &[0],
        &[0, 1],
        &[1, 3, 0],
        &[3, 1],
        &[3, 2, 0],
        &[0, 1, 2],
        &[3, 4, 0],
        &[3, 2, 4],
    ];
    let pool = Pool::new(templates(), FLOORS).unwrap();
    for (seed, buys, tree) in [(184, spore, "Spore"), (180, planter, "Planter")] {
        let mut run = Run::start(pool.clone(), seed, "en").unwrap();
        for (i, slots) in buys.iter().enumerate() {
            if i > 0 {
                run.apply(Action::Fight(Fight::Climb)).unwrap();
                run.apply(Action::Settle).unwrap();
            }
            for &slot in *slots {
                run.apply(Action::Shop(Edit::Buy(slot))).unwrap();
            }
        }
        let team = &run.shop().team;
        let index = |hero| team.iter().position(|u| u.body.hero == hero).unwrap();
        let (left, right) = (index(tree), index("Sexton"));
        assert!(team[left].triple_ready());
        let mut f = run.shop().draft(left, right).unwrap();
        f.switch();
        f.clear();
        let summon = team[left].donors[0].node;
        f.place(summon, team[right].graph.nodes[0].id, Down)
            .unwrap();
        f.place(team[right].donors[0].node, summon, Down).unwrap();
        let graph = f.confirm().unwrap().graph;
        run.apply(Action::Shop(Edit::Fuse { left, right, graph }))
            .unwrap();
        assert_eq!(Run::load(pool.clone(), &run.save()).unwrap(), run);
    }
}

#[test]
fn opposing_treant_fusions_finish_after_fatigue() {
    let protector = build("Spore", "Protector", Single, Back, Triple, Right, Fork(Up)).unit(10);
    let enemy = [
        entry("Henchman").unit(11),
        entry("Rose").unit(12),
        protector,
    ];
    for tree in ["Planter", "Spore"] {
        let guardian = build("Guardian", tree, Triple, Back, Triple, Up, Fork(Down)).unit(1);
        let team = [entry("Pit").unit(2), entry("Balista").unit(3), guardian];
        for (seat, sides) in [[&team[..], &enemy[..]], [&enemy[..], &team[..]]]
            .into_iter()
            .enumerate()
        {
            // The seeded tie can end the fight early or take it into fatigue.
            // Either way the same lineup must win in both seats.
            for (seed, winner, turn) in [(9015, 1 - seat, 11), (9002, seat, 27)] {
                let report = fight(sides, seed).unwrap();
                assert_eq!(report.winner, Some(winner));
                assert_eq!(report.frames.last().unwrap().turn, turn);
            }
        }
    }
}

#[test]
fn enemy_death_treant_with_revive_finishes_against_a_lone_foe() {
    for tree in ["Planter", "Spore"] {
        for edge in [Fork(Up), Chain(Left)] {
            let guardian = build("Guardian", tree, Triple, Back, Single, Down, edge).unit(1);
            let mut victim = entry("Victim").unit(50);
            for _ in 0..2 {
                victim.stack("Victim").unwrap();
            }
            let mut fusion = Fusion::new(&guardian, &victim).unwrap();
            fusion
                .place(
                    victim.donors[0].node,
                    guardian.donor(tree).unwrap().node,
                    Down,
                )
                .unwrap();
            let team = [fusion.confirm().unwrap()];
            let enemy = [entry("Deceptor").unit(10)];
            for (seat, sides) in [[&team[..], &enemy[..]], [&enemy[..], &team[..]]]
                .into_iter()
                .enumerate()
            {
                let report = fight(sides, 177).unwrap();
                assert_eq!(report.winner, Some(seat));
                assert_eq!(report.frames.last().unwrap().turn, 22);
            }
        }
    }
}

#[test]
fn delayed_treant_cannot_restart_its_summoner_on_fatigue() {
    let delayed = build(
        "Spore",
        "Protector",
        Single,
        Back,
        Single,
        Right,
        Chain(Down),
    )
    .unit(1);
    let direct = build("Spore", "Protector", Single, Back, Triple, Right, Fork(Up)).unit(12);
    let left = [entry("Passer").unit(2), entry("Injector").unit(3), delayed];
    let right = [
        entry("Ritualist").unit(10),
        entry("Digger").unit(11),
        direct,
    ];
    for sides in [[&left[..], &right[..]], [&right[..], &left[..]]] {
        let r = fight(sides, 178).unwrap();
        use combat::Kind::{Activate, Fatigue, Treant};
        let events: BTreeMap<_, _> = r
            .replay
            .beats
            .iter()
            .flat_map(|b| b.waves.iter().flatten())
            .map(|e| (e.id, e))
            .collect();
        let kind = |id| r.details[&id].kind;
        let mut delayed_hit = false;
        let mut independent = false;
        for hit in events.values().filter(|e| kind(e.id) == Fatigue) {
            let activates = |owner| {
                events
                    .values()
                    .any(|e| e.cause == Some(hit.id) && e.source == owner && kind(e.id) == Activate)
            };
            if hit.cause.is_none() {
                independent |= activates(SourceId(12));
                continue;
            }
            let arrival = events[&hit.cause.unwrap()];
            if kind(arrival.id) == Treant
                && arrival.source == SourceId(1)
                && r.details[&hit.id].hp_lost > 0
            {
                delayed_hit = true;
                assert_eq!(hit.target, arrival.target);
                assert!(
                    !activates(arrival.source),
                    "summoner repeated on fatigue hit {:?}",
                    hit.id
                );
            }
        }
        assert!(delayed_hit && independent);
    }
}

// Shop seed 1. Buy through the ordinary shop, including all six climbs,
// before matching these separately purchased teams on a fixed battle seed.
#[cfg(test)]
fn shielded_lineup(pool: &Pool, nurse: u16, gnat: u16) -> Vec<Unit> {
    let mut run = Run::start(pool.clone(), 1, "en").unwrap();
    let buys: &[&[usize]] = &[
        &[0],
        &[0],
        &[0, 1],
        &[2],
        &[0],
        if gnat >= 2 { &[3] } else { &[] },
    ];
    for slots in buys {
        for &slot in *slots {
            run.apply(Action::Shop(Edit::Buy(slot))).unwrap();
        }
        run.apply(Action::Fight(Fight::Climb)).unwrap();
        run.apply(Action::Settle).unwrap();
    }
    assert_eq!((run.shop().floor, run.lives()), (7, 3));
    for _ in 0..4 {
        run.apply(Action::Shop(Edit::Sell(1))).unwrap();
    }
    for roll in 1..=10 {
        run.apply(Action::Shop(Edit::Reroll)).unwrap();
        let slots: &[usize] = match roll {
            1 if nurse >= 2 => &[0],
            3 if nurse == 4 => &[1, 5],
            3 if nurse == 3 => &[1],
            4 => &[4, 5, 2],
            6 if gnat == 3 => &[1],
            10 => &[3],
            _ => &[],
        };
        for &slot in slots {
            run.apply(Action::Shop(Edit::Buy(slot))).unwrap();
        }
    }
    let team = &run.shop().team;
    let build = build("Guardian", "Nurse", Single, Back, Triple, Up, Fork(Right));
    let graph = build.assemble(&team[1], &team[3]).graph;
    run.apply(Action::Shop(Edit::Fuse {
        left: 1,
        right: 3,
        graph,
    }))
    .unwrap();
    assert_eq!(Run::load(pool.clone(), &run.save()).unwrap(), run);
    let team = run.shop().active();
    assert_eq!(team.len(), 3);
    for (slot, hero, copies) in [
        (0, "Virus", 1),
        (1, "Guardian", 3),
        (1, "Nurse", nurse),
        (2, "Gnat", gnat),
    ] {
        assert_eq!(team[slot].donor(hero).unwrap().copies, copies);
    }
    team.to_vec()
}

#[test]
fn buy_shielded_nurse_mirror_variants_and_reload() {
    let pool = Pool::new(templates(), FLOORS).unwrap();
    for (nurse, gnat) in [(1, 1), (2, 1), (3, 1), (3, 2), (4, 1), (4, 2), (3, 3)] {
        shielded_lineup(&pool, nurse, gnat);
    }
}

#[test]
fn shielded_nurse_in_virus_mirrors_finishes() {
    let pool = Pool::new(templates(), FLOORS).unwrap();
    let a = shielded_lineup(&pool, 3, 2);
    let b = shielded_lineup(&pool, 4, 1);
    let mut failures = Vec::new();
    for (seed, teams) in [
        (177, [&a, &a]),
        (9358, [&b, &b]),
        (177, [&a, &b]),
        (177, [&b, &a]),
    ] {
        if let Err(error) = Record::play(
            &pool,
            7,
            Fight::Climb,
            ReplayId(186),
            seed,
            teams.map(Clone::clone),
        ) {
            failures.push((
                seed,
                teams.map(|t| t[1].donor("Nurse").unwrap().copies),
                error,
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "(seed, Nurse counts, error) {failures:?}"
    );
}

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
        let mut f = Fusion::new(&a, &b).unwrap();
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
        let mut u = f.confirm().unwrap();
        u.graph.owner = SourceId(slot.into());
        u.validate().unwrap();
        u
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
fn alternate(focus: Build, unit: &Unit, tier: u8) -> Option<Value> {
    let answer = match (focus.triple, focus.single) {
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
    };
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

pub(super) fn compare() -> Vec<Value> {
    let burst = build("Passer", "Digger", Triple, Front, Single, Right, Chain(Up));
    let pass = burst.unit(10);
    let screen = build("Spore", "Protector", Single, Back, Triple, Right, Fork(Up));
    let mut rows = vec![];
    for (focus, response) in [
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
    ] {
        let tier = entry(focus.single).tier.max(entry(focus.triple).tier);
        assert!(entry(response.single).tier.max(entry(response.triple).tier) <= tier);
        let unit = focus.unit(1);
        let counter = response.unit(10);
        let mut totals = [Stats::default(); 3];
        for seed in SEED..SEED + N {
            let mut pool = field(tier);
            Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
            let team = focus.team(&unit, &pool[3..]);
            let opposition = [
                vec![pool[0].unit(10), pool[1].unit(11), pool[2].unit(12)],
                burst.team(&pass, &pool),
                response.team(&counter, &pool),
            ];
            for (foe, stats) in opposition.iter().zip(&mut totals) {
                stats.record(&fight([&team, foe], seed).unwrap(), SourceId(1));
            }
        }
        rows.push(
            json!({"floor":FLOORS[usize::from(tier-1)],"focus":focus.description(&unit),
                         "response":response.description(&counter),"totals":totals, "alternate":alternate(focus,&unit,tier)}),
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

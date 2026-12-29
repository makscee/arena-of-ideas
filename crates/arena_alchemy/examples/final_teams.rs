//! Recover exact hero membership of winning teams from a completed pool
//! study. A ninth-floor team is not the final team. Do not count a stack,
//! sold unit or unused reserve as a hero on the winning board.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::json;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    cleared: bool,
    battles: Vec<Recorded>,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}
#[derive(Deserialize)]
struct Recorded {
    won: Winner,
    turns: u32,
    hit: u32,
    buys: Vec<String>,
    actors: Vec<Actor>,
}
#[derive(Deserialize)]
struct Actor {
    trigger: Trigger,
    abilities: Vec<Ability>,
    fires: u32,
    damage: u32,
}

fn replay(c: &Content, t: &Tower, s: &Trace) -> serde_json::Value {
    let tr = play_run(
        c,
        t,
        s.seed,
        BotConfig::new(Skill::Skilled, Strategy::FreePlay),
    );
    assert!(s.cleared && tr.run.won);
    assert_eq!(tr.floors.len(), c.floors);
    assert_eq!(s.battles.len(), tr.floors.len());
    for (a, b) in s.battles.iter().zip(&tr.floors) {
        assert_eq!(
            (a.won, a.turns, a.hit),
            (b.fight.winner, b.fight.turns, b.fight.biggest_hit)
        );
        assert_eq!(a.buys, b.bought_heroes);
        assert_eq!(a.actors.len(), b.team.len());
        for ((u, v), stat) in a.actors.iter().zip(&b.team).zip(&b.fight.stats) {
            assert_eq!(u.trigger, v.trigger);
            assert!(
                u.abilities
                    .iter()
                    .copied()
                    .eq(v.nodes.iter().map(|n| n.ability))
            );
            assert_eq!((u.fires, u.damage), (stat.triggers, stat.damage));
        }
    }
    // Probe saves the pre-fight shop. FloorRecord is captured after
    // StartFight increments the battle count of each deployed unit.
    let mut expected = s.board.as_ref().unwrap().team.clone();
    for u in &mut expected {
        u.battles += 1;
    }
    assert_eq!(tr.floors[8].team, expected);
    assert_eq!(tr.run.team, tr.floors.last().unwrap().team);
    json!({"seed":s.seed,"looks":tr.run.team.iter().map(|u|&u.looks).collect::<Vec<_>>()})
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 5, "final_teams CONTENT TOWER SAMPLE OUT THREADS");
    assert!(env::var_os("ALCHEMY_QUICK").is_none(), "full probes only");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let rows: Vec<Trace> = BufReader::new(fs::File::open(&a[2]).unwrap())
        .lines()
        .map(|r| serde_json::from_str::<Trace>(&r.unwrap()).unwrap())
        .filter(|s| s.cleared)
        .collect();
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for row in parallel_map(&rows, a[4].parse().unwrap(), |s| replay(&c, &t, s)) {
        writeln!(out, "{row}").unwrap();
    }
    out.flush().unwrap();
}

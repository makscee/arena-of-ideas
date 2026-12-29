//! Same boards with individual Grow signals muted, then independently regrown towers.
//! Only the offline example can enable the two-sided control.
use arena_alchemy::{
    Ability as A, Component as C, EventKind as E, Trigger as T, bot::replay::Shopper, *,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}

#[derive(Default, Serialize)]
struct Actions {
    grow: bool,
    supply: bool,
    listener: bool,
    hp_ear: bool,
    power_ear: bool,
    hp: u32,
    power: u32,
    other_hp: u32,
    other_power: u32,
    contested: u32,
}

impl Actions {
    fn observe(&mut self, f: &Fight) {
        for e in &f.events {
            match &e.kind {
                E::Node {
                    unit,
                    ability,
                    fizzle: false,
                    ..
                } if unit.starts_with('A') => {
                    self.grow |= *ability == A::Grow;
                    self.supply |= matches!(ability, A::Treant | A::Plague);
                }
                E::Trigger { unit, trigger, .. } if unit.starts_with('A') => {
                    self.listener |= *trigger == T::Asummon;
                    self.hp_ear |= *trigger == T::Ahp;
                    self.power_ear |= *trigger == T::Apower;
                    let Some(k) = e.cause else { continue };
                    let E::Node {
                        unit: source,
                        ability,
                        ..
                    } = &f.events[k].kind
                    else {
                        continue;
                    };
                    if !source.starts_with('A') {
                        continue;
                    }
                    match (*ability, *trigger) {
                        (A::Grow, T::Ahp) => self.hp += 1,
                        (A::Grow, T::Apower) => self.power += 1,
                        (A::Heal | A::Vitality, T::Ahp) => self.other_hp += 1,
                        (A::Strength, T::Apower) => self.other_power += 1,
                        _ => (),
                    }
                }
                E::Spent { dropped } => self.contested += dropped.len() as u32,
                _ => (),
            }
        }
    }
}

fn has(team: &[Unit], a: A) -> bool {
    team.iter().flat_map(|u| &u.nodes).any(|n| n.ability == a)
}

fn profile(team: &[Unit]) -> serde_json::Value {
    let uses = |t| team.iter().any(|u| u.trigger == t);
    json!({
        "grow":has(team,A::Grow),
        "old":has(team,A::Treant)||has(team,A::Plague)||uses(T::Asummon),
        "hp":uses(T::Ahp), "power":uses(T::Apower),
        "death":uses(T::Anydeath), "folla":team.iter().any(|u|u.looks.iter().any(|s|s=="Folla")),
        "scavenger":team.iter().any(|u|u.looks.iter().any(|s|s=="Scavenger"))
    })
}

fn load(c: &Content, file: &str) -> Tower {
    Tower::load(c, &fs::read_to_string(file).unwrap()).unwrap()
}

fn rematch(mut c: Content, a: &[String]) {
    assert_eq!(a.len(), 4, "CHECK SAMPLE OUT SEED");
    let t = load(&c, &a[0]);
    let sample = BufReader::new(fs::File::open(&a[1]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&a[2]).unwrap());
    let round: u32 = a[3].parse().unwrap();
    assert!(
        c.abilities
            .iter()
            .all(|(k, v)| (v.colour == Colour::Dragon) == (*k == A::Grow))
    );
    for line in sample.lines() {
        let Trace { seed, board } = serde_json::from_str(&line.unwrap()).unwrap();
        let Some(Board { team }) = board.filter(|b| has(&b.team, A::Grow)) else {
            writeln!(out, "{}", json!({"seed":seed,"n":0})).unwrap();
            continue;
        };
        let mut rng = Rng(seed ^ round);
        let mut outcomes = [0u32; 128];
        let mut sides = [[0u32; 7]; 2];
        let mut signals = Actions::default();
        for foe in &t.floors[8] {
            let z = rng.draw() & !1;
            for x in [z, z | 1] {
                let mut wins = 0;
                for i in 0..7 {
                    c.law.probe.mute_colour = (i == 0).then_some(Colour::Dragon);
                    c.law.probe.component = match i {
                        1..=3 => Some(C::GrowSignals {
                            hp: i == 2,
                            power: i == 3,
                        }),
                        5 => Some(C::GrowthPower),
                        6 => Some(C::GrowthHp),
                        _ => None,
                    };
                    let f = fight(
                        &c,
                        &team,
                        &foe.team,
                        x,
                        if i == 4 { Log::Full } else { Log::Result },
                    );
                    if i == 4 {
                        signals.observe(&f)
                    }
                    if f.winner == Winner::A {
                        wins |= 1 << i;
                        sides[(x & 1) as usize][i] += 1;
                    }
                }
                outcomes[wins] += 1;
            }
        }
        let sparse: Vec<_> = outcomes
            .into_iter()
            .enumerate()
            .filter(|(_, count)| *count > 0)
            .collect();
        writeln!(
            out,
            "{}",
            json!({"seed":seed,"n":2*t.floors[8].len(),
                "board":profile(&team),"sides":sides,"outcomes":sparse,"signals":signals})
        )
        .unwrap();
    }
}

#[derive(Default, Serialize)]
struct Climb {
    seed: u32,
    clear: bool,
    fights: u32,
    draws: u32,
    early: u32,
    fast: u32,
    fixed: usize,
    tests: usize,
    board: Option<serde_json::Value>,
    last: Actions,
    final_hp: bool,
    final_power: bool,
    bought: bool,
    ever: bool,
    held: bool,
    stacked: bool,
    fused: bool,
    rolled: bool,
}

fn climb(c: &Content, practice: &Tower, test: &Tower, check: &Tower, seed: u32) -> Climb {
    let mut r = Run::new(c, test, seed);
    let mut bot = Shopper::new(seed, true, false);
    let mut rng = Rng(seed ^ 0x39834211);
    let mut out = Climb {
        seed,
        ..Climb::default()
    };
    while !r.over {
        let floor = r.floor;
        let [opponent, roll, fight_seed, scoring] = std::array::from_fn(|_| rng.draw());
        r.opponent.team.clear();
        r.opponent.origin = Origin {
            wins: 0,
            losses: 0,
            strategy: String::new(),
        };
        r.rng = Rng(roll);
        bot.see(c, &r);
        let plan = bot.plan(c, practice, &r);
        assert_eq!(plan.last(), Some(&Action::StartFight));
        for action in plan {
            if action == Action::StartFight {
                break;
            }
            if let Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } = action {
                let u = &r.offers[offer].as_ref().unwrap().unit;
                out.bought |= u.nodes[0].ability == A::Grow;
            }
            out.stacked |= matches!(action, Action::BuyAndStack { .. } | Action::Stack { .. });
            out.rolled |= matches!(action, Action::Reroll);
            out.fused |= action == Action::Seal;
            r.act_with_log(c, test, action, Log::Result).unwrap();
        }
        r.validate(c).unwrap();
        assert!(r.opponent.team.is_empty());
        out.ever |= has(&r.team, A::Grow);
        if floor == 9 {
            out.board = Some(profile(&r.team));
            let mut probe = Rng(scoring);
            for foe in &check.floors[8] {
                let z = probe.draw() & !1;
                for x in [z, z | 1] {
                    let f = fight(c, &r.team, &foe.team, x, Log::Result);
                    out.tests += 1;
                    out.fixed += usize::from(f.winner == Winner::A);
                }
            }
        }
        if floor == 10 {
            out.held = has(&r.team, A::Grow);
            out.final_hp = r.team.iter().any(|u| u.trigger == T::Ahp);
            out.final_power = r.team.iter().any(|u| u.trigger == T::Apower);
        }
        r.opponent = test.pick(floor, &mut Rng(opponent)).clone();
        r.rng = Rng(fight_seed);
        let mode = if floor >= 8 { Log::Full } else { Log::Result };
        let f = r
            .act_with_log(c, test, Action::StartFight, mode)
            .unwrap()
            .unwrap();
        out.fights += 1;
        out.draws += u32::from(f.winner == Winner::Draw);
        if floor < 5 {
            out.early += 1;
            out.fast += u32::from(f.turns == 1);
        }
        if floor >= 8 {
            out.last.observe(&f)
        }
    }
    out.clear = r.won;
    if c.law.probe.suppress_grow_events {
        assert_eq!((out.last.hp, out.last.power), (0, 0));
    }
    out
}

fn world(mut c: Content, a: &[String]) {
    assert_eq!(
        a.len(),
        8,
        "PRACTICE CHECK OUTPUT TOWER SEED COUNT GROW_SEED CASE"
    );
    assert!(env::var_os("ALCHEMY_QUICK").is_none());
    c.law.probe.no_links = true;
    c.law.probe.suppress_grow_events = match a[7].as_str() {
        "silent" => true,
        "current" | "six" | "full" => false,
        _ => panic!("unknown test"),
    };
    let practice = load(&c, &a[0]);
    let check = load(&c, &a[1]);
    let seed: u32 = a[4].parse().unwrap();
    let n: u32 = a[5].parse().unwrap();
    let growth: u32 = a[6].parse().unwrap();
    let generated = grow_tower(&c, growth, 1, 0.35).0.sample(16);
    fs::write(&a[3], serde_json::to_string(&generated).unwrap()).unwrap();
    let test = load(&c, &a[3]);
    let mut writer = BufWriter::new(fs::File::create(&a[2]).unwrap());
    for i in 0..n {
        let row = climb(&c, &practice, &test, &check, seed + i);
        serde_json::to_writer(&mut writer, &row).unwrap();
        writeln!(writer).unwrap();
    }
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    let c = Content::load(&fs::read_to_string(&a[1]).unwrap()).unwrap();
    match a[0].as_str() {
        "rematch" => rematch(c, &a[2..]),
        "world" => world(c, &a[2..]),
        _ => panic!("expected world or rematch"),
    }
}

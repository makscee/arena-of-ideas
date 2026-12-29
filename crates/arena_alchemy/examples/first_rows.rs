//! Offline replay of the first two floors of finished climbs.
//! Keep the full tower for the bot's lookahead. No next opponent is exposed in play.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    battles: Vec<Recorded>,
}
#[derive(Deserialize)]
struct Recorded {
    won: Winner,
    turns: u32,
    hit: u32,
    buys: Vec<String>,
    actors: Vec<Printed>,
    mirror: bool,
    last: String,
}
#[derive(Deserialize)]
struct Printed {
    trigger: Trigger,
    abilities: Vec<Ability>,
    fires: u32,
    damage: u32,
}

fn signature(c: &Content, team: &[Unit]) -> Vec<Value> {
    team.iter()
        .map(|u| {
            let [name] = u.looks.as_slice() else {
                panic!("too early for a fusion")
            };
            let h = c.hero(name).unwrap();
            let [node] = u.nodes.as_slice() else {
                panic!("expected a starter")
            };
            assert_eq!(h.tier, 1);
            assert_eq!(
                (h.trigger, h.ability, h.p, h.hp),
                (u.trigger, node.ability, u.p, u.hp)
            );
            assert!(node.level >= h.level && node.parent < 0);
            json!({"hero":name,"level":node.level,"side":node.dir})
        })
        .collect()
}

fn summary(c: &Content, r: &FloorRecord, observed: &Recorded, seed: u32) -> Value {
    let t = &r.team;
    let u = &r.opponent.team;
    assert!(!t.is_empty() && !u.is_empty());
    assert_eq!(
        (observed.won, observed.turns, observed.hit),
        (r.fight.winner, r.fight.turns, r.fight.biggest_hit)
    );
    assert_eq!(r.bought_heroes, observed.buys);
    assert_eq!(t.len(), observed.actors.len());
    for ((a, b), s) in t.iter().zip(&observed.actors).zip(&r.fight.stats) {
        assert_eq!(a.trigger, b.trigger);
        assert!(
            a.nodes
                .iter()
                .map(|n| n.ability)
                .eq(b.abilities.iter().copied())
        );
        assert_eq!((s.triggers, s.damage), (b.fires, b.damage));
    }
    assert_eq!(
        observed.mirror,
        t.iter().map(|a| &a.looks).eq(u.iter().map(|b| &b.looks))
    );
    let mut rng = Rng(seed ^ 0xb852_4671);
    let mut wins = [0, 0];
    let mut drawn = [0, 0];
    for _ in 0..16 {
        let key = rng.draw() & !1;
        for i in [0, 1] {
            let f = fight(c, t, u, key | i as u32, Log::Result);
            wins[i] += i32::from(f.winner == Winner::A);
            drawn[i] += i32::from(f.winner == Winner::Draw);
        }
    }
    json!({"floor":r.floor,"own":signature(c,t),"enemy":signature(c,u),"stackBuys":r.stacked_heroes,
           "won":observed.won,"last":observed.last,"turns":observed.turns,"battles":32,"draws":drawn,"wins":wins})
}

fn replay(c: &Content, t: &Tower, s: &Trace) -> Value {
    let tr = play_run(
        c,
        t,
        s.seed,
        BotConfig::new(Skill::Skilled, Strategy::FreePlay),
    );
    assert!(s.battles.len() >= 2 && s.battles.len() == tr.floors.len());
    let mut visible = vec![];
    let mut shop = tr.floors[0].shop_start.clone();
    for a in &tr.actions {
        match a {
            Action::Buy { offer, .. } => {
                let hero = &shop.offers[*offer].as_ref().unwrap().unit.looks[0];
                assert_eq!(tr.floors[0].team[0].looks, [hero.clone()]);
                visible = shop
                    .offers
                    .iter()
                    .flatten()
                    .map(|o| o.unit.looks[0].clone())
                    .collect();
                break;
            }
            Action::Reroll | Action::Freeze { .. } => {
                shop.act_with_log(c, t, a.clone(), Log::Result).unwrap();
            }
            _ => panic!("expected a single purchase"),
        }
    }
    assert_eq!(visible.len(), c.offer_count(1));
    let early: Vec<_> = tr.floors[..2]
        .iter()
        .zip(&s.battles)
        .map(|(r, b)| summary(c, r, b, s.seed.wrapping_add(r.floor as u32 * 39713)))
        .collect();
    json!({"seed":s.seed,"visible":visible,"battles":early})
}
fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 4, "first_rows CONTENT TOWER SAMPLE OUT");
    assert!(env::var_os("ALCHEMY_QUICK").is_none(), "full probes only");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let rows = BufReader::new(fs::File::open(&a[2]).unwrap()).lines();
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for row in rows {
        let s: Trace = serde_json::from_str(&row.unwrap()).unwrap();
        writeln!(out, "{}", replay(&c, &t, &s)).unwrap();
    }
    out.flush().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn level_survives_without_donor() {
        let c = Content::default();
        let h = c.hero("Fighter").unwrap();
        let team = [stack(&make(&c, 1, h), &make(&c, 2, h)).unwrap()];
        let sig = signature(&c, &team);
        assert_eq!(sig.len(), 1);
        assert_eq!(sig[0]["hero"], "Fighter");
        assert_eq!(sig[0]["level"], 2 * h.level);
    }
    #[test]
    #[should_panic(expected = "too early")]
    fn reject_fused_rows() {
        let c = Content::default();
        let mut u = make(&c, 1, c.hero("Fighter").unwrap());
        u.looks.push("Keeper".into());
        signature(&c, &[u]);
    }
}

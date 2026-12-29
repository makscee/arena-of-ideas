//! Find actual save points on this private climb. Export a save only after
//! replaying every purchase with the same library, seed and grown tower.
//! The discovery rows contain no opponent. A validated save restores the
//! original opponent internally, exactly like a normal save in the client.
use arena_alchemy::{bot::replay::Shopper, *};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

fn hidden(mut r: Run) -> Run {
    r.opponent.team.clear();
    r.opponent.origin = Origin {
        wins: 0,
        losses: 0,
        strategy: String::new(),
    };
    r
}

fn trace(c: &Content, t: &Tower, seed: u32, mut out: impl Write) {
    let mut r = Run::new(c, t, seed);
    let mut bot = Shopper::new(seed, false, false);
    let mut prefix = vec![];
    while !r.over {
        let start = bot;
        let shop = r.clone();
        let k = prefix.len();
        let mut bought = vec![];
        bot.see(c, &r);
        let plan = bot.plan(c, t, &r);
        assert_eq!(plan.last(), Some(&Action::StartFight));
        for a in plan {
            if let Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } = a {
                bought.push(r.offers[offer].as_ref().unwrap().unit.looks[0].clone());
            }
            if matches!(a, Action::StartFight) {
                let row = json!({"kind":"shop","run":hidden(shop.clone()),"bot":start,"bought":bought,"actions":&prefix[..k]});
                writeln!(out, "{row}").unwrap();
            }
            if matches!(a, Action::StartFight | Action::Fuse { .. }) {
                let kind = if matches!(a, Action::StartFight) {
                    "ready"
                } else {
                    "fusion"
                };
                let row = json!({"kind":kind,"run":hidden(r.clone()),"next":a,"actions":prefix});
                writeln!(out, "{row}").unwrap();
            }
            r.act_with_log(c, t, a.clone(), Log::Result).unwrap();
            prefix.push(a);
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    run: Run,
    actions: Vec<Action>,
    kind: String,
    next: Option<Action>,
}

// Keep the same record as game/src/alchemy/score.rs and game.rs.
fn record(f: &Fight, team: &[Unit], best: &mut (u32, String)) {
    let Some(h) = f
        .events
        .iter()
        .filter_map(|ev| match &ev.kind {
            EventKind::Slam { kind, hits } if kind != "fatigue" => Some(hits),
            _ => None,
        })
        .flatten()
        .filter(|h| h.unit.starts_with('B'))
        .max_by_key(|h| h.total)
    else {
        return;
    };
    if h.total <= best.0 {
        return;
    }
    let mut by = BTreeMap::<&str, u64>::new();
    for p in &h.parts {
        if let Some(src) = p.src.as_deref() {
            *by.entry(src).or_default() += u64::from(p.a) * u64::from(p.c);
        }
    }
    let Some((src, _)) = by.into_iter().max_by_key(|(_, n)| *n) else {
        return;
    };
    let unit = src
        .strip_prefix('A')
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| team.get(i));
    *best = (h.total, unit.map(|u| u.id.to_string()).unwrap_or_default());
}

fn save(c: &Content, t: &Tower, entry: Entry) -> Value {
    assert!(!entry.run.over && entry.run.opponent.team.is_empty());
    let seed = entry.run.seed;
    let mut r = Run::new(c, t, seed);
    let mut best = (0, String::new());
    let mut path = vec![];
    for a in &entry.actions {
        let before = r.team.clone();
        if let Some(f) = r.act(c, t, a.clone()).unwrap() {
            path.push(f.winner == Winner::A);
            record(&f, &before, &mut best);
        }
    }
    r.validate(c).unwrap();
    assert_eq!(r, Run::replay(c, t, seed, &entry.actions).unwrap());
    assert_eq!(hidden(r.clone()), entry.run);
    assert_eq!(path.len() + 1, r.floor);
    assert_eq!(path.iter().filter(|&&b| b).count(), r.wins as usize);
    assert!(r.fusion.is_none());
    assert!(t.floors[r.floor - 1].iter().any(|o| o == &r.opponent));
    match entry.kind.as_str() {
        "shop" => assert!(
            entry
                .actions
                .last()
                .is_none_or(|a| matches!(a, Action::StartFight))
        ),
        "ready" | "fusion" => {
            let action = entry.next.unwrap();
            let mut clone = r.clone();
            let started = clone.act(c, t, action).unwrap().is_some();
            assert_eq!(started, entry.kind == "ready");
            assert_eq!(clone.fusion.is_some(), entry.kind == "fusion");
        }
        _ => panic!("unknown bookmark"),
    }
    json!({"run":r,"path":path,"best":{"hit":best.0,"unit":best.1},"top":[]})
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert!(
        args.len() >= 5,
        "casebook trace CONTENT TOWER SEED COUNT OUT or casebook save CONTENT TOWER PICKS OUT"
    );
    let c = Content::load(&fs::read_to_string(&args[1]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&args[2]).unwrap()).unwrap();
    let mut out = BufWriter::new(fs::File::create(args.last().unwrap()).unwrap());
    match args[0].as_str() {
        "trace" => {
            assert_eq!(args.len(), 6);
            let seed: u32 = args[3].parse().unwrap();
            for s in seed..seed + args[4].parse::<u32>().unwrap() {
                trace(&c, &t, s, &mut out);
            }
        }
        "save" => {
            assert_eq!(args.len(), 5);
            let mut examples = BTreeMap::new();
            for line in BufReader::new(fs::File::open(&args[3]).unwrap()).lines() {
                let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
                let key = row["key"].as_str().unwrap();
                assert!(
                    !key.is_empty() && key.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric())
                );
                let entry = serde_json::from_value(row.clone()).unwrap();
                assert!(
                    examples
                        .insert(key.to_owned(), save(&c, &t, entry))
                        .is_none()
                );
            }
            assert!(!examples.is_empty());
            serde_json::to_writer(&mut out, &examples).unwrap();
        }
        _ => panic!("expected trace or save"),
    }
    out.flush().unwrap();
}

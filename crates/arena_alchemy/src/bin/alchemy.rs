use arena_alchemy::*;
use std::io::{self, BufRead, BufReader, Write};
use std::time::Instant;

fn main() {
    if let Err(e) = go() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
const HELP: &str = "Zero-based places and offers. Commands:
buy OFFER [PLACE] | buy-stack OFFER INTO | sell PLACE
fuse FROM INTO | stack FROM INTO | swap | seal | cancel | reorder FROM TO
move PLACE KEY trigger|PARENT U|R|L | move PLACE KEY before KEY
reroll | freeze OFFER | fight | actions | help | quit
JSON Actions or a number from 'actions' also work.";

fn go() -> Result<(), Box<dyn std::error::Error>> {
    let c = Content::default();
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("bench") => {
            bench(&c);
            return Ok(());
        }
        // Who wakes whom among the heroes of the content on stdin, for the gallery's own check.
        Some("links") => {
            let c = Content::load(&io::read_to_string(io::stdin())?)?;
            // Side by side, with somebody else in the team: places decide too.
            let all: Vec<_> = c.heroes.iter().enumerate().map(|(i, h)| make(&c, i as u32, h)).collect();
            let mut other = all[0].clone();
            other.id = u32::MAX;
            for a in &all {
                for b in all.iter().filter(|b| b.id != a.id) {
                    let team = [a.clone(), b.clone(), other.clone()];
                    if let Some(l) = links(&c, &team).iter().find(|l| l.from == a.id && l.to == b.id) {
                        println!("{} {} {}", l.from, l.to, l.maybe);
                    }
                }
            }
            return Ok(());
        }
        Some("play") => {}
        _ => return Err("usage: alchemy bench | links | play [--seed N] [--file FILE]".into()),
    }
    let mut seed = 1;
    let mut input: Box<dyn BufRead> = Box::new(io::stdin().lock());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => seed = args.next().ok_or("missing seed")?.parse()?,
            path => {
                let file = if path == "--file" {
                    args.next().ok_or("missing file")?
                } else {
                    arg
                };
                input = Box::new(BufReader::new(std::fs::File::open(file)?));
            }
        }
    }
    let tower = Tower::default();
    let mut run = Run::new(&c, &tower, seed);
    println!("{HELP}");
    state(&c, &run);
    for line in input.lines() {
        let line = line?;
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        match s {
            "quit" => break,
            "help" => {
                println!("{HELP}");
                continue;
            }
            "actions" => {
                for (i, a) in run.legal_actions(&c).iter().enumerate() {
                    println!("{i} {a:?}")
                }
                continue;
            }
            _ => (),
        }
        match parse(s, &run, &c).and_then(|a| run.act(&c, &tower, a)) {
            Err(e) => {
                println!("Illegal action: {e}");
                continue;
            }
            Ok(Some(f)) => describe(&c, &f),
            Ok(None) => (),
        }
        state(&c, &run);
        if run.over {
            println!("{}", if run.won { "Champion!" } else { "Run over." });
            break;
        }
    }
    Ok(())
}

fn parse(line: &str, r: &Run, c: &Content) -> RulesResult<Action> {
    use Action::*;
    if let Ok(i) = line.parse::<usize>() {
        return r
            .legal_actions(c)
            .get(i)
            .cloned()
            .ok_or_else(|| "unknown action number".to_string());
    }
    if line.starts_with(['{', '"']) {
        return serde_json::from_str(line).map_err(|e| e.to_string());
    }
    let n = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("expected index, got {s}"))
    };
    let k = |s: &str| {
        s.parse::<u32>()
            .map_err(|_| format!("expected key, got {s}"))
    };
    Ok(
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["buy", o] => Buy {
                offer: n(o)?,
                place: r.team.len(),
            },
            ["buy", o, p] => Buy {
                offer: n(o)?,
                place: n(p)?,
            },
            ["buy-stack", o, i] => BuyAndStack {
                offer: n(o)?,
                into: n(i)?,
            },
            ["fuse", f, i] => Fuse {
                from: n(f)?,
                into: n(i)?,
            },
            ["stack", f, i] => Stack {
                from: n(f)?,
                into: n(i)?,
            },
            ["reorder", f, t] => Reorder {
                from: n(f)?,
                to: n(t)?,
            },
            ["move", p, x, "before", y] => MoveAbility {
                unit: n(p)?,
                key: k(x)?,
                to: Place::Before(k(y)?),
            },
            ["move", p, x, y, d] => MoveAbility {
                unit: n(p)?,
                key: k(x)?,
                to: Place::Arrow {
                    from: if *y == "trigger" { None } else { Some(k(y)?) },
                    dir: match *d {
                        "U" | "up" => Side::Up,
                        "L" | "left" => Side::Left,
                        "R" | "right" => Side::Right,
                        _ => return Err("use U, R or L".into()),
                    },
                },
            },
            ["sell", p] => Sell { unit: n(p)? },
            ["freeze", o] => Freeze { offer: n(o)? },
            ["reroll"] => Reroll,
            ["fight"] => StartFight,
            ["seal"] => Seal,
            ["cancel"] => Cancel,
            ["swap"] => SwapTrigger,
            _ => return Err("try help or actions".into()),
        },
    )
}

fn show(c: &Content, u: &Unit) {
    print!(
        "{} {}/{} {}",
        u.looks.join("+"),
        u.p,
        u.hp,
        c.triggers[&u.trigger].name
    );
    for n in u.view(c).nodes {
        let x = n.node;
        let up = if x.parent < 0 {
            "T".into()
        } else {
            u.nodes[x.parent as usize].key.to_string()
        };
        print!(
            "  {up}{}#{} {} {} ({})",
            match x.dir {
                Side::Up => "↑",
                Side::Right => "→",
                Side::Left => "←",
            },
            x.key,
            c.abilities[&x.ability].name,
            x.level,
            n.reach.whom
        )
    }
    println!()
}
fn state(c: &Content, r: &Run) {
    println!(
        "\nFloor {} | {} lives | {} gold | {} wins",
        r.floor, r.lives, r.gold, r.wins
    );
    if r.over {
        return;
    }
    for (i, s) in r.offers.iter().enumerate() {
        if let Some(o) = s {
            print!("Shop {i}{} ", if o.frozen { "*" } else { "" });
            show(c, &o.unit)
        } else {
            println!("Shop {i} —")
        }
    }
    for (i, u) in r.team.iter().enumerate() {
        print!("You  {i} ");
        show(c, u)
    }
    if let Some(f) = &r.fusion {
        println!(
            "Fusion open at {} | other trigger {}",
            f.unit, c.triggers[&f.other.trigger].name
        )
    }
    let _ = io::stdout().flush();
}
fn describe(c: &Content, f: &Fight) {
    use EventKind::*;
    for e in &f.events {
        match &e.kind {
            Begin | Done { .. } | Queue { .. } => (),
            Turn { n } => println!("--- Turn {n}"),
            Strike { unit, target, a } => println!("{unit} strikes {target} for {a}"),
            Trigger {
                unit, trigger, a, ..
            } => println!(
                "{unit} {} ({a}), {} left",
                c.triggers[trigger].name, e.budget
            ),
            Node {
                ability,
                a,
                c: count,
                targets,
                fizzle,
                sacrifice,
                ..
            } => {
                print!("  {} {a}×{count}", c.abilities[ability].name);
                if *fizzle {
                    print!(" fizzles")
                }
                if let Some(v) = sacrifice {
                    print!(" sacrifices {v}")
                }
                for x in targets {
                    print!(" → {} {:?}", x.unit, x.effect)
                }
                println!()
            }
            Death { unit, .. } => println!("{unit} dies"),
            Bomb { unit, n, .. } => println!("{unit} explodes for {n}"),
            Summon { unit, n } => println!("{unit} +{}/{n} from Skeleton", n.div_ceil(2)),
            Slam { hits, .. } | Fatigue { hits, .. } => {
                match &e.kind {
                    Fatigue { percent, .. } => print!("Fatigue {percent}%"),
                    Slam { kind, .. } => print!("Damage ({kind})"),
                    _ => unreachable!(),
                }
                for h in hits {
                    print!(
                        " | {} -{} ({} blocked) → {} HP",
                        h.unit,
                        h.lost,
                        h.soak,
                        e.after[&h.unit].hp.max(0)
                    )
                }
                println!()
            }
            Spent { dropped } => println!("Out of triggers, dropped {}", dropped.join(", ")),
            End { winner } => println!("Winner {winner:?}"),
        }
    }
}
fn bench(c: &Content) {
    let mut rng = Rng(7);
    let mut team = || {
        (0..5)
            .map(|id| make(c, id, &c.heroes[rng.index(c.heroes.len())]))
            .collect::<Vec<_>>()
    };
    let samples: Vec<_> = (0..1024).map(|_| (team(), team())).collect();
    let mut turns = 0u64;
    let mut draws = 0;
    let mut spent = 0;
    let count = 500_000;
    let start = Instant::now();
    for i in 0..count {
        let (a, b) = &samples[i % samples.len()];
        let f = std::hint::black_box(fight(c, a, b, i as u32, Log::Result));
        turns += u64::from(f.turns);
        draws += usize::from(f.winner == Winner::Draw);
        spent += f
            .triggers_per_turn
            .iter()
            .filter(|&&n| n == c.budget)
            .count()
    }
    let elapsed = start.elapsed().as_nanos();
    println!(
        "{} fights/s ({} random 5v5 fights, {} turns, {} draws, {} turns used all triggers, {} ms)",
        count as u128 * 1_000_000_000 / elapsed,
        count,
        turns,
        draws,
        spent,
        elapsed / 1_000_000
    )
}

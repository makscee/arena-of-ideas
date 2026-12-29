//! Blind shopping and matched rematches for the second playtest.
//! See alchemy/second-playtest/seek.md for the denominators and replay protocol.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env, fs,
    io::{BufWriter, Write},
    path::Path,
};

#[path = "seek/evidence.rs"]
mod evidence;
#[path = "seek/plan.rs"]
mod plan;
#[path = "seek/replay.rs"]
mod replay;
#[path = "seek/shop.rs"]
mod shop;
use evidence::{Evidence, inspect};
use plan::{GOALS, Goal, Recipe, options};
use shop::{Access, Shopper, View, mark};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Keep the exact START and ROUTE streams used by pool_eval/field.rs. The
// extra opponent sample uses its own stream, outside the shop and combat.
fn stream(field: u32, domain: u64, index: u32) -> u32 {
    let mut x = ((u64::from(field) << 32) | u64::from(index)) ^ domain;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)) as u32
}
const START: u64 = 0x00d3_4ae2_c3b8_c612;
const ROUTE: u64 = 0xede2_5ff9_7eac_0221;
const PANEL: u64 = 0x7365_656b_7061_6972;

#[derive(Default, Serialize)]
struct Pairs {
    fights: u32,
    fired: u32,
    effective: u32,
    restored_fights: u32,
    restored_hp: u64,
    wins: u32,
    muted_wins: u32,
    gained: u32,
    lost: u32,
    reversed_wins: u32,
    reversed_effective: u32,
}
#[derive(Default, Serialize)]
struct Panel {
    all: Pairs,
    eligible: Pairs,
}
#[derive(Serialize, Deserialize)]
struct Observation {
    floor: usize,
    opponent: usize,
    seed: u32,
    evidence: Evidence,
    result: Winner,
    muted: Winner,
    reverse: Option<(Winner, Evidence)>,
}
impl Pairs {
    fn add(&mut self, o: &Observation) {
        let win = o.result == Winner::A;
        let muted = o.muted == Winner::A;
        self.fights += 1;
        self.fired += o.evidence.fired as u32;
        self.effective += (!o.evidence.events.is_empty()) as u32;
        self.restored_fights += (o.evidence.restored > 0) as u32;
        self.restored_hp += u64::from(o.evidence.restored);
        self.wins += win as u32;
        self.muted_wins += muted as u32;
        self.gained += (win && !muted) as u32;
        self.lost += (!win && muted) as u32;
        if let Some((result, ev)) = &o.reverse {
            self.reversed_wins += (*result == Winner::A) as u32;
            self.reversed_effective += (!ev.events.is_empty()) as u32;
        }
    }
}

#[derive(Default, Serialize)]
struct Totals {
    starts: u32,
    offered: u32,
    affordable: u32,
    bought: u32,
    assembled: u32,
    fired: u32,
    effective: u32,
    declined: u32,
    effective_after_decline: u32,
    matched_recoveries: u32,
    first_by_build: BTreeMap<String, u32>,
    actual: Panel,
    rematches: Panel,
}

#[derive(Serialize, Deserialize)]
struct Record {
    goal: Goal,
    skip: Option<String>,
    index: u32,
    seed: u32,
    route: Vec<usize>,
    keys: [u32; 3],
    names: Vec<String>,
    actions: Vec<Action>,
    access: Access,
    fights: Vec<Observation>,
    first_rematch: Option<Observation>,
}

struct Field {
    c: Content,
    tower: Tower,
    field: u32,
    limit: usize,
}
struct Match<'a> {
    c: &'a Content,
    control: &'a Content,
    team: &'a [Unit],
    reverse: Option<Vec<Unit>>,
    floor: usize,
    shopper: &'a Shopper<'a>,
}
impl Match<'_> {
    fn score(&self, index: usize, enemy: &[Unit], f: &Fight, panel: &mut Panel) -> Observation {
        let g = self.shopper.goal;
        let mut keys = self.shopper.keys;
        let evidence = inspect(g, keys, f);
        assert!(
            evidence.events.is_empty() || evidence.eligible,
            "{g:?} without opportunity"
        );
        let muted = fight(self.control, self.team, enemy, f.seed, Log::Result).winner;
        let reverse = self.reverse.as_ref().map(|team| {
            let other = if g == Goal::RobSiphon {
                Goal::SiphonRob
            } else {
                Goal::RobSiphon
            };
            let replay = fight(self.c, team, enemy, f.seed, Log::Full);
            keys.swap(0, 1);
            (replay.winner, inspect(other, keys, &replay))
        });
        let o = Observation {
            floor: self.floor,
            opponent: index,
            seed: f.seed,
            evidence,
            result: f.winner,
            muted,
            reverse,
        };
        panel.all.add(&o);
        if o.evidence.eligible {
            panel.eligible.add(&o)
        }
        o
    }
}

// Legal alternative for the order test. Preserve the trigger, opening target,
// both levels, stats and row. The second node must point back to Same.
fn reversed(c: &Content, tower: &Tower, r: &Run, s: &Shopper) -> Result<Option<Vec<Unit>>> {
    if !matches!(s.goal, Goal::RobSiphon | Goal::SiphonRob) {
        return Ok(None);
    }
    let mut copy = r.clone();
    let [first, second, _] = s.keys;
    let unit = r.team.iter().position(|u| u.nodes[0].key == first).unwrap();
    let to = Place::Before(first);
    copy.act(
        c,
        tower,
        Action::MoveAbility {
            unit,
            key: second,
            to,
        },
    )?;
    let to = Place::Arrow {
        from: Some(second),
        dir: Side::Up,
    };
    copy.act(
        c,
        tower,
        Action::MoveAbility {
            unit,
            key: first,
            to,
        },
    )?;
    let u = &copy.team[unit];
    assert_eq!(
        (u.nodes[0].key, u.nodes[0].dir, u.nodes[1].parent),
        (second, r.team[unit].nodes[0].dir, 0)
    );
    Ok(Some(copy.team))
}

fn visit(
    c: &Content,
    tower: &Tower,
    r: &mut Run,
    s: &mut Shopper,
    actions: &mut Vec<Action>,
) -> Result<()> {
    for _ in 0..100 {
        let v = View {
            floor: r.floor,
            gold: r.gold,
            offers: &r.offers,
            team: &r.team,
        };
        let todo = if let Some(a) = s.shop(c, v) {
            vec![a]
        } else {
            let tx = s.fusion(c, &r.team);
            if tx.is_empty() {
                for a in s.wire(c, &r.team).into_iter().chain(s.order(&r.team)) {
                    r.act(c, tower, a.clone())?;
                    actions.push(a);
                }
                r.validate(c)?;
                return Ok(());
            }
            tx
        };
        for a in todo {
            r.act(c, tower, a.clone())?;
            actions.push(a);
        }
    }
    Err(format!("shopping loop on floor {} for {:?}", r.floor, s.goal).into())
}

struct Study<'a> {
    field: &'a Field,
    goal: Goal,
    options: Vec<Recipe<'a>>,
    eligible: Vec<Vec<usize>>,
}
impl Study<'_> {
    fn run(
        &self,
        index: u32,
        skip: Option<&str>,
        control: &mut Content,
        out: &mut Totals,
    ) -> Result<Record> {
        let Field {
            c,
            tower,
            field,
            limit,
        } = self.field;
        let seed = stream(*field, START, index);
        let mut route_rng = Rng(stream(*field, ROUTE, index));
        let route: Vec<_> = tower
            .floors
            .iter()
            .map(|v| route_rng.index(v.len()))
            .collect();
        let actual = Tower {
            floors: tower
                .floors
                .iter()
                .zip(&route)
                .map(|(row, &i)| vec![row[i].clone()])
                .collect(),
        };
        let mut run = Run::new(c, &actual, seed);
        let mut s = Shopper::new(self.goal, &self.options, skip);
        let mut actions = vec![];
        let mut fights = vec![];
        let mut first_rematch = None;
        while !run.over && run.floor <= 7 {
            let n = run.floor;
            visit(c, &actual, &mut run, &mut s, &mut actions)?;
            actions.push(Action::StartFight);
            if !s.ready(&run.team) {
                run.act_with_log(c, &actual, Action::StartFight, Log::Result)?;
                continue;
            }
            mark(&mut s.access.assembled, n);
            let reverse = reversed(c, &actual, &run, &s)?;
            let team = run.team.clone();
            let f = run.act(c, &actual, Action::StartFight)?.unwrap();
            let row = &tower.floors[n - 1];
            let j = route[n - 1];
            control.law.probe.omit_node = Some(s.keys[self.goal.core()]);
            let m = Match {
                c,
                control,
                team: &team,
                reverse,
                floor: n,
                shopper: &s,
            };
            let o = m.score(j, &row[j].team, &f, &mut out.actual);
            // After locking the team, rematch a uniform sample of other actual
            // tower teams from the same floor. No rematch changes the climb.
            if skip.is_none() && self.goal.conditional() && *limit > 0 {
                let mut candidates: Vec<_> = self.eligible[n - 1]
                    .iter()
                    .copied()
                    .filter(|&k| k != j)
                    .collect();
                let mut rng = Rng(stream(*field, PANEL + n as u64, index));
                for _ in 0..candidates.len().min(*limit) {
                    let k = candidates.swap_remove(rng.index(candidates.len()));
                    let enemy = &row[k].team;
                    let replay = fight(c, &team, enemy, f.seed, Log::Full);
                    let obs = m.score(k, enemy, &replay, &mut out.rematches);
                    if !obs.evidence.events.is_empty() && first_rematch.is_none() {
                        first_rematch = Some(obs)
                    }
                }
            }
            if o.evidence.fired {
                mark(&mut s.access.fired, n)
            }
            if !o.evidence.events.is_empty() {
                mark(&mut s.access.effective, n)
            }
            fights.push(o);
        }
        let a = &s.access;
        let all = |vals: &[usize]| vals[..self.goal.count()].iter().all(|&x| x > 0);
        out.starts += 1;
        out.offered += all(&a.offered) as u32;
        out.affordable += all(&a.affordable) as u32;
        out.bought += all(&a.bought) as u32;
        out.assembled += (a.assembled > 0) as u32;
        out.fired += (a.fired > 0) as u32;
        out.declined += (a.declined > 0) as u32;
        if a.effective > 0 {
            out.effective += 1;
            out.first_by_build.entry(s.names.join("+")).or_insert(index);
            out.effective_after_decline += (a.declined > 0 && a.declined <= a.effective) as u32;
        }
        Ok(Record {
            goal: self.goal,
            skip: skip.map(String::from),
            index,
            seed,
            route,
            keys: s.keys,
            names: s.names,
            actions,
            access: s.access,
            fights,
            first_rematch,
        })
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() == 4 && args[0] == "replay" {
        return replay::verify(&args[1], &args[2], Path::new(&args[3]));
    }
    if !(5..=7).contains(&args.len()) {
        return Err("seek CONTENT TOWER OUTPUT_DIR FIELD STARTS [REMATCHES=4] [GOAL_CSV]".into());
    }
    let c = Content::load_trial(&fs::read_to_string(&args[0])?)?;
    let tower = Tower::load(&c, &fs::read_to_string(&args[1])?)?;
    let field = args[3].parse::<u32>()?;
    let starts = args[4].parse::<u32>()?;
    let limit = args.get(5).map(|x| x.parse()).transpose()?.unwrap_or(4);
    if starts == 0
        || c.heroes.len() != 90
        || tower.floors.len() != c.floors
        || tower.floors.iter().flatten().any(|o| {
            !o.origin
                .strategy
                .starts_with(&format!("pool_eval/{field}/"))
        })
    {
        return Err("expected positive starts and the matching 90-hero pool_eval field".into());
    }
    let dir = Path::new(&args[2]);
    fs::create_dir_all(dir)?;
    let mut writer = BufWriter::new(fs::File::create(dir.join("starts.jsonl"))?);
    let mut totals = vec![];
    let mut control = c.clone();
    let input = Field {
        c,
        tower,
        field,
        limit,
    };
    for &goal in GOALS {
        let name = serde_json::to_value(goal)?.as_str().unwrap().to_owned();
        if args
            .get(6)
            .is_some_and(|csv| !csv.split(',').any(|s| s == name))
        {
            continue;
        }
        let options = options(&input.c, goal);
        let eligible = input
            .tower
            .floors
            .iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .filter_map(|(i, o)| goal.screen(&o.team).then_some(i))
                    .collect()
            })
            .collect();
        let study = Study {
            field: &input,
            goal,
            options,
            eligible,
        };
        let mut main = Totals::default();
        let mut successes = BTreeMap::new();
        let mut frequency = BTreeMap::new();
        for index in 0..starts {
            let r = study.run(index, None, &mut control, &mut main)?;
            serde_json::to_writer(&mut writer, &r)?;
            writeln!(writer)?;
            if r.access.effective > 0 {
                for h in &r.names {
                    *frequency.entry(h.clone()).or_insert(0u32) += 1;
                }
                successes.insert(index, r.names);
            }
        }
        // Diagnostic leave-one-supplier-out replay. Exclude the most frequent
        // successful supplier for which another complete recipe exists.
        let skip = frequency
            .iter()
            .filter(|(h, _)| {
                study
                    .options
                    .iter()
                    .any(|r| r.iter().all(|s| s.name.as_str() != h.as_str()))
            })
            .max_by_key(|(_, n)| *n)
            .map(|(name, _)| name);
        let mut missed = Totals::default();
        let mut matched = 0;
        if let Some(h) = skip {
            for index in 0..starts {
                let r = study.run(index, Some(h), &mut control, &mut missed)?;
                if successes.get(&index).is_some_and(|names| names.contains(h)) {
                    matched += 1;
                    if r.access.effective > 0
                        && r.access.declined > 0
                        && r.access.declined <= r.access.effective
                    {
                        missed.matched_recoveries += 1;
                    }
                }
                serde_json::to_writer(&mut writer, &r)?;
                writeln!(writer)?;
            }
        }
        writer.flush()?;
        eprintln!(
            "{name:17} affordable {:4} assembled {:4} fired {:4} effective {:4}/{starts}  builds {:3}  missed {skip:?} {}/{matched}  panel {}/{}",
            main.affordable,
            main.assembled,
            main.fired,
            main.effective,
            main.first_by_build.len(),
            missed.matched_recoveries,
            main.rematches.eligible.effective,
            main.rematches.eligible.fights
        );
        totals.push(json!({"goal":goal,"recipes":study.options.len(),"roles":goal.count(),"mute_role":goal.core(),
            "primary":main,"skip":skip,"matched":matched,"alternative":missed}));
    }
    if totals.is_empty() {
        return Err("no matching goals".into());
    }
    fs::write(
        dir.join("summary.json"),
        serde_json::to_string_pretty(&json!({
            "rules_version":input.c.rules_version,"fingerprint":input.c.fingerprint(),"field":field,"starts":starts,
            "max_rematches":limit,"goals":totals
        }))?,
    )?;
    Ok(())
}

#[cfg(test)]
#[path = "seek/tests.rs"]
mod tests;

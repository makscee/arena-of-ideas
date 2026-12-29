use super::{Result, Shopper, audit::Common, visit};
use arena_alchemy::*;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

// Domain-separated SplitMix64 finalization into the game's 32-bit seed space.
pub const START: u64 = 0x00d3_4ae2_c3b8_c612;
const ROUTE: u64 = 0xede2_5ff9_7eac_0221;
const PRACTICE: u64 = 0x37a0_06c7_a5e8_1455;
const BOOTSTRAP: u64 = 0x19a6_6f55_c41b_2781;
const GROW: u64 = 0x1d28_76d0_ad16_baab;
const DRILL: u64 = 0x626e_6b4a_130f_6bb0;
const COMMON: u64 = 0xe7d2_a733_b87c_0340;

pub fn stream(field: u32, domain: u64, index: u32) -> u32 {
    let mut x = ((u64::from(field) << 32) | u64::from(index)) ^ domain;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)) as u32
}

pub fn shopper<'a>(
    c: &'a Content,
    policy: &'a str,
    practice: &'a Tower,
    index: u32,
    floor: usize,
) -> Shopper<'a> {
    // Training opponent selection depends on the ordinal of a practice exercise only.
    // In particular it never depends on which field, tower, shop seed or hero won.
    let mut r = Rng(stream(floor as u32, DRILL, index));
    let samples = match policy {
        "simple" | "careful" | "stats" => 0,
        _ => 4,
    };
    let practice = (0..samples)
        .map(|_| (practice.pick(floor, &mut r).team.as_slice(), r.draw()))
        .collect();
    Shopper {
        c,
        policy,
        practice,
        rolls: 0,
    }
}

// Only teams fielded on a real visit survive. No placeholder, promotion, or
// strongest-of-N selection is used to fill a missing floor.
fn grow(c: &Content, previous: &Tower, training: &Tower, field: u32, domain: u64) -> Result<Tower> {
    let mut floors = vec![vec![]; c.floors];
    let practice = domain != GROW;
    let count = if practice { 96 } else { 192 };
    for i in 0..count * 4 {
        let policy = if practice {
            if i % 4 == 0 { "simple" } else { "careful" }
        } else {
            ["simple", "careful", "rollout", "rollout"][i as usize % 4]
        };
        let seed = stream(field, domain, i);
        let mut run = Run::new(c, previous, seed);
        while !run.over {
            let n = run.floor;
            let bot = shopper(c, policy, training, i + 1_000_000, n);
            visit(c, previous, &mut run, bot, None);
            floors[n - 1].push(Opponent {
                team: run.team.clone(),
                origin: Origin {
                    strategy: format!("pool_eval/{field}/{policy}/{seed}"),
                    wins: run.wins,
                    losses: run.losses,
                },
            });
            run.act_with_log(c, previous, Action::StartFight, Log::Result)?;
        }
        if i + 1 >= count && floors.iter().all(|row| row.len() >= 8) {
            break;
        }
    }
    if floors.iter().any(|row| row.len() < 8) {
        return Err("fewer than eight legal teams reached a floor during growth".into());
    }
    Ok(Tower { floors })
}

#[derive(Deserialize)]
struct Bank {
    content: PathBuf,
    tower: PathBuf,
}
#[derive(Deserialize)]
struct Manifest {
    banks: Vec<Bank>,
}

fn load_tower(c: &Content, raw: &str) -> Result<Tower> {
    let t = Tower::load(c, raw)?;
    if t.floors.len() != c.floors {
        return Err("wrong number of floors".into());
    }
    Ok(t)
}

fn common(c: &Content, path: &Path) -> Result<Vec<Tower>> {
    let raw = fs::read_to_string(path)?;
    if let Ok(Manifest { banks }) = serde_json::from_str(&raw) {
        if banks.is_empty() {
            return Err("empty common bank".into());
        }
        let dir = path.parent().unwrap();
        banks
            .into_iter()
            .map(|b| {
                // load_trial checks all v2 rules and rejects any difference except the roster.
                let author = Content::load_trial(&fs::read_to_string(dir.join(b.content))?)?;
                load_tower(&author, &fs::read_to_string(dir.join(b.tower))?)
            })
            .collect()
    } else {
        Ok(vec![load_tower(c, &raw)?])
    }
}

pub struct Field {
    pub c: Content,
    pub fingerprint: String,
    pub seed: u32,
    tower: Tower,
    pub practice: Tower,
    banks: Vec<Tower>,
}

impl Field {
    pub fn load(c: Content, dir: &Path, seed: u32, bank: Option<&Path>) -> Result<Self> {
        let banks = bank
            .map(|path| common(&c, path))
            .transpose()?
            .unwrap_or_default();
        let path = dir.join("tower.json");
        let cold = Tower::placeholder(&c);
        let practice = grow(&c, &cold, &cold, 0, PRACTICE)?;
        let tower = if path.try_exists()? {
            let existing = load_tower(&c, &fs::read_to_string(&path)?)?;
            let id = format!("pool_eval/{seed}/");
            if existing.floors.iter().flatten().any(|o| {
                o.origin.strategy.starts_with("pool_eval/") && !o.origin.strategy.starts_with(&id)
            }) {
                return Err("tower belongs to another field, choose a fresh directory".into());
            }
            existing
        } else {
            let bootstrap = grow(&c, &cold, &cold, seed, BOOTSTRAP)?;
            let tower = grow(&c, &bootstrap, &practice, seed, GROW)?;
            let raw = tower.trial_json(&c);
            let validated = load_tower(&c, &raw)?;
            fs::write(&path, raw)?;
            validated
        };
        let fingerprint = c.fingerprint();
        eprintln!(
            "field {seed} content {fingerprint} opponents {:?}",
            tower.floors.iter().map(Vec::len).collect::<Vec<_>>()
        );
        Ok(Self {
            c,
            fingerprint,
            seed,
            tower,
            practice,
            banks,
        })
    }

    pub fn route(&self, index: u32) -> (Tower, Vec<usize>) {
        let mut rng = Rng(stream(self.seed, ROUTE, index));
        let opponents: Vec<_> = self
            .tower
            .floors
            .iter()
            .map(|row| rng.index(row.len()))
            .collect();
        let floors = self
            .tower
            .floors
            .iter()
            .zip(&opponents)
            .map(|(row, &i)| vec![row[i].clone()])
            .collect();
        (Tower { floors }, opponents)
    }

    pub fn compare(&self, team: &[Unit], index: u32, floor: usize) -> Vec<Common> {
        if !matches!(floor, 5 | 8 | 10) {
            return vec![];
        }
        let start = stream(self.seed, COMMON, index);
        let mut rng = Rng(stream(start, COMMON + 1, floor as u32));
        let mut out = vec![];
        for (source, bank) in self.banks.iter().enumerate() {
            let row = &bank.floors[floor - 1];
            let n = row.len().min(4);
            let mut selected = [0; 4];
            for j in 0..n {
                let mut opponent = rng.index(row.len());
                while selected[..j].contains(&opponent) {
                    opponent = rng.index(row.len());
                }
                selected[j] = opponent;
                let seed = rng.draw() & !1;
                let results = [seed, seed | 1]
                    .map(|s| fight(&self.c, team, &row[opponent].team, s, Log::Result).winner);
                out.push(Common {
                    source,
                    opponent,
                    seed,
                    results,
                });
            }
        }
        out
    }
}

//! Exploratory cross-play. Use pre-existing final boards, never reshop against a revealed enemy.
use arena_alchemy::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::{env, fs};
#[derive(Deserialize)]
struct Entry {
    rules_version: u32,
    fingerprint: String,
    field: u32,
    index: u32,
    policy: String,
    floor: usize,
    team: Vec<Unit>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::args().nth(1).expect("roster folder"));
    let c = Content::load_trial(&fs::read_to_string(root.join("content.json"))?)?;
    let fingerprint = c.fingerprint();
    let folder = root.join("confirm");
    let mut out = String::from(
        "rules_version,fingerprint,field,policy,against,started,reached,enemy_teams,bouts,won,draw,enemy_ability_present,won_against_present\n",
    );
    for f in 0..6 {
        let dir = folder.join(f.to_string());
        let mut groups = BTreeMap::<String, Vec<Entry>>::new();
        let mut starts = BTreeMap::<String, usize>::new();
        for line in BufReader::new(fs::File::open(dir.join("runs.jsonl"))?).lines() {
            let r: Entry = serde_json::from_str(&line?)?;
            assert_eq!(r.fingerprint, fingerprint);
            assert_eq!(r.rules_version, c.rules_version);
            assert_eq!(r.field, 755800 + f);
            *starts.entry(r.policy.clone()).or_default() += 1;
            if r.floor == c.floors {
                groups.entry(r.policy.clone()).or_default().push(r);
            }
        }
        for (policy, n) in starts {
            assert_eq!(n, 256);
            let empty = Vec::new();
            let teams = groups.get(&policy).unwrap_or(&empty);
            for target in [
                "rollout",
                "death",
                "lifeblood",
                "summons",
                "fortress",
                "plague",
                "gunline",
                "grove",
                "sacrifice",
                "berserk",
            ] {
                let foes = &groups[target];
                let mut wins = 0;
                let mut ties = 0;
                let mut bouts = 0;
                let mut present = 0;
                let mut vs_present = 0;
                for r in teams {
                    // All buyers with a given start face the same eight distinct
                    // other starts per policy and both initiatives.
                    let mut rng = Rng(1_007_211 + f * 10_000 + r.index);
                    let mut available = foes
                        .iter()
                        .filter(|v| v.index != r.index)
                        .collect::<Vec<_>>();
                    for _ in 0..8 {
                        let foe = available.swap_remove(rng.index(available.len()));
                        let active = foe.team.iter().any(|u| match target {
                            "death" => u.trigger == Trigger::Edeath,
                            _ => u.nodes.iter().any(|node| match target {
                                "rollout" => true,
                                "lifeblood" => {
                                    matches!(node.ability, Ability::Grow | Ability::Vitality)
                                }
                                "summons" => matches!(
                                    node.ability,
                                    Ability::Treant | Ability::Plague | Ability::Reanimate
                                ),
                                "fortress" => node.ability == Ability::Shield,
                                "plague" => node.ability == Ability::Plague,
                                "gunline" => matches!(
                                    node.ability,
                                    Ability::Shot | Ability::Ricochet | Ability::Split
                                ),
                                "grove" => node.ability == Ability::Treant,
                                "sacrifice" => {
                                    matches!(node.ability, Ability::Bone | Ability::Reanimate)
                                }
                                "berserk" => node.ability == Ability::Strength,
                                _ => unreachable!(),
                            }),
                        });
                        let seed = rng.draw() & !1;
                        for s in [seed, seed | 1] {
                            let w = fight(&c, &r.team, &foe.team, s, Log::Result).winner;
                            wins += usize::from(w == Winner::A);
                            ties += usize::from(w == Winner::Draw);
                            present += usize::from(active);
                            vs_present += usize::from(active && w == Winner::A);
                            bouts += 1;
                        }
                    }
                }
                out += &format!(
                    "2,{fingerprint},{},{policy},{target},{n},{},{},{bouts},{wins},{ties},{present},{vs_present}\n",
                    755800 + f,
                    teams.len(),
                    foes.len()
                );
            }
        }
    }
    fs::write(folder.join("duels.csv"), out)?;
    Ok(())
}

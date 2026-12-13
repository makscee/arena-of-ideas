//! Local campaign. The daily network pool keeps its original eight-round rules.
use crate::{
    async_pvp::{
        ChampionRecord, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY, TabletopOpponent,
        seeded_archetype_ghosts, tabletop_pinned_champion,
    },
    grid_cards::GridCatalog,
    grid_combat::GridSlotInput,
    grid_run::GridRunState,
};

pub const DEFAULT_ROUNDS: u32 = 10;
pub const TIER_IV_ROUND: u32 = 7;
pub const LENGTHS: [u32; 3] = [8, 10, 12];

pub fn fresh_seed() -> u64 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(std::time::SystemTime::now())
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^ (x >> 31)
}

// A shuffled rotation, independent of all shop actions. Each six-round block
// visits every family, with no repeat at the boundary.
pub fn family(seed: u64, round: u32) -> usize {
    let mut previous = usize::MAX;
    for block in 0..=(round - 1) / 6 {
        let mut ids = [0, 1, 2, 3, 4, 5];
        let mut key = mix(seed ^ u64::from(block).wrapping_mul(0x94D049BB133111EB));
        for i in (1..6).rev() {
            key = mix(key);
            ids.swap(i, key as usize % (i + 1));
        }
        if ids[0] == previous {
            ids.swap(0, 1);
        }
        if block == (round - 1) / 6 {
            return ids[((round - 1) % 6) as usize];
        }
        previous = ids[5];
    }
    unreachable!()
}

pub fn campaign(seed: u64, rounds: u32) -> GridRunState {
    assert!(LENGTHS.contains(&rounds));
    let mut run = GridRunState::new(GridCatalog::campaign(), seed);
    run.final_round = rounds;
    run.tier_four = Some(TIER_IV_ROUND);
    run
}

pub fn champion(run: &GridRunState) -> ChampionRecord {
    let mut c =
        tabletop_pinned_champion(&run.catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY);
    c.board.round = run.final_round;
    // The seed chooses the plan. Longer routes upgrade the visible formation.
    let variant = mix(run.seed) % 3;
    let b = &mut c.board.slots;
    if variant == 2 {
        b[0] = Some(GridSlotInput::base("venom_vial"));
        b[1] = Some(GridSlotInput::base("alchemist"));
        b[2] = Some(GridSlotInput::base("mirror_trap"));
        b[6] = Some(GridSlotInput::base("eternal_spring"));
    } else if variant == 0 {
        b[1] = Some(GridSlotInput::base("necromancer"));
        b[6] = Some(GridSlotInput::base("death_choir"));
        b[8] = Some(GridSlotInput::golden("soul_furnace"));
    }
    if run.final_round >= 10 {
        if variant == 1 {
            b[6] = Some(GridSlotInput::base("guardian_angel"));
        }
        if variant == 0 {
            b[1] = Some(GridSlotInput::golden("necromancer"));
        }
        if variant == 2 {
            b[5] = Some(GridSlotInput::golden("thorn_wall"));
        }
    }
    if run.final_round == 12 {
        b[6].as_mut().unwrap().golden = true;
        b[3] = Some(GridSlotInput::golden("war_horn"));
    }
    c.champion_id = format!("local-{}-{variant}", run.final_round);
    c
}

pub fn opponent(run: &GridRunState, c: &ChampionRecord) -> TabletopOpponent {
    let r = run.round;
    if r >= run.final_round {
        return TabletopOpponent {
            round: r,
            is_champion: true,
            label: c.player_tag.clone(),
            ghost_id: None,
            board: c.board.slots.clone(),
        };
    }
    let id = family(run.seed, r);
    let g = seeded_archetype_ghosts(&run.catalog, DEFAULT_POOL_VERSION, r.min(7)).swap_remove(id);
    let mut b = g.board.slots;
    // Two isolated Hermits and trap plus poison were responsible for
    // two thirds of opening losses. Teach one threat at a time.
    if r == 1 {
        let pair = match id {
            1 => Some([(0, "vampire"), (5, "pyromancer")]),
            3 => Some([(0, "hermit"), (1, "tax_shrine")]),
            4 => Some([(2, "mirror_trap"), (7, "pyromancer")]),
            _ => None,
        };
        if let Some(pair) = pair {
            b = Default::default();
            for (slot, card) in pair {
                b[slot] = Some(GridSlotInput::base(card));
            }
        }
    }
    let goals = [2, 3, 6, 7, 7, 8, 8, 9, 9, 9, 9];
    let target = goals[(r - 1) as usize];
    // From round three, each family telegraphs a real, positioned threat.
    if r >= 3 {
        let plans = [
            ("war_horn", "pyromancer", "time_spiral"),
            ("necromancer", "blood_altar", "death_choir"),
            ("sun_idol", "bastion", "guardian_angel"),
            ("venom_vial", "thorn_wall", "eternal_spring"),
            ("mirror_trap", "witch", "ragnarok"),
            ("cinder", "war_horn", "ragnarok"),
        ];
        let (a, d, cap) = plans[id];
        let first = [1, 4, 4, 0, 6, 0][id];
        let second = [2, 2, 3, 5, 1, 1][id];
        b[first] = Some(GridSlotInput::base(a));
        b[second] = Some(GridSlotInput::base(d));
        if r >= 6 {
            b[8] = Some(GridSlotInput::base(
                [
                    "clockmaker",
                    "soul_furnace",
                    "aegis_pulse",
                    "alchemist",
                    "assassin",
                    "inquisitor",
                ][id],
            ));
        }
        if r >= 8 {
            b[7] = Some(GridSlotInput::base(cap));
        }
        let mut count = b.iter().flatten().count();
        for i in (0..9).rev() {
            if count <= target {
                break;
            }
            if i != first && i != second && i != 8 && b[i].is_some() {
                b[i] = None;
                count -= 1;
            }
        }
        for slot in &mut b {
            if count >= target {
                break;
            }
            if slot.is_none() {
                *slot = Some(GridSlotInput::base(
                    [
                        "cinder",
                        "vampire",
                        "purifier",
                        "hermit",
                        "pyromancer",
                        "mirror_trap",
                    ][id],
                ));
                count += 1;
            }
        }
        // Vary the supporting lane while keeping the promised threat intact.
        // Never displace the top two slots of the plan or its late payoff.
        let mut support: Vec<_> = (0..7).filter(|&i| i != first && i != second).collect();
        let k = mix(run.seed ^ (u64::from(r) << 32));
        let offset = k as usize % support.len();
        support.rotate_left(offset);
        b.swap(support[0], support[1]);
        if r >= 5 {
            b[first].as_mut().unwrap().golden = true;
        }
        if r >= 9 {
            b[8].as_mut().unwrap().golden = true;
        }
        if r >= 10 {
            b[7].as_mut().unwrap().golden = true;
        }
        if r >= 11 {
            b[second].as_mut().unwrap().golden = true;
        }
    }
    TabletopOpponent {
        round: r,
        is_champion: false,
        label: g.player_tag,
        ghost_id: Some(g.ghost_id),
        board: b,
    }
}

pub fn clue(run: &GridRunState) -> &'static str {
    if run.round == run.final_round {
        return "Scout the Champion before you fight.";
    }
    if run.round < 3 {
        return "Cards reveal left to right, then down.";
    }
    [
        "War Horn repeats a corner attack.",
        "Necromancer summons into empty spaces.",
        "Sun Idol opens a Shield defense.",
        "Poison bypasses Shield.",
        "Mirror Trap guards position 7.",
        "Cinder echoes the next reveal.",
    ][family(run.seed, run.round)]
}

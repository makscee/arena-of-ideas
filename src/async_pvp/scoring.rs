//! Deterministic Round 8 Crown Fight verification & pairwise round-robin Contender Pool ranking
//! powered by the atomic 6-phase 3×3 combat engine (`crate::grid_combat::simulate`).

use crate::grid_cards::GridCatalog;
use crate::grid_combat::{BattleOutcome, simulate};

use super::protocol::{AsyncPvpError, ContenderRecord, GridBoardSnapshot};

/// Result of verifying a Round 8 board against a locked Daily Champion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrownVerification {
    pub outcome: BattleOutcome,
    pub pairs_resolved: usize,
    pub player_hp_remaining: i32,
    pub champion_hp_remaining: i32,
}

impl CrownVerification {
    pub const fn won(&self) -> bool {
        matches!(self.outcome, BattleOutcome::YouWin)
    }
}

/// Verifies a challenger's Round 8 board against the locked Daily Champion using `grid_combat::simulate`.
pub fn verify_crown_victory(
    catalog: &GridCatalog,
    challenger: &GridBoardSnapshot,
    champion: &GridBoardSnapshot,
) -> Result<CrownVerification, AsyncPvpError> {
    let trace = simulate(catalog, &challenger.slots, &champion.slots);
    Ok(CrownVerification {
        outcome: trace.outcome,
        pairs_resolved: trace.pairs_resolved,
        player_hp_remaining: trace.final_vitals[0].hp,
        champion_hp_remaining: trace.final_vitals[1].hp,
    })
}

/// Minimal stored contender entry fed into [`rank_contenders`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContenderInput {
    pub contender_id: String,
    pub day_key: String,
    pub pool_version: String,
    pub player_tag: String,
    pub board: GridBoardSnapshot,
    pub submitted_at_unix: i64,
}

/// Deterministically simulates pairwise round-robin matches among all contenders in the pool
/// (home-and-away) and ranks them by plain win count (fewer losses, earlier submission, ID tiebreak).
pub fn rank_contenders(
    catalog: &GridCatalog,
    contenders: &[ContenderInput],
) -> Result<Vec<ContenderRecord>, AsyncPvpError> {
    let n = contenders.len();
    if n == 0 {
        return Ok(Vec::new());
    }

    let mut wins = vec![0u32; n];
    let mut losses = vec![0u32; n];
    let mut draws = vec![0u32; n];
    let mut played = vec![0u32; n];

    for i in 0..n {
        for j in (i + 1)..n {
            for (home, away) in [(i, j), (j, i)] {
                let trace = simulate(catalog, &contenders[home].board.slots, &contenders[away].board.slots);
                played[home] += 1;
                played[away] += 1;
                match trace.outcome {
                    BattleOutcome::YouWin => {
                        wins[home] += 1;
                        losses[away] += 1;
                    }
                    BattleOutcome::EnemyWin => {
                        losses[home] += 1;
                        wins[away] += 1;
                    }
                    BattleOutcome::Draw => {
                        draws[home] += 1;
                        draws[away] += 1;
                    }
                }
            }
        }
    }

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        wins[b]
            .cmp(&wins[a])
            .then_with(|| losses[a].cmp(&losses[b]))
            .then_with(|| {
                contenders[a]
                    .submitted_at_unix
                    .cmp(&contenders[b].submitted_at_unix)
            })
            .then_with(|| contenders[a].contender_id.cmp(&contenders[b].contender_id))
    });

    let mut ranked = Vec::with_capacity(n);
    for (pos, idx) in order.into_iter().enumerate() {
        let c = &contenders[idx];
        let m = played[idx];
        let win_rate_bps = if m == 0 {
            10_000
        } else {
            ((u64::from(wins[idx]) * 10_000) / u64::from(m)) as u32
        };
        ranked.push(ContenderRecord {
            contender_id: c.contender_id.clone(),
            day_key: c.day_key.clone(),
            pool_version: c.pool_version.clone(),
            rank: pos + 1,
            player_tag: c.player_tag.clone(),
            board: c.board.clone(),
            wins: wins[idx],
            losses: losses[idx],
            draws: draws[idx],
            matches_played: m,
            win_rate_bps,
            submitted_at_unix: c.submitted_at_unix,
        });
    }

    Ok(ranked)
}

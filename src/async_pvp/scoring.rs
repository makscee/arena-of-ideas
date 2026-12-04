//! Deterministic Crown Fight verification & round-robin Contender Pool ranking using Slice 3's
//! Pure Mode battle engine (`fight_pure_with_config`).

use crate::battle::{Battle, BattleEvent, Outcome, PureConfig, Side, fight_pure_with_config};
use crate::run::CardCatalog;

use super::protocol::{AsyncPvpError, ContenderRecord, PlayerBoardSnapshot};

/// Result of verifying a Round 12 board against a locked Daily Champion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrownVerification {
    pub outcome: Outcome,
    pub battle_rounds: u32,
    pub player_hp_remaining: i32,
    pub champion_hp_remaining: i32,
}

impl CrownVerification {
    pub fn won(&self) -> bool {
        self.outcome == Outcome::Victory
    }
}

/// Extracts final Battle HP for `(You, Enemy)` and rounds fought from a [`Battle`] trace.
pub fn battle_summary(battle: &Battle, config: PureConfig) -> (u32, i32, i32) {
    let mut rounds = 0u32;
    let mut hp = [config.starting_battle_hp; 2];
    for e in &battle.events {
        match *e {
            BattleEvent::RoundStart { round, .. } => rounds = round,
            BattleEvent::FaceStrike {
                defender, hp_after, ..
            }
            | BattleEvent::FatigueFace {
                side: defender,
                hp_after,
                ..
            }
            | BattleEvent::PlayerDamaged {
                side: defender,
                hp_after,
                ..
            }
            | BattleEvent::PlayerHealed {
                side: defender,
                hp_after,
                ..
            } => {
                let idx = match defender {
                    Side::You => 0,
                    Side::Enemy => 1,
                };
                hp[idx] = hp_after;
            }
            BattleEvent::BattleEnd { round, .. } => rounds = rounds.max(round),
            _ => {}
        }
    }
    (rounds, hp[0], hp[1])
}

/// Verifies a challenger's Round 12 board against the locked Daily Champion using Slice 3's
/// deterministic Pure Mode battle engine.
pub fn verify_crown_victory(
    catalog: &CardCatalog,
    config: PureConfig,
    challenger: &PlayerBoardSnapshot,
    champion: &PlayerBoardSnapshot,
) -> Result<CrownVerification, AsyncPvpError> {
    let you = challenger.to_stacked_team(catalog)?;
    let enemy = champion.to_stacked_team(catalog)?;
    let battle = fight_pure_with_config(&you, &enemy, config);
    let (battle_rounds, player_hp_remaining, champion_hp_remaining) =
        battle_summary(&battle, config);
    Ok(CrownVerification {
        outcome: battle.outcome,
        battle_rounds,
        player_hp_remaining,
        champion_hp_remaining,
    })
}

/// Minimal stored contender entry fed into [`rank_contenders`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContenderInput {
    pub contender_id: String,
    pub day_key: String,
    pub player_tag: String,
    pub board: PlayerBoardSnapshot,
    pub submitted_at_unix: i64,
}

/// Deterministically simulates pairwise round-robin matches among all contenders in the pool
/// (home-and-away so first-mover parity is balanced) and ranks them by straightforward plain
/// win count (with fewer losses, earlier submission, and contender ID as deterministic tiebreakers).
pub fn rank_contenders(
    catalog: &CardCatalog,
    config: PureConfig,
    contenders: &[ContenderInput],
) -> Result<Vec<ContenderRecord>, AsyncPvpError> {
    let n = contenders.len();
    if n == 0 {
        return Ok(Vec::new());
    }

    let mut teams = Vec::with_capacity(n);
    for c in contenders {
        teams.push(c.board.to_stacked_team(catalog)?);
    }

    let mut wins = vec![0u32; n];
    let mut losses = vec![0u32; n];
    let mut draws = vec![0u32; n];
    let mut played = vec![0u32; n];

    // Pairwise home-and-away round-robin so every contender plays 2 * (N - 1) balanced games.
    for i in 0..n {
        for j in (i + 1)..n {
            for (home, away) in [(i, j), (j, i)] {
                let battle = fight_pure_with_config(&teams[home], &teams[away], config);
                played[home] += 1;
                played[away] += 1;
                match battle.outcome {
                    Outcome::Victory => {
                        wins[home] += 1;
                        losses[away] += 1;
                    }
                    Outcome::Defeat => {
                        losses[home] += 1;
                        wins[away] += 1;
                    }
                    Outcome::Draw => {
                        draws[home] += 1;
                        draws[away] += 1;
                    }
                }
            }
        }
    }

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        // Plain win count descending, then fewer losses, then earlier submission, then ID.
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

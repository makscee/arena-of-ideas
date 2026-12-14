//! All playback paths read the same sealed fight. Only Continue leaves it.
mod choreography;
mod log;
#[cfg(test)]
mod tests;
mod view;
pub(super) mod walk;

use super::{
    app::{Action, Game, Playback},
    model::*,
    render::*,
};
use serde::{Deserialize, Serialize};
pub use view::view;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Speed {
    Slow,
    #[default]
    Normal,
    Fast,
}
impl Speed {
    pub fn normal(&self) -> bool {
        *self == Self::Normal
    }
    fn factor(self) -> f32 {
        match self {
            Self::Slow => 0.5,
            Self::Normal => 1.,
            Self::Fast => 2.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    History(usize),
    Details(usize),
    Original,
    /// Dismissed Verdict overlay at battle end so the player can inspect settled boards.
    Boards,
    /// Layer 1 3D zoomed inspect view for a card on either board.
    Inspect {
        side: usize,
        cell: usize,
        return_boards: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Speed,
    Open(Panel),
    Inspect(usize, usize),
    ShowVerdict,
    KeyPlay,
    Restart(u64),
}

// Tight, punchy beat durations scaled cleanly by 0.5× / 1× / 2× speed.
pub fn duration(t: &Timeline, p: &Playback) -> f32 {
    let seconds = match t.ticks[..p.cursor].last() {
        None => 1.05 + 0.15 * t.auras.len().min(4) as f32,
        Some(tick) if tick.settlement() => 1.12,
        Some(tick) => 0.88 + 0.06 * tick.events.len().saturating_sub(2).min(4) as f32,
    };
    seconds / p.speed.factor()
}

pub fn focus_after(g: &mut Game, action: Action) -> Option<Action> {
    match action {
        Action::Close | Action::Cancel => g.return_focus.take(),
        Action::Battle(Control::Open(Panel::Boards)) | Action::Battle(Control::ShowVerdict) => None,
        Action::Battle(Control::Open(_)) | Action::Battle(Control::Inspect(_, _)) => {
            Some(Action::Close)
        }
        Action::Advance => g.focus.filter(|a| g.view().has(*a)),
        _ => None,
    }
}

pub fn accept(g: &mut Game, a: Action) -> bool {
    use Action::*;
    let t = g.run.battle.as_ref().unwrap();
    let n = t.ticks.len();
    let round = g.run.round;
    let p = &mut g.playback;

    // Handle modal panels (Details, History, Original, 3D Inspect).
    if let Some(panel) = p.panel
        && panel != Panel::Boards
    {
        match a {
            Close | Cancel => {
                p.panel = match panel {
                    Panel::Inspect {
                        return_boards: true,
                        ..
                    } => Some(Panel::Boards),
                    _ => None,
                };
                return true;
            }
            Jump(j) if matches!(panel, Panel::History(_)) && j <= p.reached => {
                p.panel = if j == n { Some(Panel::Boards) } else { None };
                g.return_focus = None;
            }
            Battle(Control::Open(_)) if log::can_open(t, p, a, round) => {}
            _ => return false,
        }
    }

    match a {
        Continue if p.cursor == n => {
            if !g.run.accept(Command::Continue) {
                return false;
            }
            *p = Playback::default();
        }
        Battle(Control::Restart(seed)) if p.cursor == n && round == 8 => {
            *g = Game::new(seed);
            return true;
        }
        Battle(Control::ShowVerdict) if p.cursor == n && p.panel == Some(Panel::Boards) => {
            p.panel = None;
        }
        Cancel if p.cursor == n && p.panel.is_none() => {
            p.panel = Some(Panel::Boards);
            return true;
        }
        Close | Cancel if p.cursor == n && p.panel == Some(Panel::Boards) => {
            p.panel = None;
            return true;
        }
        Battle(Control::Inspect(side, cell))
            if side < 2
                && cell < 12
                && (p.cursor < n || p.panel == Some(Panel::Boards))
                && t.at(p.cursor)[side].board[cell].is_some() =>
        {
            let return_boards = p.panel == Some(Panel::Boards);
            g.return_focus = g.focus;
            p.panel = Some(Panel::Inspect {
                side,
                cell,
                return_boards,
            });
            p.paused = true;
        }
        Battle(Control::Open(Panel::Boards)) if p.cursor == n => {
            p.panel = Some(Panel::Boards);
        }
        Battle(Control::Open(panel)) if log::can_open(t, p, a, round) => {
            if p.panel.is_none() || p.panel == Some(Panel::Boards) {
                g.return_focus = g.focus;
            }
            p.panel = Some(panel);
            p.paused = true;
        }
        Battle(Control::Speed) if p.cursor < n => {
            p.speed = match p.speed {
                Speed::Normal => Speed::Fast,
                Speed::Fast => Speed::Slow,
                Speed::Slow => Speed::Normal,
            };
        }
        Battle(Control::KeyPlay) if p.reached == n => {
            let Some(play) = log::key_play(t) else {
                return false;
            };
            p.cursor = play.cursor;
            p.paused = true;
            p.panel = None;
        }
        Pause if p.cursor < n => p.paused = !p.paused,
        Step if p.cursor < n => {
            p.cursor += 1;
            p.paused = true;
            if p.cursor == n {
                // Stepping manually onto the final settlement shows the clash unobstructed first.
                p.panel = Some(Panel::Boards);
            }
        }
        Advance if p.cursor < n && !p.paused => {
            p.cursor += 1;
            p.paused = p.cursor == n;
            if p.cursor == n {
                p.panel = None;
            }
        }
        Back if p.cursor > 0 => {
            p.cursor -= 1;
            p.paused = true;
            p.panel = None;
        }
        Jump(j) if j <= p.reached => {
            p.cursor = j;
            p.paused = true;
            p.panel = if j == n { Some(Panel::Boards) } else { None };
        }
        Skip if p.cursor < n => {
            p.cursor = n;
            p.paused = true;
            p.panel = None;
        }
        Skip if p.cursor == n && p.panel == Some(Panel::Boards) => {
            p.panel = None;
        }
        Review if p.reached == n => {
            p.cursor = 0;
            p.paused = true;
            p.panel = None;
        }
        _ => return false,
    }
    p.reached = p.reached.max(p.cursor);
    true
}

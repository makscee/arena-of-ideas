//! All playback paths read the same sealed fight. Only Continue leaves it.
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Speed,
    Open(Panel),
    KeyPlay,
    Restart(u64),
}

// Hold the frame being read, independent of the complexity of the *next* tick.
pub fn duration(t: &Timeline, p: &Playback) -> f32 {
    let seconds = match t.ticks[..p.cursor].last() {
        None => 2.5 + 0.5 * t.auras.len().min(8) as f32,
        Some(tick) => 1.65 + 0.45 * tick.events.len().saturating_sub(2).min(8) as f32,
    };
    seconds / p.speed.factor()
}

pub fn focus_after(g: &mut Game, action: Action) -> Option<Action> {
    match action {
        Action::Close | Action::Cancel => g.return_focus.take(),
        Action::Battle(Control::Open(_)) => Some(Action::Close),
        Action::Advance => g.focus.filter(|a| g.view().has(*a)),
        _ => None,
    }
}

pub fn accept(g: &mut Game, a: Action) -> bool {
    use Action::*;
    let t = g.run.battle.as_ref().unwrap();
    let n = t.ticks.len();
    let p = &mut g.playback;
    if let Some(panel) = p.panel {
        match a {
            Close | Cancel => {
                p.panel = None;
                return true;
            }
            Jump(j) if matches!(panel, Panel::History(_)) && j <= p.reached => {
                p.panel = None;
                g.return_focus = None;
            }
            Battle(Control::Open(_)) if log::can_open(t, p, a) => {}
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
        Battle(Control::Restart(seed)) if p.cursor == n && g.run.round == 8 => {
            *g = Game::new(seed);
            return true;
        }
        Battle(Control::Open(panel)) if log::can_open(t, p, a) => {
            if p.panel.is_none() {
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
        Battle(Control::KeyPlay) if p.cursor == n => {
            let Some(play) = log::key_play(t) else {
                return false;
            };
            p.cursor = play.cursor;
            p.paused = true;
        }
        Pause if p.cursor < n => p.paused = !p.paused,
        Step | Advance if p.cursor < n && (a == Step || !p.paused) => {
            p.cursor += 1;
            p.paused = a == Step || p.cursor == n;
        }
        Back if p.cursor > 0 => {
            p.cursor -= 1;
            p.paused = true;
        }
        Jump(j) if j <= p.reached => {
            p.cursor = j;
            p.paused = true;
        }
        Skip if p.cursor < n => {
            p.cursor = n;
            p.paused = true;
        }
        Review if p.reached == n => {
            p.cursor = 0;
            p.paused = true;
        }
        _ => return false,
    }
    p.reached = p.reached.max(p.cursor);
    true
}

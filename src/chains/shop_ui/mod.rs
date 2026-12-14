mod input;
pub(super) use input::input;
mod panels;
mod preview;
mod table;
#[cfg(test)]
mod tests;
pub(super) mod walk;

use super::{
    app::{Action, Choice, Game},
    model::*,
    render::*,
};
use bevy::prelude::{KeyCode, Vec2};
use serde::{Deserialize, Serialize};
pub use table::view;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    Guide,
    Codex,
    Settings,
    Inspect,
    Routes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Open(Panel),
    Page(usize),
    Search(char),
    Erase,
    Clear,
    Detail(Id),
    Markers,
    Hints,
    Practice,
    Leave,
    Invalid,
}

#[derive(Default, Serialize)]
pub struct State {
    panel: Option<Panel>,
    page: usize,
    query: String,
    detail: Option<Id>,
    hide_markers: bool,
    hide_hints: bool,
    practice: Option<Run>,
    invalid: bool,
    #[serde(skip)]
    pub(super) hover: Option<Action>,
    #[serde(skip)]
    cursor: Option<Vec2>,
    #[serde(skip)]
    press: Option<Vec2>,
    #[serde(skip)]
    drag: Option<Vec2>,
}
impl State {
    pub fn clear_pointer(&mut self) {
        self.hover = None;
        self.press = None;
        self.drag = None;
    }
}
fn run(g: &Game) -> &Run {
    g.shop_ui.practice.as_ref().unwrap_or(&g.run)
}
pub fn handles(g: &Game, a: Action) -> bool {
    g.shop_ui.panel.is_some() || matches!(a, Action::Shop(_))
}
pub fn control(g: &mut Game, a: Action) -> bool {
    use Action::{Cancel, Close, Shop as Ui};
    use Control::*;
    use Panel::*;
    let pages = panels::pages(g);
    let u = &mut g.shop_ui;
    match (u.panel, a) {
        (None, Ui(Open(p))) => {
            g.return_focus = g.focus.or(Some(a));
            u.panel = Some(p);
            u.page = 0;
            u.query.clear();
            u.detail = None;
        }
        (Some(_), Close | Cancel) => {
            u.panel = None;
            u.clear_pointer();
            g.focus = g.return_focus.take();
            return true;
        }
        (Some(_), Ui(Page(i))) if i < pages => {
            u.page = i;
            u.detail = None;
        }
        (Some(Codex), Ui(Search(c)))
            if u.query.len() < 24 && (c.is_ascii_alphabetic() || c == ' ') =>
        {
            u.query.push(c);
            u.page = 0;
            u.detail = None;
        }
        (Some(Codex), Ui(Erase)) => {
            u.query.pop();
            u.page = 0;
            u.detail = None;
        }
        (Some(Codex), Ui(Clear)) => {
            u.query.clear();
            u.page = 0;
            u.detail = None;
        }
        (Some(Codex), Ui(Detail(id))) if id.playable() => u.detail = Some(id),
        (Some(Settings), Ui(Markers)) => u.hide_markers = !u.hide_markers,
        (Some(Settings), Ui(Hints)) => u.hide_hints = !u.hide_hints,
        (None, Ui(Practice)) if u.practice.is_none() && g.choice == Choice::Idle => {
            u.practice = Some(g.run.clone());
        }
        (None, Ui(Leave)) if u.practice.is_some() => {
            u.practice = None;
            u.invalid = false;
            g.choice = Choice::Idle;
        }
        (None, Ui(Invalid)) if matches!(g.choice, Choice::Offer(_) | Choice::Owned(_)) => {
            u.invalid = true;
        }
        _ => return false,
    }
    u.clear_pointer();
    g.focus = None;
    true
}

pub fn key(g: &Game, k: KeyCode, s: &Scene) -> Option<Action> {
    use Action::Shop as Ui;
    use Control::*;
    use KeyCode::*;
    if g.shop_ui.panel == Some(Panel::Codex) {
        let c = match k {
            Backspace => return Some(Ui(Erase)),
            Space => ' ',
            KeyA => 'a',
            KeyB => 'b',
            KeyC => 'c',
            KeyD => 'd',
            KeyE => 'e',
            KeyF => 'f',
            KeyG => 'g',
            KeyH => 'h',
            KeyI => 'i',
            KeyJ => 'j',
            KeyK => 'k',
            KeyL => 'l',
            KeyM => 'm',
            KeyN => 'n',
            KeyO => 'o',
            KeyP => 'p',
            KeyQ => 'q',
            KeyR => 'r',
            KeyS => 's',
            KeyT => 't',
            KeyU => 'u',
            KeyV => 'v',
            KeyW => 'w',
            KeyX => 'x',
            KeyY => 'y',
            KeyZ => 'z',
            _ => return None,
        };
        return (g.shop_ui.query.len() < 24).then_some(Ui(Search(c)));
    }
    let a = match k {
        KeyU => Action::Undo,
        KeyI => Action::Infuse,
        KeyS => Action::Sell,
        KeyR => Action::Reverse,
        KeyC => Ui(Control::Open(Panel::Codex)),
        KeyG => Ui(Control::Open(Panel::Guide)),
        KeyP => Action::Peek,
        _ => return None,
    };
    s.has(a).then_some(a)
}

// Press selects immediately. Only a drag that began on a selectable card
// can offer a second action on release, and only onto a board square.
pub fn pointer(g: &mut Game, s: &Scene, pos: Option<Vec2>, down: bool, up: bool) -> Option<Action> {
    let hit = pos.and_then(|p| s.hit(p));
    let u = &mut g.shop_ui;
    u.hover = hit;
    if down
        && hit.is_none()
        && matches!(g.choice, Choice::Offer(_) | Choice::Owned(_))
        && !g.peek
        && u.panel.is_none()
        && pos.is_some_and(|p| {
            (0..12).any(|i| {
                let Area(x, y, w, h) = square(false, i);
                p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
            })
        })
    {
        return Some(Action::Shop(Control::Invalid));
    }
    if down {
        u.press = if g.choice == Choice::Idle
            && matches!(hit, Some(Action::Cell(_) | Action::Offer(_)))
        {
            pos
        } else {
            None
        };
        u.drag = None;
        return hit;
    }
    if let Some(start) = u.press {
        if let Some(p) = pos
            && (u.drag.is_some() || p.distance(start) > 9.)
        {
            u.drag = Some(p);
        }
        if up {
            u.press = None;
            u.drag.take()?;
            return Some(match hit {
                Some(a @ Action::Cell(_)) => a,
                _ => Action::Shop(Control::Invalid),
            });
        }
    }
    None
}
fn pending(choice: Choice) -> Option<Command> {
    match choice {
        Choice::Buy(slot, at, dir) => Some(Command::Buy { slot, at, dir }),
        Choice::Pair(receiver, donor) => Some(Command::Infuse { receiver, donor }),
        _ => None,
    }
}
pub fn accept(g: &mut Game, a: Action) -> bool {
    use Choice::*;
    let practice = g.shop_ui.practice.is_some();
    let run = g.shop_ui.practice.as_mut().unwrap_or(&mut g.run);
    let s = &run.shop;
    let mut cmd = None;
    let choice = match (g.choice, a) {
        (_, Action::Cancel) if g.choice != Idle => Idle,
        (_, Action::Undo) => {
            cmd = Some(Command::Undo);
            Idle
        }
        (Idle, Action::Fight) if !practice => {
            cmd = Some(Command::Fight);
            Idle
        }
        (Idle, Action::Infuse) if can_fuse(s) => Infuse,
        (Idle, Action::Offer(i)) if available(s, i) => Offer(i),
        (Offer(i), Action::Cell(j)) if s.board.get(j) == Some(&None) => Buy(i, j, Direction::Right),
        (Buy(i, j, _), Action::Aim(d)) => Buy(i, j, d),
        (Idle, Action::Cell(i)) if s.board.get(i).is_some_and(Option::is_some) => Owned(i),
        (Owned(i), Action::Cell(j)) => {
            cmd = Some(Command::Move(i, j));
            Idle
        }
        (Owned(i), Action::Sell) => {
            cmd = Some(Command::Sell(i));
            Idle
        }
        (Infuse, Action::Cell(i)) if plain(s, i) => Receiver(i),
        (Receiver(i), Action::Cell(j)) if i != j && plain(s, j) => Pair(i, j),
        (Pair(i, j), Action::Reverse) => Pair(j, i),
        (c, Action::Confirm) if pending(c).is_some() => {
            cmd = pending(c);
            Idle
        }
        _ => return false,
    };
    if let Some(cmd) = cmd
        && !run.accept(cmd)
    {
        return false;
    }
    g.shop_ui.invalid = false;
    if !matches!(choice, Offer(_) | Owned(_)) {
        g.shop_ui.clear_pointer();
    }
    g.choice = choice;
    true
}
fn plain(s: &Shop, i: usize) -> bool {
    s.board
        .get(i)
        .is_some_and(|c| c.is_some_and(|c| c.donor.is_none()))
}
fn can_fuse(s: &Shop) -> bool {
    s.infuse && (0..12).filter(|i| plain(s, *i)).count() >= 2
}
fn available(s: &Shop, i: usize) -> bool {
    s.offers
        .get(i)
        .is_some_and(|id| id.is_some_and(|id| id.playable() && id.price() <= s.gold))
        && s.board.contains(&None)
}
pub fn offer_area(i: usize) -> Area {
    square(true, i % 3 + 4 * (i / 3))
}

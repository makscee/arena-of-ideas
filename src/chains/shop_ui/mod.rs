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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomSource {
    Offer(usize),
    Board(usize),
    Champion(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Open(Panel),
    Page(usize),
    Search(char),
    Erase,
    Clear,
    Detail(Id),
    Connectors,
    DimOffRoute,
    Zoom(ZoomSource),
    Invalid,
}

#[derive(Default, Serialize)]
pub struct State {
    panel: Option<Panel>,
    page: usize,
    query: String,
    detail: Option<Id>,
    hide_connectors: bool,
    keep_off_route_bright: bool,
    zoom: Option<ZoomSource>,
    invalid: bool,
    #[serde(skip)]
    pub(super) hover: Option<Action>,
    #[serde(skip)]
    cursor: Option<Vec2>,
    #[serde(skip)]
    press: Option<Vec2>,
    #[serde(skip)]
    drag: Option<Vec2>,
    #[serde(skip)]
    peek_zoom: Option<Card>,
}

impl State {
    pub fn clear_pointer(&mut self) {
        self.hover = None;
        self.press = None;
        self.drag = None;
    }
}

pub(super) fn run(g: &Game) -> &Run {
    &g.run
}

pub fn handles(g: &Game, a: Action) -> bool {
    g.shop_ui.panel.is_some() || g.shop_ui.zoom.is_some() || matches!(a, Action::Shop(_))
}

pub(super) fn zoom_card_info(g: &Game, src: ZoomSource) -> Option<(Card, String, String)> {
    let r = run(g);
    let (card, origin) = match src {
        ZoomSource::Offer(i) => {
            let o = (*r.shop.offers.get(i)?)?;
            (
                Card::new(o.id, o.dir),
                format!("Shop Offer  ·  {}g", o.id.price()),
            )
        }
        ZoomSource::Board(i) => {
            if let Choice::Pair(receiver, donor) = g.choice
                && i == receiver
                && let Some((after, _)) = r.preview(Command::Infuse { receiver, donor })
                && let Some(fused) = after.board[receiver]
            {
                (fused, "Infuse Preview".into())
            } else {
                let c = (*r.shop.board.get(i)?)?;
                let tag = if c.donor.is_some() {
                    "Your Board  ·  Fused"
                } else {
                    "Your Board"
                };
                (c, tag.into())
            }
        }
        ZoomSource::Champion(i) => {
            let c = (*r.champion.get(i)?)?;
            (c, "Champion Board  ·  Round 8".into())
        }
    };
    let d = card.id.def();
    let tier = ["I", "II", "III", "IV"][usize::from(d.tier.saturating_sub(1).min(3))];
    let caption = if let Some(donor) = card.donor {
        format!(
            "{} + {}  ·  V{}  ·  {origin}",
            d.name,
            donor.def().name,
            card.value
        )
    } else {
        format!(
            "{}  ·  {}  ·  Tier {tier}  ·  {origin}",
            d.name, d.family
        )
    };
    let note = "Move cursor to tilt  ·  Click, Z, or Esc to close".into();
    Some((card, caption, note))
}

fn zoom_for_context(g: &Game) -> Option<ZoomSource> {
    let r = run(g);
    let check = |src| zoom_card_info(g, src).map(|_| src);
    let from_action = |a: Action| match a {
        Action::Offer(i) => check(ZoomSource::Offer(i)),
        Action::Cell(i) => check(ZoomSource::Board(i)),
        _ => None,
    };
    if let Some(src) = g.shop_ui.hover.and_then(from_action) {
        return Some(src);
    }
    if let Some(src) = g.focus.and_then(from_action) {
        return Some(src);
    }
    match g.choice {
        Choice::Offer(i) => check(ZoomSource::Offer(i)),
        Choice::Owned(i) | Choice::Receiver(i) | Choice::Pair(i, _) => check(ZoomSource::Board(i)),
        _ => (0..12)
            .find_map(|i| r.shop.board[i].map(|_| ZoomSource::Board(i)))
            .or_else(|| (0..6).find_map(|i| r.shop.offers[i].map(|_| ZoomSource::Offer(i)))),
    }
}

pub(super) fn zoom_at(g: &Game, pos: Vec2) -> Option<ZoomSource> {
    let contains = |a: Area| {
        pos.x >= a.0 && pos.x < a.0 + a.2 && pos.y >= a.1 && pos.y < a.1 + a.3
    };
    if g.peek {
        for i in 0..12 {
            if g.run.champion[i].is_some() && contains(square(true, i)) {
                return Some(ZoomSource::Champion(i));
            }
            if g.run.shop.board[i].is_some() && contains(square(false, i)) {
                return Some(ZoomSource::Board(i));
            }
        }
        return None;
    }
    if let Choice::Pair(receiver, _) = g.choice
        && contains(table::INFUSE_RESULT_AREA)
    {
        return Some(ZoomSource::Board(receiver));
    }
    for i in 0..12 {
        if g.run.shop.board[i].is_some() && contains(square(false, i)) {
            return Some(ZoomSource::Board(i));
        }
    }
    if !matches!(g.choice, Choice::Infuse | Choice::Receiver(_) | Choice::Pair(_, _)) {
        for i in 0..6 {
            if g.run.shop.offers[i].is_some() && contains(offer_area(i)) {
                return Some(ZoomSource::Offer(i));
            }
        }
    }
    None
}

pub fn control(g: &mut Game, a: Action) -> bool {
    use Action::{Cancel, Close, Shop as Ui};
    use Control::*;
    use Panel::*;
    let pages = panels::pages(g);
    let valid_zoom = match a {
        Ui(Zoom(src)) => zoom_card_info(g, src).is_some(),
        _ => false,
    };
    let u = &mut g.shop_ui;
    u.peek_zoom = None;
    if let Some(current_zoom) = u.zoom {
        match a {
            Close | Cancel => {
                u.zoom = None;
                u.clear_pointer();
                g.focus = g.return_focus.take();
                return true;
            }
            Ui(Zoom(src)) if src == current_zoom => {
                u.zoom = None;
                u.clear_pointer();
                g.focus = g.return_focus.take();
                return true;
            }
            Ui(Zoom(src)) if valid_zoom => {
                u.zoom = Some(src);
                u.clear_pointer();
                g.focus = None;
                return true;
            }
            _ => return false,
        }
    }
    match (u.panel, a) {
        (None, Ui(Open(p))) => {
            g.return_focus = g.focus.or(Some(a));
            u.panel = Some(p);
            u.page = 0;
            u.query.clear();
            u.detail = None;
        }
        (None, Ui(Zoom(src))) if valid_zoom => {
            g.return_focus = g.focus.or(Some(a));
            u.zoom = Some(src);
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
        (Some(Settings), Ui(Connectors)) => u.hide_connectors = !u.hide_connectors,
        (Some(Settings), Ui(DimOffRoute)) => u.keep_off_route_bright = !u.keep_off_route_bright,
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
    if g.shop_ui.zoom.is_some() {
        return matches!(k, KeyZ | Escape).then_some(Action::Close);
    }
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
    if g.shop_ui.panel.is_none() && k == KeyZ {
        return zoom_for_context(g).map(|src| Ui(Zoom(src)));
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

// Press selects immediately. A drag that began on a selectable card can land
// on a board square, or—for an owned card—directly on the Sell drop banner.
pub fn pointer(g: &mut Game, s: &Scene, pos: Option<Vec2>, down: bool, up: bool) -> Option<Action> {
    let hit = pos.and_then(|p| s.hit(p));
    let u = &mut g.shop_ui;
    u.hover = hit;
    if u.zoom.is_some() {
        return down.then_some(Action::Close);
    }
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
            return Some(match (g.choice, hit) {
                (_, Some(a @ Action::Cell(_))) => a,
                (Choice::Owned(_), Some(Action::Sell)) => Action::Sell,
                _ => Action::Shop(Control::Invalid),
            });
        }
    }
    None
}

fn pending(choice: Choice) -> Option<Command> {
    match choice {
        Choice::Pair(receiver, donor) => Some(Command::Infuse { receiver, donor }),
        _ => None,
    }
}

pub fn accept(g: &mut Game, a: Action) -> bool {
    use Choice::*;
    g.shop_ui.peek_zoom = None;
    let run = &mut g.run;
    let s = &run.shop;
    let mut cmd = None;
    let choice = match (g.choice, a) {
        (_, Action::Cancel) if g.choice != Idle => Idle,
        (_, Action::Undo) => {
            cmd = Some(Command::Undo);
            Idle
        }
        (Idle, Action::Fight) => {
            cmd = Some(Command::Fight);
            Idle
        }
        (Idle, Action::Infuse) if can_fuse(s) => Infuse,
        (Idle, Action::Offer(i)) if available(s, i) => Offer(i),
        (Offer(i), Action::Cell(j)) if s.board.get(j) == Some(&None) => {
            cmd = Some(Command::Buy { slot: i, at: j });
            Idle
        }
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

pub(super) fn plain(s: &Shop, i: usize) -> bool {
    s.board
        .get(i)
        .is_some_and(|c| c.is_some_and(|c| c.donor.is_none()))
}

pub(super) fn can_fuse(s: &Shop) -> bool {
    s.infuse && (0..12).filter(|i| plain(s, *i)).count() >= 2
}

pub(super) fn available(s: &Shop, i: usize) -> bool {
    s.offers
        .get(i)
        .is_some_and(|o| o.is_some_and(|o| o.id.playable() && o.id.price() <= s.gold))
        && s.board.contains(&None)
}

pub fn offer_area(i: usize) -> Area {
    square(true, i % 3 + 4 * (i / 3))
}

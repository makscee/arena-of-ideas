use super::*;
use crate::chains::{app::design_point, journal::Journal};
use bevy::{prelude::MouseButton, window::WindowEvent};

// A complete drag can arrive between two draws. ButtonInput and Window
// expose only the final position, so keep Bevy's original event ordering.
pub(crate) fn input<'a>(
    g: &mut Game,
    journal: &mut Journal,
    scene: &Scene,
    size: Vec2,
    shift: bool,
    events: impl Iterator<Item = &'a WindowEvent>,
) {
    let mut updated = None;
    for event in events {
        if g.run.battle.is_some() {
            continue;
        }
        let current = updated.as_ref().unwrap_or(scene);
        // Handle right-click / Z 3D card zoom during Champion Peek without adding extra targets
        // to the modal peek view (keeping peek's single Close target invariant intact).
        if g.peek {
            match event {
                WindowEvent::CursorMoved(e) => {
                    g.shop_ui.cursor = Some(e.position);
                    g.shop_ui.hover = current.hit(design_point(size, e.position));
                    continue;
                }
                WindowEvent::CursorLeft(_) => {
                    g.shop_ui.cursor = None;
                    g.shop_ui.hover = None;
                    continue;
                }
                WindowEvent::WindowFocused(f) if !f.focused => {
                    g.shop_ui.clear_pointer();
                    continue;
                }
                WindowEvent::MouseButtonInput(b)
                    if b.button == MouseButton::Right && b.state.is_pressed() =>
                {
                    if g.shop_ui.peek_zoom.is_some() {
                        g.shop_ui.peek_zoom = None;
                    } else if let Some(pos) = g.shop_ui.cursor.map(|p| design_point(size, p))
                        && let Some(src) = zoom_at(g, pos)
                        && let Some((card, _, _)) = zoom_card_info(g, src)
                    {
                        g.shop_ui.peek_zoom = Some(card);
                    }
                    updated = Some(g.view());
                    continue;
                }
                WindowEvent::MouseButtonInput(b)
                    if b.button == MouseButton::Left
                        && b.state.is_pressed()
                        && g.shop_ui.peek_zoom.is_some() =>
                {
                    g.shop_ui.peek_zoom = None;
                    updated = Some(g.view());
                    continue;
                }
                WindowEvent::KeyboardInput(e) if e.state.is_pressed() && !e.repeat => {
                    if g.shop_ui.peek_zoom.is_some()
                        && matches!(e.key_code, KeyCode::Escape | KeyCode::KeyZ)
                    {
                        g.shop_ui.peek_zoom = None;
                        updated = Some(g.view());
                        continue;
                    }
                    if e.key_code == KeyCode::KeyZ {
                        let hovered = g
                            .shop_ui
                            .cursor
                            .map(|p| design_point(size, p))
                            .and_then(|pos| zoom_at(g, pos));
                        let fallback = (0..12)
                            .find(|&i| g.run.champion[i].is_some())
                            .map(ZoomSource::Champion);
                        if let Some(src) = hovered.or(fallback)
                            && let Some((card, _, _)) = zoom_card_info(g, src)
                        {
                            g.shop_ui.peek_zoom = Some(card);
                            updated = Some(g.view());
                        }
                        continue;
                    }
                }
                _ => {}
            }
        }
        let action = match event {
            WindowEvent::CursorMoved(e) => {
                g.shop_ui.cursor = Some(e.position);
                pointer(
                    g,
                    current,
                    Some(design_point(size, e.position)),
                    false,
                    false,
                )
            }
            WindowEvent::CursorLeft(_) => {
                g.shop_ui.cursor = None;
                pointer(g, current, None, false, false)
            }
            WindowEvent::WindowFocused(f) if !f.focused => {
                g.shop_ui.clear_pointer();
                None
            }
            WindowEvent::MouseButtonInput(b) if b.button == MouseButton::Left => {
                let pos = g.shop_ui.cursor.map(|p| design_point(size, p));
                let down = b.state.is_pressed();
                pointer(g, current, pos, down, !down)
            }
            WindowEvent::MouseButtonInput(b)
                if b.button == MouseButton::Right
                    && b.state.is_pressed()
                    && g.shop_ui.panel.is_none() =>
            {
                if g.shop_ui.zoom.is_some() {
                    Some(Action::Close)
                } else {
                    g.shop_ui
                        .cursor
                        .map(|p| design_point(size, p))
                        .and_then(|p| zoom_at(g, p))
                        .map(|src| Action::Shop(Control::Zoom(src)))
                }
            }
            WindowEvent::KeyboardInput(e) if e.state.is_pressed() && !e.repeat => {
                g.key(e.key_code, shift, current)
            }
            _ => None,
        };
        if let Some(a) = action
            && journal.apply(g, a)
        {
            if !g.peek {
                g.shop_ui.peek_zoom = None;
            }
            // The drag ghost already travelled with the pointer. A release
            // onto a cell should land here, not start a second flight from the shop.
            if let WindowEvent::MouseButtonInput(b) = event
                && !b.state.is_pressed()
                && matches!(a, Action::Cell(_))
            {
                journal.cue = None;
            }
            updated = Some(g.view());
        }
    }
}

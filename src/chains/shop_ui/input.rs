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
            WindowEvent::KeyboardInput(e) if e.state.is_pressed() && !e.repeat => {
                g.key(e.key_code, shift, current)
            }
            _ => None,
        };
        if let Some(a) = action
            && journal.apply(g, a)
        {
            // The drag ghost already travelled with the pointer. A release
            // should land here, not start a second flight from the shop.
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

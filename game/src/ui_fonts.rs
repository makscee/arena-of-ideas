//! Shared egui font family helpers so both the ordinary `arena` binary and
//! `arena-review` render `unit_visual`, `tag`, and `battle_fx` with identical fonts.
use bevy_egui::egui::{FontFamily, FontId};
use std::cell::Cell;

thread_local! {
    static FONTS_READY: Cell<bool> = const { Cell::new(false) };
}

pub fn set_fonts_ready(ready: bool) {
    FONTS_READY.with(|cell| cell.set(ready));
}

pub fn fonts_ready() -> bool {
    FONTS_READY.with(Cell::get)
}

pub fn font_type(size: f32) -> FontId {
    if fonts_ready() {
        FontId::new(size, FontFamily::Name("type".into()))
    } else {
        FontId::monospace(size)
    }
}

pub fn font_bold(size: f32) -> FontId {
    if fonts_ready() {
        FontId::new(size, FontFamily::Name("type_bold".into()))
    } else {
        FontId::monospace(size)
    }
}

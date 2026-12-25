//! Shared graph and rule card. Its parent chooses an anchor or a bottom sheet.
use super::{
    graph::{self, GraphSpec},
    read::ReadLine,
    theme::{self, AssetCache, Probe, tokens as t},
};
use bevy_egui::egui::{Align2, Color32, Rect, Ui, pos2, vec2};

pub struct Card<'a> {
    pub title: &'a str,
    pub ink: Color32,
    pub graph: Option<GraphSpec<'a>>,
    pub lines: &'a [ReadLine],
}

impl Card<'_> {
    pub fn height(&self, ui: &Ui, width: f32, wide: bool) -> f32 {
        let text = theme::measure_read_lines(
            ui,
            width - 2.0 * t::INSPECT_CARD_PAD,
            self.lines,
            &theme::font_regular(t::INSPECT_RULE_FONT),
        );
        let graph = if self.graph.is_none() {
            0.0
        } else if wide {
            t::INSPECT_GRAPH_H_DESKTOP
        } else {
            t::INSPECT_GRAPH_H_PHONE
        };
        t::INSPECT_HEADER + graph + text + 2.0 * t::INSPECT_CARD_PAD
    }

    pub fn paint(
        &self,
        ui: &mut Ui,
        probe: &mut Probe,
        assets: &mut AssetCache,
        rect: Rect,
        wide: bool,
    ) -> bool {
        theme::panel(
            ui,
            rect,
            t::INSPECT_CARD_BG,
            t::INSPECT_CARD_BORDER,
            t::INSPECT_CARD_RADIUS,
        );
        let inner = rect.shrink(t::INSPECT_CARD_PAD);
        let close = Rect::from_min_size(
            pos2(inner.right() - t::CLOSE_WIDTH, inner.top()),
            vec2(t::CLOSE_WIDTH, t::TOUCH_SIZE),
        );
        let clicked = theme::hud_button(
            ui,
            probe,
            close,
            "close-inspect",
            "Close",
            t::BATTLE_INK,
            !wide,
        );
        let title_rect =
            Rect::from_min_max(inner.min, pos2(close.left() - t::HUD_GAP, close.bottom()));
        probe.push_panel(title_rect);
        theme::paint_text(
            ui,
            probe,
            title_rect.left_center(),
            Align2::LEFT_CENTER,
            self.title,
            theme::font_bold(t::INSPECT_TITLE_FONT),
            self.ink,
        );
        probe.pop_panel();
        let font = theme::font_regular(t::INSPECT_RULE_FONT);
        let text_h = theme::measure_read_lines(ui, inner.width(), self.lines, &font);
        let text = Rect::from_min_max(pos2(inner.left(), inner.bottom() - text_h), inner.max);
        if let Some(spec) = &self.graph {
            let area = Rect::from_min_max(
                pos2(inner.left(), close.bottom() + t::HUD_GAP),
                pos2(inner.right(), text.top() - t::HUD_GAP),
            );
            probe.push_panel(area);
            graph::paint_graph(ui, probe, assets, area, spec);
            probe.pop_panel();
        }
        probe.push_panel(text);
        theme::paint_read_lines(
            ui,
            probe,
            text.min,
            text.width(),
            self.lines,
            font,
            t::BATTLE_INK,
        );
        probe.pop_panel();
        clicked
    }
}

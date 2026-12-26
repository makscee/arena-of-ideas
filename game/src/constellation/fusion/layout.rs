use super::*;
use bevy_egui::egui::StrokeKind;
use graph::grid::size;

pub struct Page {
    pub screen: Rect,
    pub board: Rect,
    pub shelf: Rect,
    pub size: usize,
}
impl Page {
    pub fn new(screen: Rect) -> Self {
        let size = size(screen);
        let x = if size == 2 { t::tree_rail() } else { 0. };
        let y = screen.height() - t::tree_shelf()[size];
        let board = Rect::from_min_max(pos2(x, t::tree_top()[size]), pos2(screen.width(), y));
        let shelf = Rect::from_min_max(
            board.left_bottom(),
            screen.max - vec2(0., if size == 2 { 0. } else { 60. }),
        );
        Self {
            screen,
            board,
            shelf,
            size,
        }
    }
    pub fn shelf_cell(&self, i: usize) -> Rect {
        let step = t::tree_spacing()[self.size].min(self.shelf.width() / 5.);
        let at = self.shelf.min
            + vec2(
                t::tree_tray_x()[self.size].min(self.shelf.width() - 4. * step - 30.)
                    + step * i as f32,
                t::tree_tray_y()[self.size],
            );
        Rect::from_center_size(
            at,
            Vec2::splat(t::touch_size().max(t::tree_shelf_radius()[self.size] * 2.)),
        )
    }
    pub fn starter(&self, ui: &mut Ui, p: &mut Probe, s: &mut Session, ally: bool) -> bool {
        let (key, title, unit, who) = if ally {
            ("wound", "Protector", BATTLE_UNITS[1], "another ally")
        } else {
            ("hurt", "Digger", shop::DIGGER, "this unit")
        };
        let i = usize::from(!ally) as f32;
        let size = self.size;
        let phone = size < 2;
        let gap = t::tree_gap();
        let width = (self.screen.width() - gap * 3.) / 2.;
        let r = if phone {
            Rect::from_min_size(
                pos2(gap + (gap + width) * i, [47., 66.][size]),
                vec2(width, [43., 62.][size]),
            )
        } else {
            Rect::from_min_size(pos2(12., 44. + i * 90.), vec2(196., 82.))
        };
        let resp = theme::hit(ui, p, key, r, Sense::click());
        let on = ally == s.run.ally;
        let border = if on {
            t::tree_white()
        } else {
            t::tree_button()
        };
        ui.painter().rect_stroke(
            r,
            t::tree_corner(),
            Stroke::new(if on { t::tree_arrow() } else { t::thin() }, border),
            StrokeKind::Inside,
        );
        theme::focus_ring(ui, r, t::tree_corner(), &resp);
        let iw = t::tree_sidebar()[size];
        let at = r.left_center() + vec2(5. + iw / 2., 0.);
        s.portraits
            .push((unit.source_id, at, iw * 0.49, if on { 1. } else { 0.7 }));
        let tx = r.left() + iw + if phone { 10. } else { 14. };
        let y = r.top() + [16., 33., 42.][size];
        let col = if on { t::tree_white() } else { t::tree_note() };
        let size_text = [11., 11.5, 12.5][size];
        let font = if on {
            theme::font_bold(size_text)
        } else {
            theme::font_regular(size_text)
        };
        let body = Rect::from_min_max(pos2(tx - gap, r.top() + 2.), r.max - vec2(2., 2.));
        ui.painter().rect_filled(
            body,
            t::tree_corner(),
            if on { t::tree_lift() } else { t::tree_idle() },
        );
        graph::paint_diamond(
            ui,
            pos2(tx + 4., y),
            6.,
            if on {
                t::tree_white()
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(t::thin(), t::tree_white()),
        );
        p.push_panel(r);
        if size != 0 {
            theme::paint_text(
                ui,
                p,
                pos2(tx, r.top() + if phone { 15. } else { 19. }),
                Align2::LEFT_CENTER,
                title,
                theme::title_font(if phone { 13.5 } else { 16. }),
                theme::with_alpha(theme::key_color(unit.ability()), if on { 1. } else { 0.75 }),
            );
        }
        let text = if size > 0 {
            who
        } else if ally {
            "ally"
        } else {
            "self"
        };
        theme::paint_text(
            ui,
            p,
            pos2(tx + 16., y),
            Align2::LEFT_CENTER,
            text,
            font.clone(),
            col,
        );
        theme::paint_text(
            ui,
            p,
            pos2(
                tx + if size > 0 { 16. } else { 1. },
                y + if phone { 14. } else { 16. },
            ),
            Align2::LEFT_CENTER,
            "loses HP",
            font,
            col,
        );
        p.pop_panel();
        resp.clicked() && !on
    }
    pub fn heading(&self, ui: &Ui, p: &mut Probe) {
        let size = self.size;
        let phone = size < 2;
        let y = [23., 28., 23.][size];
        theme::paint_text(
            ui,
            p,
            pos2(if phone { 10. } else { 228. }, y),
            Align2::LEFT_CENTER,
            "Fuse",
            theme::font_bold(t::tree_title()[size]),
            t::tree_white(),
        );
        if size != 0 {
            theme::paint_text(
                ui,
                p,
                if phone { pos2(10., 56.) } else { pos2(12., y) },
                Align2::LEFT_CENTER,
                "Starts when",
                theme::font_regular(if phone { 12. } else { 13. }),
                t::tree_muted(),
            );
        }
        if !phone {
            theme::paint_text(
                ui,
                p,
                pos2(276., y),
                Align2::LEFT_CENTER,
                "Protector + Digger",
                theme::font_regular(t::tree_button_font()),
                t::tree_muted(),
            );
            let x = t::tree_rail();
            ui.painter().line_segment(
                [
                    pos2(x, t::tree_gap()),
                    pos2(x, self.screen.height() - t::tree_gap()),
                ],
                Stroke::new(t::thin(), t::hover_bg()),
            );
        }
    }
    pub fn button(&self, ui: &mut Ui, p: &mut Probe, id: &str, label: &str, enabled: bool) -> bool {
        let phone = self.size < 2;
        let (w, h) = (self.screen.width(), self.screen.height());
        let main = id == "confirm";
        let (x, y, width, height) = match (phone, id) {
            (true, "confirm") => (172., h - 52., w - 180., t::tree_main()),
            (true, "undo" | "clear") => (
                if id == "undo" { 8. } else { 90. },
                h - 52.,
                74.,
                t::tree_main(),
            ),
            (true, _) => (
                if id == "cancel" { w - 82. } else { w - 160. },
                if self.size == 0 { 9. } else { 13. },
                if id == "cancel" { 74. } else { 72. },
                28.,
            ),
            (false, "confirm") => (12., h - 56., 196., t::tree_main()),
            (false, "undo" | "clear") => (if id == "undo" { 12. } else { 114. }, h - 98., 94., 34.),
            (false, _) => (
                if id == "cancel" { w - 90. } else { w - 176. },
                6.,
                80.,
                34.,
            ),
        };
        let r = Rect::from_min_size(pos2(x, y), vec2(width, height));
        let stroke = if main {
            if enabled {
                t::gold()
            } else {
                Color32::TRANSPARENT
            }
        } else {
            t::tree_button()
        };
        let corner = if main { t::tree_corner() } else { height * 0.5 };
        ui.painter().rect(
            r,
            corner,
            if main { t::battle_btn_bg() } else { t::bg() },
            Stroke::new(t::thin(), stroke),
            StrokeKind::Inside,
        );
        let font = if main {
            theme::font_bold(t::tree_button_font())
        } else {
            theme::font_regular(t::tree_button_font())
        };
        theme::paint_text(
            ui,
            p,
            r.center(),
            Align2::CENTER_CENTER,
            label,
            font,
            if main {
                if enabled { t::gold() } else { t::tree_grey() }
            } else {
                t::paper()
            },
        );
        if !enabled {
            return false;
        }
        let resp = theme::hit(
            ui,
            p,
            id,
            Rect::from_center_size(r.center(), vec2(width, height.max(t::touch_size()))),
            Sense::click(),
        );
        theme::focus_ring(ui, r, corner, &resp);
        resp.clicked()
    }
}

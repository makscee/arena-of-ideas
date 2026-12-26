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
                t::tree_tray_x()[self.size]
                    .min(self.shelf.width() - 4. * step - if self.size == 0 { 30. } else { 36. })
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
                pos2(gap + (gap + width) * i, t::tree_starter_y()[size]),
                vec2(width, t::tree_starter_height()[size]),
            )
        } else {
            Rect::from_min_size(
                pos2(
                    t::tree_starter_inset()[size],
                    t::tree_starter_y()[size] + i * (t::tree_starter_height()[size] + gap),
                ),
                vec2(t::tree_rail_width(), t::tree_starter_height()[size]),
            )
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
        s.portraits.push((
            unit.source_id,
            at,
            iw * t::tree_starter_scale(),
            if on { 1. } else { 0.7 },
        ));
        shop::stats(ui, unit, at, iw * t::tree_starter_scale());
        if !on {
            ui.painter().rect_filled(
                Rect::from_min_size(
                    r.min + Vec2::splat(t::tree_arrow()),
                    vec2(iw + gap, r.height() - 2. * t::tree_arrow()),
                ),
                t::tree_corner(),
                theme::with_alpha(t::bg(), 0.45),
            );
        }
        let tx = r.left() + iw + t::tree_starter_gap()[size];
        let y = r.top() + t::tree_starter_line()[size];
        let col = if on { t::tree_white() } else { t::tree_note() };
        let size_text = t::tree_starter_font()[size];
        let font = if on {
            theme::font_bold(size_text)
        } else {
            theme::font_regular(size_text)
        };
        let body = Rect::from_min_max(
            pos2(tx - t::tree_cross(), r.top() + 2.),
            r.max - vec2(2., 2.),
        );
        ui.painter().rect_filled(
            body,
            t::tree_corner(),
            if on { t::tree_lift() } else { t::tree_idle() },
        );
        graph::paint_diamond(
            ui,
            pos2(tx + 4., y),
            t::tree_starter_mark(),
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
                theme::title_font(t::tree_starter_title()[size]),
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
        let y = t::tree_header_y()[size];
        theme::paint_text(
            ui,
            p,
            pos2(
                if phone {
                    t::tree_detail_pad()
                } else {
                    t::tree_rail() + t::tree_starter_inset()[size]
                },
                y,
            ),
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
                pos2(t::tree_rail() + t::tree_main() + t::tree_gap() * 2., y),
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
        let gap = t::tree_gap();
        let inset = t::tree_starter_inset()[self.size];
        let main_y = h - inset - t::tree_main();
        let small = t::tree_small_button()[self.size];
        let nav = t::tree_nav_width()[self.size];
        let nav_h = t::tree_nav_height()[self.size];
        let x = inset + 2. * (small + gap);
        let (x, y, width, height) = match id {
            "confirm" if phone => (x, main_y, w - x - gap, t::tree_main()),
            "confirm" => (inset, main_y, t::tree_rail_width(), t::tree_main()),
            "undo" | "clear" => {
                let x = if id == "undo" {
                    inset
                } else {
                    inset + small + gap
                };
                if phone {
                    (x, main_y, small, t::tree_main())
                } else {
                    (x, main_y - gap - nav_h, small, nav_h)
                }
            }
            _ => {
                let right = w - if phone { gap } else { t::tree_detail_pad() };
                let (x, width) = if id == "cancel" {
                    (right - nav, nav)
                } else if phone {
                    (right - 2. * nav - t::tree_cross(), nav - t::tree_arrow())
                } else {
                    (right - 2. * nav - t::tree_corner(), nav)
                };
                (x, t::tree_nav_y()[self.size], width, nav_h)
            }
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
        let hit = Rect::from_center_size(r.center(), vec2(width, height.max(t::touch_size())));
        p.push_panel(hit);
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
        p.pop_panel();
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

//! Shared palette, fonts, Game-icons textures, raw RGBA portraits, credits, and probe helpers.
use super::read::ReadLine;
use arena::constellation_icons;
use bevy_egui::egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};
use serde::Serialize;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

// Palette tuned to near-black navy field, thin circles, colour per ability, calm.
// Every text colour below exceeds 4.5:1 contrast against BG, FIELD_BG, BOARD_BG and PANEL.
pub const BG: Color32 = Color32::from_rgb(8, 12, 20); // #080c14
pub const FIELD_BG: Color32 = Color32::from_rgb(9, 14, 24); // #090e18
pub const BOARD_BG: Color32 = Color32::from_rgb(11, 15, 24); // #0b0f18
pub const PANEL: Color32 = Color32::from_rgb(17, 22, 33); // #111621
pub const SURFACE: Color32 = Color32::from_rgb(26, 34, 49); // #1a2231
pub const HOVER_BG: Color32 = Color32::from_rgb(36, 48, 68); // #243044
pub const BORDER: Color32 = Color32::from_rgb(52, 65, 86); // #344156
pub const DIVIDER: Color32 = Color32::from_rgb(41, 49, 66); // #293142
pub const LINE: Color32 = Color32::from_rgb(142, 158, 185); // #8e9eb9

pub const GOLD: Color32 = Color32::from_rgb(245, 210, 142); // #f5d28e trigger
pub const SHIELD: Color32 = Color32::from_rgb(255, 226, 148); // #ffe294
pub const HEAL: Color32 = Color32::from_rgb(104, 225, 188); // #68e1bc
pub const THORNS: Color32 = Color32::from_rgb(255, 144, 136); // #ff9088
pub const EXPOSE: Color32 = Color32::from_rgb(255, 147, 136); // #ff9388
pub const MISSILE: Color32 = Color32::from_rgb(119, 206, 255); // #77ceff

pub const TEXT: Color32 = Color32::from_rgb(238, 243, 251); // #eef3fb
pub const MUTED: Color32 = Color32::from_rgb(174, 188, 210); // #aebcd2
pub const DIM_TEXT: Color32 = Color32::from_rgb(148, 163, 187); // #94a3bb (>=6.5:1 on PANEL)
pub const DARK_GLYPH: Color32 = Color32::from_rgb(8, 16, 29); // #08101d
pub const FOCUS_RING: Color32 = Color32::WHITE;

pub const PWR_GOLD: Color32 = Color32::from_rgb(255, 212, 131); // #ffd483
pub const HP_RED: Color32 = Color32::from_rgb(255, 158, 151); // #ff9e97
pub const SUPPORT_RING: Color32 = Color32::from_rgb(176, 197, 211); // #b0c5d3
pub const ALLY_RING: Color32 = Color32::from_rgb(133, 221, 255); // #85ddff
pub const FOE_RING: Color32 = Color32::from_rgb(237, 152, 153); // #ed9899

pub const WALK_ICON_KEYS: [&str; 7] = [
    "strike", "wound", "shield", "thorn", "heal", "expose", "shot",
];

const FONT_REGULAR: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Bold.ttf");
const FONT_SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans-Bold.ttf");

const PORTRAIT_SIZE: usize = 160;
const PORTRAIT_BYTES: usize = PORTRAIT_SIZE * PORTRAIT_SIZE * 4;
const PORTRAIT_SUPPORT: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/support.rgba");
const PORTRAIT_ALLY: &[u8] = include_bytes!("../../fixtures/constellation/portraits/ally.rgba");
const PORTRAIT_ATTACKER: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/attacker.rgba");

pub fn key_color(key: &str) -> Color32 {
    match key {
        "shield" => SHIELD,
        "heal" | "revive" => HEAL,
        "thorn" | "bomb" => THORNS,
        "expose" => EXPOSE,
        "shot" => MISSILE,
        _ => GOLD,
    }
}

pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Desaturate a color toward neutral grey for spent status state language.
pub fn desaturate(c: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let mix = |ch: u8| {
        ((ch as f32) * (1.0 - t) + lum * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(mix(c.r()), mix(c.g()), mix(c.b()), c.a())
}

thread_local! {
    static FONTS_READY: Cell<bool> = const { Cell::new(false) };
}

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_bold(size: f32) -> FontId {
    if FONTS_READY.with(Cell::get) {
        FontId::new(size, FontFamily::Name("type_bold".into()))
    } else {
        FontId::proportional(size)
    }
}

/// Install SometypeMono Regular/Bold + DejaVuSans symbol fallback once per egui context.
/// `ctx.set_fonts` takes effect on the next frame, so `FONTS_READY` gates `"type_bold"`.
pub fn ensure_fonts(ctx: &Context) {
    let target = FontFamily::Name("type_bold".into());
    let ready = ctx.fonts_mut(|f| f.families().contains(&target));
    FONTS_READY.with(|cell| cell.set(ready));
    if ready {
        return;
    }
    let key = Id::new("constellation_fonts_installed");
    if ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        ctx.request_repaint();
        return;
    }
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    defs.font_data.insert(
        "arena_type".into(),
        Arc::new(FontData::from_static(FONT_REGULAR)),
    );
    defs.font_data.insert(
        "arena_type_bold".into(),
        Arc::new(FontData::from_static(FONT_BOLD)),
    );
    defs.font_data.insert(
        "arena_symbols".into(),
        Arc::new(FontData::from_static(FONT_SYMBOLS)),
    );

    let mut regular = vec!["arena_type".to_owned(), "arena_symbols".to_owned()];
    regular.extend(fallback.iter().cloned());
    let mut bold = vec!["arena_type_bold".to_owned(), "arena_symbols".to_owned()];
    bold.extend(fallback);

    defs.families
        .insert(FontFamily::Proportional, regular.clone());
    defs.families.insert(FontFamily::Monospace, regular);
    defs.families
        .insert(FontFamily::Name("type_bold".into()), bold);

    ctx.set_fonts(defs);
    ctx.data_mut(|d| d.insert_temp(key, true));
    ctx.request_repaint();
}

/// Fallback initials for any key without a loaded icon mask.
pub fn icon_initials(key: &str) -> &'static str {
    match key {
        "wound" => "AH",
        "strike" => "AS",
        "shield" => "Sh",
        "thorn" => "Th",
        "shot" => "M",
        "expose" => "E",
        "heal" => "H",
        _ => "?",
    }
}

#[derive(Default)]
pub struct AssetCache {
    icons: HashMap<(String, bool), Option<TextureHandle>>,
    portraits: [Option<TextureHandle>; 3],
}

impl AssetCache {
    /// Load a Game-icons alpha mask once as a white RGBA texture with linear filtering.
    /// Reads `mask.size` dynamically so resolution updates from #182 work automatically.
    pub fn icon_texture(
        &mut self,
        ctx: &Context,
        key: &str,
        small: bool,
    ) -> Option<&TextureHandle> {
        let entry = self
            .icons
            .entry((key.to_string(), small))
            .or_insert_with(|| {
                let mask = constellation_icons::icon_mask(key, small)?;
                let rgba = mask.to_rgba_white();
                let img = ColorImage::from_rgba_unmultiplied([mask.size, mask.size], &rgba);
                Some(ctx.load_texture(
                    format!(
                        "constellation-icon-{key}-{}",
                        if small { "sm" } else { "lg" }
                    ),
                    img,
                    TextureOptions::LINEAR,
                ))
            });
        entry.as_ref()
    }

    pub fn portrait_texture(&mut self, ctx: &Context, unit_idx: usize) -> Option<&TextureHandle> {
        if unit_idx >= 3 {
            return None;
        }
        if self.portraits[unit_idx].is_none() {
            let bytes = match unit_idx {
                0 => PORTRAIT_SUPPORT,
                1 => PORTRAIT_ALLY,
                _ => PORTRAIT_ATTACKER,
            };
            assert_eq!(bytes.len(), PORTRAIT_BYTES);
            let img = ColorImage::from_rgba_unmultiplied([PORTRAIT_SIZE, PORTRAIT_SIZE], bytes);
            self.portraits[unit_idx] = Some(ctx.load_texture(
                format!("constellation-portrait-{unit_idx}"),
                img,
                TextureOptions::LINEAR,
            ));
        }
        self.portraits[unit_idx].as_ref()
    }
}

/// Paint a single icon (`small` for compact circles or anything drawn below 24 logical px).
pub fn paint_icon(
    ui: &Ui,
    assets: &mut AssetCache,
    center: Pos2,
    size: f32,
    key: &str,
    small: bool,
    tint: Color32,
) {
    let use_small = small || size < 24.0;
    if let Some(tex) = assets.icon_texture(ui.ctx(), key, use_small) {
        let rect = Rect::from_center_size(center, Vec2::splat(size));
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
    } else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            icon_initials(key),
            font_bold((size * 0.65).max(10.0)),
            tint,
        );
    }
}

/// `(text, x0, y0, x1, y1, panel_x0, panel_y0, panel_x1, panel_y1)`
pub type TextRectEntry = (String, f32, f32, f32, f32, f32, f32, f32, f32);

/// Structural & visual telemetry recorded per painted graph for walk assertions.
#[derive(Serialize, Clone, Debug)]
pub struct GraphMetric {
    pub nodes: usize,
    pub painted_edges: usize,
    pub filled_nodes: Vec<u32>,
    pub active_nodes: Vec<u32>,
    pub circle_d: f32,
    pub bounds: [f32; 4],
}

/// Read-only probe exported every frame to `window.arenaReview`.
#[derive(Serialize, Default)]
pub struct Probe {
    pub controls: Vec<(String, f32, f32)>,
    pub control_rects: Vec<(String, f32, f32, f32, f32)>,
    pub text_rects: Vec<TextRectEntry>,
    /// `(label, cx, cy, radius)` for graph and inventory circles
    pub node_circles: Vec<(String, f32, f32, f32)>,
    pub graphs: Vec<GraphMetric>,
    /// Exact square well rects on Scale screen (`[x0, y0, x1, y1]`).
    pub scale_wells: Vec<[f32; 4]>,
    /// `(circle_diameter, painted_edges)` for the 4 pairs in Scale's smallest-readable-size strip.
    pub scale_size_strip: Vec<(f32, usize)>,
    pub focused: Option<String>,
    #[serde(skip)]
    panel_stack: Vec<Rect>,
    #[serde(skip)]
    pub pending_focus: Option<String>,
}

impl Probe {
    pub fn push_panel(&mut self, r: Rect) {
        self.panel_stack.push(r);
    }

    pub fn pop_panel(&mut self) {
        self.panel_stack.pop();
    }

    pub fn current_panel(&self) -> Rect {
        self.panel_stack
            .last()
            .copied()
            .unwrap_or(Rect::from_min_max(pos2(0.0, 0.0), pos2(10000.0, 10000.0)))
    }

    pub fn record_control(&mut self, id: &str, r: Rect) {
        let c = r.center();
        self.controls.push((id.into(), c.x, c.y));
        self.control_rects
            .push((id.into(), r.min.x, r.min.y, r.max.x, r.max.y));
    }

    pub fn record_text(&mut self, label: &str, r: Rect) {
        if r.width() > 0.0 && r.height() > 0.0 {
            let p = self.current_panel();
            self.text_rects.push((
                label.into(),
                r.min.x,
                r.min.y,
                r.max.x,
                r.max.y,
                p.min.x,
                p.min.y,
                p.max.x,
                p.max.y,
            ));
        }
    }

    pub fn record_circle(&mut self, label: &str, center: Pos2, radius: f32) {
        if radius > 0.0 {
            self.node_circles
                .push((label.into(), center.x, center.y, radius));
        }
    }
}

pub fn panel(ui: &Ui, r: Rect, fill: Color32, stroke: Color32, radius: f32) {
    ui.painter().rect(
        r,
        radius,
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
}

pub fn hit(ui: &mut Ui, probe: &mut Probe, id: &str, r: Rect, sense: Sense) -> Response {
    probe.record_control(id, r);
    let egui_id = Id::new(("constellation", id));
    if probe.pending_focus.as_deref() == Some(id) {
        ui.memory_mut(|m| m.request_focus(egui_id));
        probe.pending_focus = None;
    }
    let resp = ui
        .interact(r, egui_id, sense)
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.has_focus() {
        probe.focused = Some(id.into());
    }
    resp
}

pub fn focus_ring(ui: &Ui, r: Rect, radius: f32, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.0),
            radius + 2.0,
            Stroke::new(2.0, FOCUS_RING),
            StrokeKind::Outside,
        );
    }
}

pub fn paint_text(
    ui: &Ui,
    probe: &mut Probe,
    pos: Pos2,
    align: Align2,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Rect {
    let s = text.into();
    let r = ui.painter().text(pos, align, &s, font, color);
    probe.record_text(&s, r);
    r
}

pub fn paint_wrapped(
    ui: &Ui,
    probe: &mut Probe,
    top_left: Pos2,
    max_width: f32,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Rect {
    let s = text.into();
    let galley = ui.fonts_mut(|f| f.layout(s.clone(), font, color, max_width.max(40.0)));
    let r = Rect::from_min_size(top_left, galley.size());
    ui.painter().galley(top_left, galley, color);
    probe.record_text(&s, r);
    r
}

/// Measure height of `ReadLine` rows with hanging indent when lines wrap.
pub fn measure_read_lines(ui: &Ui, max_width: f32, lines: &[ReadLine], font: &FontId) -> f32 {
    let mut y = 0.0f32;
    for (idx, line) in lines.iter().enumerate() {
        let base_indent = line.depth as f32 * 14.0;
        let first_w = (max_width - base_indent).max(60.0);
        let galley = ui.fonts_mut(|f| f.layout(line.text.clone(), font.clone(), TEXT, first_w));
        let rows = galley.rows.len();
        if rows <= 1 {
            y += galley.size().y;
        } else {
            // Re-measure with hanging indent for continuation rows.
            let line_h = galley.rows[0].rect().height();
            let first_len = galley.rows[0].glyphs.len();
            let split_byte = line
                .text
                .char_indices()
                .nth(first_len)
                .map_or(line.text.len(), |(b, _)| b);
            let rest = line.text[split_byte..].trim_start();
            y += line_h;
            if !rest.is_empty() {
                let cont_w = (max_width - base_indent - 12.0).max(60.0);
                let g2 = ui.fonts_mut(|f| f.layout(rest.to_string(), font.clone(), TEXT, cont_w));
                y += g2.size().y;
            }
        }
        if idx + 1 < lines.len() {
            y += 3.0;
        }
    }
    y
}

/// Paint `ReadLine` rows with a hanging indent whenever a line wraps.
pub fn paint_read_lines(
    ui: &Ui,
    probe: &mut Probe,
    top_left: Pos2,
    max_width: f32,
    lines: &[ReadLine],
    font: FontId,
    color: Color32,
) -> f32 {
    let mut y = top_left.y;
    for (idx, line) in lines.iter().enumerate() {
        let base_indent = line.depth as f32 * 14.0;
        let first_x = top_left.x + base_indent;
        let first_w = (max_width - base_indent).max(60.0);
        let galley = ui.fonts_mut(|f| f.layout(line.text.clone(), font.clone(), color, first_w));
        if galley.rows.len() <= 1 {
            let r = Rect::from_min_size(pos2(first_x, y), galley.size());
            ui.painter().galley(pos2(first_x, y), galley, color);
            probe.record_text(&line.text, r);
            y = r.bottom();
        } else {
            let first_len = galley.rows[0].glyphs.len();
            let split_byte = line
                .text
                .char_indices()
                .nth(first_len)
                .map_or(line.text.len(), |(b, _)| b);
            let head = line.text[..split_byte].trim_end();
            let rest = line.text[split_byte..].trim_start();

            let g_head =
                ui.fonts_mut(|f| f.layout(head.to_string(), font.clone(), color, first_w + 4.0));
            let r_head = Rect::from_min_size(pos2(first_x, y), g_head.size());
            ui.painter().galley(pos2(first_x, y), g_head, color);
            probe.record_text(head, r_head);
            y = r_head.bottom();

            if !rest.is_empty() {
                let cont_x = first_x + 12.0;
                let cont_w = (max_width - base_indent - 12.0).max(60.0);
                let g_rest =
                    ui.fonts_mut(|f| f.layout(rest.to_string(), font.clone(), color, cont_w));
                let r_rest = Rect::from_min_size(pos2(cont_x, y), g_rest.size());
                ui.painter().galley(pos2(cont_x, y), g_rest, color);
                probe.record_text(rest, r_rest);
                y = r_rest.bottom();
            }
        }
        if idx + 1 < lines.len() {
            y += 3.0;
        }
    }
    y
}

/// Paint a standard interactive button with visible keyboard focus ring.
/// Keep `filled: true` for the single primary action per screen; quiet buttons pass `accent = TEXT, filled = false`.
#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut Ui,
    probe: &mut Probe,
    r: Rect,
    id: &str,
    label: &str,
    accent: Color32,
    enabled: bool,
    filled: bool,
) -> bool {
    let resp = enabled.then(|| hit(ui, probe, id, r, Sense::click()));
    let hover = resp.as_ref().is_some_and(|v| v.hovered() || v.has_focus());
    let fill = if !enabled {
        PANEL
    } else if filled {
        if hover {
            Color32::from_rgb(
                accent.r().saturating_add(14),
                accent.g().saturating_add(10),
                accent.b().saturating_add(10),
            )
        } else {
            accent
        }
    } else if hover {
        HOVER_BG
    } else {
        SURFACE
    };
    let border = if !enabled {
        BORDER
    } else if filled {
        accent
    } else if hover {
        LINE
    } else if accent != TEXT {
        accent
    } else {
        BORDER
    };
    let ink = if !enabled {
        DIM_TEXT
    } else if filled {
        DARK_GLYPH
    } else if hover {
        TEXT
    } else {
        accent
    };
    ui.painter().rect(
        r,
        CornerRadius::same(8),
        fill,
        Stroke::new(if filled || hover { 1.4 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    if let Some(ref v) = resp {
        focus_ring(ui, r, 8.0, v);
    }
    let mut font_size = if r.width() < 76.0 { 13.0 } else { 14.0 };
    let make_font = |sz: f32| {
        if filled {
            font_bold(sz)
        } else {
            font_regular(sz)
        }
    };
    let max_lbl_w = (r.width() - 8.0).max(20.0);
    while font_size > 10.5 {
        let w = ui
            .fonts_mut(|f| f.layout_no_wrap(label.into(), make_font(font_size), ink))
            .size()
            .x;
        if w <= max_lbl_w {
            break;
        }
        font_size = (font_size - 0.5).max(10.5);
    }
    let font = make_font(font_size);
    probe.push_panel(r);
    paint_text(
        ui,
        probe,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        ink,
    );
    probe.pop_panel();
    resp.is_some_and(|v| v.clicked())
}

/// Paint a quiet toggle/tab button with subtle pressed state.
pub fn toggle_button(
    ui: &mut Ui,
    probe: &mut Probe,
    r: Rect,
    id: &str,
    label: &str,
    pressed: bool,
) -> bool {
    let resp = hit(ui, probe, id, r, Sense::click());
    let hover = resp.hovered() || resp.has_focus();
    let fill = if pressed {
        Color32::from_rgb(44, 42, 38)
    } else if hover {
        HOVER_BG
    } else {
        SURFACE
    };
    let border = if pressed {
        Color32::from_rgb(138, 114, 82)
    } else if hover {
        LINE
    } else {
        BORDER
    };
    let ink = if pressed { GOLD } else { TEXT };
    ui.painter().rect(
        r,
        CornerRadius::same(8),
        fill,
        Stroke::new(if pressed || hover { 1.3 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    if pressed {
        // Active tab/toggle underline so selected state reads clearly without colour alone.
        let inset = (r.width() * 0.16).clamp(6.0, 14.0);
        let y = r.bottom() - 3.0;
        ui.painter().line_segment(
            [pos2(r.left() + inset, y), pos2(r.right() - inset, y)],
            Stroke::new(2.2, GOLD),
        );
    }
    focus_ring(ui, r, 8.0, &resp);
    let size = if r.width() < 74.0 { 12.5 } else { 13.5 };
    probe.push_panel(r);
    paint_text(
        ui,
        probe,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        if pressed {
            font_bold(size)
        } else {
            font_regular(size)
        },
        ink,
    );
    probe.pop_panel();
    resp.clicked()
}

/// Modal overlay listing credits for the walk icons used in this prototype.
pub fn show_credits_modal(ui: &mut Ui, probe: &mut Probe, screen: Rect, open: &mut bool) {
    ui.painter()
        .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(4, 7, 13, 224));
    let narrow = screen.width() < 360.0;
    let w = (screen.width() - if narrow { 12.0 } else { 20.0 }).min(560.0);
    let h = (screen.height() - if narrow { 12.0 } else { 24.0 }).min(548.0);
    let box_r = Rect::from_center_size(screen.center(), vec2(w, h));
    panel(ui, box_r, PANEL, BORDER, 12.0);
    probe.push_panel(box_r);

    let pad = if narrow { 10.0 } else { 14.0 };
    let heading = if w < 380.0 {
        "Icon Credits"
    } else {
        "Icon Credits · Game-icons.net"
    };
    paint_text(
        ui,
        probe,
        pos2(box_r.left() + pad, box_r.top() + 26.0),
        Align2::LEFT_CENTER,
        heading,
        font_bold(15.0),
        GOLD,
    );
    let close_r = Rect::from_min_size(
        pos2(box_r.right() - pad - 76.0, box_r.top() + 6.0),
        vec2(76.0, 44.0),
    );
    if button(
        ui,
        probe,
        close_r,
        "close-credits",
        "Close",
        TEXT,
        true,
        false,
    ) {
        *open = false;
    }

    let mut y = box_r.top() + 54.0;
    let max_w = box_r.width() - pad * 2.0;
    let f1 = font_regular(if narrow { 11.0 } else { 12.5 });
    let f2 = font_regular(if narrow { 10.0 } else { 11.5 });
    let notice = paint_wrapped(
        ui,
        probe,
        pos2(box_r.left() + pad, y),
        max_w,
        "Game-icons.net assets used in this prototype:",
        f1.clone(),
        MUTED,
    );
    y = notice.bottom() + if narrow { 5.0 } else { 8.0 };

    let credits = constellation_icons::credits_for_keys(&WALK_ICON_KEYS);
    for c in credits {
        let line1 = format!(
            "{} — \"{}\" by {} ({})",
            c.name, c.title, c.creator, c.license
        );
        let h1 = ui
            .fonts_mut(|f| f.layout(line1.clone(), f1.clone(), TEXT, max_w))
            .size()
            .y;
        let h2 = ui
            .fonts_mut(|f| f.layout(c.source_url.clone(), f2.clone(), MUTED, max_w))
            .size()
            .y;
        if y + h1 + 2.0 + h2 > box_r.bottom() - 6.0 {
            break;
        }
        let r1 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, y),
            max_w,
            line1,
            f1.clone(),
            TEXT,
        );
        let r2 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, r1.bottom() + 1.5),
            max_w,
            &c.source_url,
            f2.clone(),
            MUTED,
        );
        y = r2.bottom() + if narrow { 4.5 } else { 7.0 };
    }
    probe.pop_panel();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_rgba_portraits_match_160px_and_are_non_blank() {
        for (name, bytes) in [
            ("support", PORTRAIT_SUPPORT),
            ("ally", PORTRAIT_ALLY),
            ("attacker", PORTRAIT_ATTACKER),
        ] {
            assert_eq!(bytes.len(), PORTRAIT_BYTES, "{name} RGBA byte size");
            let lit = bytes
                .chunks_exact(4)
                .filter(|p| p[3] > 200 && (p[0] > 40 || p[1] > 40 || p[2] > 40))
                .count();
            assert!(lit > 400, "{name} portrait appears blank ({lit} lit px)");
        }
    }

    #[test]
    fn final_icon_masks_load_for_walk_subset() {
        for key in WALK_ICON_KEYS {
            let lg = constellation_icons::icon_mask(key, false).expect(key);
            let sm = constellation_icons::icon_mask(key, true).expect(key);
            assert_eq!(lg.alpha.len(), lg.size * lg.size);
            assert_eq!(sm.alpha.len(), sm.size * sm.size);
        }
    }
}

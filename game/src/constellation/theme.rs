//! Shared palette, fonts, Game-icons textures, portraits, credits, and probe helpers.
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

const FONT_REGULAR: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Bold.ttf");
const FONT_SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans-Bold.ttf");

const PORTRAIT_SUPPORT: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/support.png");
const PORTRAIT_ALLY: &[u8] = include_bytes!("../../fixtures/constellation/portraits/ally.png");
const PORTRAIT_ATTACKER: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/attacker.png");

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
    /// Reads `mask.size` dynamically so higher-resolution updates from #182 work automatically.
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
            if let Ok((w, h, rgba)) = decode_png_rgba(bytes) {
                let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                self.portraits[unit_idx] = Some(ctx.load_texture(
                    format!("constellation-portrait-{unit_idx}"),
                    img,
                    TextureOptions::LINEAR,
                ));
            }
        }
        self.portraits[unit_idx].as_ref()
    }
}

/// Paint a single icon (`small` for compact 22px circles, `false` for full circles).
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

/// Read-only probe exported every frame to `window.arenaReview`.
#[derive(Serialize, Default)]
pub struct Probe {
    pub controls: Vec<(String, f32, f32)>,
    pub control_rects: Vec<(String, f32, f32, f32, f32)>,
    pub text_rects: Vec<(String, f32, f32, f32, f32)>,
    pub focused: Option<String>,
}

impl Probe {
    pub fn record_control(&mut self, id: &str, r: Rect) {
        let c = r.center();
        self.controls.push((id.into(), c.x, c.y));
        self.control_rects
            .push((id.into(), r.min.x, r.min.y, r.max.x, r.max.y));
    }

    pub fn record_text(&mut self, label: &str, r: Rect) {
        if r.width() > 0.0 && r.height() > 0.0 {
            self.text_rects
                .push((label.into(), r.min.x, r.min.y, r.max.x, r.max.y));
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
    let resp = ui
        .interact(r, Id::new(("constellation", id)), sense)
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

/// Paint a standard interactive button with visible keyboard focus ring.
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
    } else if hover || filled || accent != TEXT {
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
    let font_size = if r.width() < 76.0 { 13.0 } else { 14.0 };
    let font = if filled {
        font_bold(font_size)
    } else {
        font_regular(font_size)
    };
    paint_text(
        ui,
        probe,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        ink,
    );
    resp.is_some_and(|v| v.clicked())
}

/// Paint a toggle/tab button with pressed state highlight.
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
        Color32::from_rgb(48, 44, 38)
    } else if hover {
        HOVER_BG
    } else {
        SURFACE
    };
    let border = if pressed {
        Color32::from_rgb(138, 114, 82)
    } else if hover {
        GOLD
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
    focus_ring(ui, r, 8.0, &resp);
    let size = if r.width() < 74.0 { 12.5 } else { 13.5 };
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
    resp.clicked()
}

/// Modal overlay listing icon credits from `arena::constellation_icons::all_credits()`.
pub fn show_credits_modal(ui: &mut Ui, probe: &mut Probe, screen: Rect, open: &mut bool) {
    ui.painter()
        .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(4, 7, 13, 224));
    let w = (screen.width() - 20.0).min(560.0);
    let h = (screen.height() - 24.0).min(520.0);
    let box_r = Rect::from_center_size(screen.center(), vec2(w, h));
    panel(ui, box_r, PANEL, GOLD, 12.0);

    let pad = 14.0;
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

    let mut y = box_r.top() + 56.0;
    let max_w = box_r.width() - pad * 2.0;
    let notice = paint_wrapped(
        ui,
        probe,
        pos2(box_r.left() + pad, y),
        max_w,
        "Game-icons.net assets used in this prototype:",
        font_regular(12.5),
        MUTED,
    );
    y = notice.bottom() + 8.0;

    let credits = constellation_icons::all_credits();
    for c in credits {
        if y + 40.0 > box_r.bottom() - 8.0 {
            break;
        }
        let line1 = format!(
            "{} — \"{}\" by {} ({})",
            c.name, c.title, c.creator, c.license
        );
        let r1 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, y),
            max_w,
            line1,
            font_regular(12.5),
            TEXT,
        );
        let r2 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, r1.bottom() + 2.0),
            max_w,
            &c.source_url,
            font_regular(11.5),
            MUTED,
        );
        y = r2.bottom() + 7.0;
    }
}

// -----------------------------------------------------------------------------
// Minimal pure-Rust PNG (RGBA/RGB 8-bit, RFC 1951 inflate) decoder for portraits
// -----------------------------------------------------------------------------

pub fn decode_png_rgba(data: &[u8]) -> Result<(usize, usize, Vec<u8>), &'static str> {
    if data.len() < 8 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("not a PNG");
    }
    let mut pos = 8usize;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut color_type = 0u8;
    let mut idat = Vec::new();
    while pos + 12 <= data.len() {
        let len =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let kind = &data[pos + 4..pos + 8];
        let payload = data.get(pos + 8..pos + 8 + len).ok_or("truncated chunk")?;
        if kind == b"IHDR" && payload.len() >= 13 {
            width = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
            height = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            let bit_depth = payload[8];
            color_type = payload[9];
            if bit_depth != 8 || !matches!(color_type, 2 | 6) {
                return Err("unsupported PNG format");
            }
        } else if kind == b"IDAT" {
            idat.extend_from_slice(payload);
        } else if kind == b"IEND" {
            break;
        }
        pos += 12 + len;
    }
    if width == 0 || height == 0 || idat.len() < 6 {
        return Err("missing PNG data");
    }
    let raw = zlib_inflate(&idat)?;
    let bpp = if color_type == 6 { 4 } else { 3 };
    let stride = width * bpp;
    if raw.len() < height * (stride + 1) {
        return Err("short scanlines");
    }
    let mut recon = vec![0u8; height * stride];
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..y * (stride + 1) + 1 + stride];
        let row_off = y * stride;
        for x in 0..stride {
            let a = if x >= bpp {
                recon[row_off + x - bpp]
            } else {
                0
            };
            let b = if y > 0 {
                recon[row_off - stride + x]
            } else {
                0
            };
            let c = if y > 0 && x >= bpp {
                recon[row_off - stride + x - bpp]
            } else {
                0
            };
            let val = match filter {
                0 => src[x],
                1 => src[x].wrapping_add(a),
                2 => src[x].wrapping_add(b),
                3 => src[x].wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => src[x].wrapping_add(paeth(a, b, c)),
                _ => return Err("bad PNG filter"),
            };
            recon[row_off + x] = val;
        }
    }
    if bpp == 4 {
        Ok((width, height, recon))
    } else {
        let mut rgba = Vec::with_capacity(width * height * 4);
        for px in recon.chunks_exact(3) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        Ok((width, height, rgba))
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (a as i32, b as i32, c as i32);
    let p = ia + ib - ic;
    let pa = (p - ia).abs();
    let pb = (p - ib).abs();
    let pc = (p - ic).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    byte: usize,
    bit: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte: 0,
            bit: 0,
        }
    }
    fn bits(&mut self, n: u8) -> Result<u32, &'static str> {
        let mut out = 0u32;
        for i in 0..n {
            if self.byte >= self.data.len() {
                return Err("eof");
            }
            let b = (self.data[self.byte] >> self.bit) & 1;
            out |= (b as u32) << i;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.byte += 1;
            }
        }
        Ok(out)
    }
    fn align(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.byte += 1;
        }
    }
    fn read_u16_le(&mut self) -> Result<u16, &'static str> {
        if self.byte + 2 > self.data.len() {
            return Err("eof");
        }
        let v = u16::from_le_bytes([self.data[self.byte], self.data[self.byte + 1]]);
        self.byte += 2;
        Ok(v)
    }
}

struct HuffTable {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, &'static str> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            if l >= 16 {
                return Err("bad huff len");
            }
            if l > 0 {
                counts[l as usize] += 1;
            }
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for bits in 1..16 {
            offsets[bits] = total;
            total += counts[bits] as usize;
        }
        let mut symbols = vec![0u16; total];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let idx = offsets[l as usize];
                symbols[idx] = sym as u16;
                offsets[l as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, r: &mut BitReader<'_>) -> Result<u16, &'static str> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for len in 1..16 {
            code |= r.bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid huffman code")
    }
}

fn zlib_inflate(z: &[u8]) -> Result<Vec<u8>, &'static str> {
    if z.len() < 6 || (z[0] & 0x0f) != 8 {
        return Err("bad zlib header");
    }
    let start = if (z[1] & 0x20) != 0 { 6 } else { 2 };
    let mut r = BitReader::new(&z[start..z.len() - 4]);
    let mut out = Vec::new();
    const LEN_BASE: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXT: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXT: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    loop {
        let bfinal = r.bits(1)?;
        let btype = r.bits(2)?;
        if btype == 0 {
            r.align();
            let len = r.read_u16_le()? as usize;
            let _nlen = r.read_u16_le()?;
            if r.byte + len > r.data.len() {
                return Err("stored eof");
            }
            out.extend_from_slice(&r.data[r.byte..r.byte + len]);
            r.byte += len;
        } else if btype == 1 || btype == 2 {
            let (lit_tbl, dist_tbl) = if btype == 1 {
                let mut lit = vec![8u8; 288];
                lit[144..256].fill(9);
                lit[256..280].fill(7);
                (
                    HuffTable::from_lengths(&lit)?,
                    HuffTable::from_lengths(&[5u8; 32])?,
                )
            } else {
                let hlit = r.bits(5)? as usize + 257;
                let hdist = r.bits(5)? as usize + 1;
                let hclen = r.bits(4)? as usize + 4;
                let mut cl = [0u8; 19];
                for i in 0..hclen {
                    cl[CL_ORDER[i]] = r.bits(3)? as u8;
                }
                let cl_tbl = HuffTable::from_lengths(&cl)?;
                let mut lens = Vec::with_capacity(hlit + hdist);
                while lens.len() < hlit + hdist {
                    let sym = cl_tbl.decode(&mut r)?;
                    match sym {
                        0..=15 => lens.push(sym as u8),
                        16 => {
                            let prev = *lens.last().ok_or("bad repeat")?;
                            let rep = r.bits(2)? as usize + 3;
                            lens.resize(lens.len() + rep, prev);
                        }
                        17 => {
                            let rep = r.bits(3)? as usize + 3;
                            lens.resize(lens.len() + rep, 0);
                        }
                        18 => {
                            let rep = r.bits(7)? as usize + 11;
                            lens.resize(lens.len() + rep, 0);
                        }
                        _ => return Err("bad cl sym"),
                    }
                }
                (
                    HuffTable::from_lengths(&lens[..hlit])?,
                    HuffTable::from_lengths(&lens[hlit..hlit + hdist])?,
                )
            };
            loop {
                let sym = lit_tbl.decode(&mut r)? as usize;
                if sym < 256 {
                    out.push(sym as u8);
                } else if sym == 256 {
                    break;
                } else {
                    let li = sym - 257;
                    if li >= LEN_BASE.len() {
                        return Err("bad len sym");
                    }
                    let length = LEN_BASE[li] + r.bits(LEN_EXT[li])? as usize;
                    let di = dist_tbl.decode(&mut r)? as usize;
                    if di >= DIST_BASE.len() {
                        return Err("bad dist sym");
                    }
                    let dist = DIST_BASE[di] + r.bits(DIST_EXT[di])? as usize;
                    if dist > out.len() {
                        return Err("bad back ref");
                    }
                    for _ in 0..length {
                        let b = out[out.len() - dist];
                        out.push(b);
                    }
                }
            }
        } else {
            return Err("invalid btype");
        }
        if bfinal != 0 {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_portraits_decode_to_160px_rgba() {
        for (name, bytes) in [
            ("support", PORTRAIT_SUPPORT),
            ("ally", PORTRAIT_ALLY),
            ("attacker", PORTRAIT_ATTACKER),
        ] {
            let (w, h, rgba) = decode_png_rgba(bytes).expect(name);
            assert_eq!((w, h), (160, 160), "{name} dimensions");
            assert_eq!(rgba.len(), 160 * 160 * 4);
            let lit = rgba
                .chunks_exact(4)
                .filter(|p| p[3] > 200 && (p[0] > 40 || p[1] > 40 || p[2] > 40))
                .count();
            assert!(lit > 400, "{name} portrait appears blank ({lit} lit px)");
        }
    }
}

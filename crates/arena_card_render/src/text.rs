use crate::badges::{UNIT_H as H, W};
use crate::portrait::hex_rgb;
use crate::schema::{PaletteFile, RichRun};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

pub struct FontPack<'a> {
    pub blackletter: FontRef<'static>,
    pub bold: FontRef<'a>,
    pub regular: FontRef<'a>,
    pub symbols: FontRef<'a>,
}

impl<'a> FontPack<'a> {
    pub fn from_bytes(bold: &'a [u8], regular: &'a [u8], symbols: &'a [u8]) -> Result<Self, String> {
        Ok(Self {
            blackletter: FontRef::try_from_slice(include_bytes!("../../../assets/fonts/UnifrakturCook-Bold.ttf"))
                .map_err(|e| format!("blackletter font: {e}"))?,
            bold: FontRef::try_from_slice(bold).map_err(|e| format!("bold font: {e}"))?,
            regular: FontRef::try_from_slice(regular).map_err(|e| format!("regular font: {e}"))?,
            symbols: FontRef::try_from_slice(symbols).map_err(|e| format!("symbols font: {e}"))?,
        })
    }
}

pub fn is_symbol_char(ch: char) -> bool {
    matches!(
        ch,
        '◈' | '✦' | '★' | '☆' | '◆' | '◇' | '↳' | '▲' | '▼' | '◀' | '▶' | '→'
            | '❄' | '✧' | '♥' | '↻' | '↑' | '↓' | '←' | '▸' | '❚' | '●' | '○'
    )
}

/// Returns true iff `ch` resolves to a real non-`.notdef` glyph in the font that will render it.
pub fn has_glyph(fonts: &FontPack, ch: char) -> bool {
    let font = if is_symbol_char(ch) {
        &fonts.symbols
    } else {
        &fonts.bold
    };
    font.glyph_id(ch).0 != 0
}

pub fn measure_str(font: &FontRef, text: &str, size: f32) -> f32 {
    let sf = font.as_scaled(PxScale::from(size));
    let mut w = 0.0f32;
    let mut prev = None;
    for ch in text.chars() {
        let gid = sf.glyph_id(ch);
        if let Some(p) = prev { w += sf.kern(p, gid); }
        w += sf.h_advance(gid);
        prev = Some(gid);
    }
    w
}

// Titles can include characters outside the Blackletter alphabet. Always
// measure with the same fallback face that will supply the glyph.
fn face_for<'a>(fonts: &'a FontPack, base: &'a FontRef, ch: char) -> &'a FontRef<'a> {
    if is_symbol_char(ch) {
        &fonts.symbols
    } else if base.glyph_id(ch).0 != 0 {
        base
    } else if fonts.bold.glyph_id(ch).0 != 0 {
        &fonts.bold
    } else {
        &fonts.symbols
    }
}

pub fn measure_str_with_symbols(fonts: &FontPack, base: &FontRef, text: &str, size: f32) -> f32 {
    let mut total = 0.0;
    for ch in text.chars() {
        let f = face_for(fonts, base, ch);
        let sz = if is_symbol_char(ch) { size * 0.82 } else { size };
        total += measure_str(f, &ch.to_string(), sz);
    }
    total
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_with_symbols(
    rgba: &mut [u8],
    fonts: &FontPack,
    base: &FontRef,
    text: &str,
    x: f32,
    y_baseline: f32,
    size: f32,
    col: [u8; 3],
    symbol_col: Option<[u8; 3]>,
) {
    let mut pen_x = x;
    for ch in text.chars() {
        let s = ch.to_string();
        let f = face_for(fonts, base, ch);
        let (sz, c) = if is_symbol_char(ch) {
            (size * 0.82, symbol_col.unwrap_or(col))
        } else {
            (size, col)
        };
        draw_text_alpha(rgba, f, &s, pen_x, y_baseline, sz, c);
        pen_x += measure_str(f, &s, sz);
    }
}

pub fn draw_text_alpha(
    rgba: &mut [u8],
    font: &FontRef,
    text: &str,
    x: f32,
    y_baseline: f32,
    size: f32,
    col: [u8; 3],
) {
    let sf = font.as_scaled(PxScale::from(size));
    let mut pen_x = x;
    let mut prev = None;
    for ch in text.chars() {
        let gid = sf.glyph_id(ch);
        if let Some(p) = prev { pen_x += sf.kern(p, gid); }
        let glyph = gid.with_scale_and_position(PxScale::from(size), ab_glyph::point(pen_x, y_baseline));
        if let Some(og) = font.outline_glyph(glyph) {
            let bb = og.px_bounds();
            og.draw(|gx, gy, cov| {
                let px = bb.min.x as i32 + gx as i32;
                let py = bb.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= W as i32 || py >= (rgba.len() / (4 * W)) as i32 { return; }
                let a = cov.clamp(0.0, 1.0);
                if a <= 0.004 { return; }
                let idx = ((py as usize) * W + (px as usize)) * 4;
                if rgba[idx + 3] <= 2 { return; }
                for c in 0..3 {
                    let v = rgba[idx + c] as f32 * (1.0 - a) + col[c] as f32 * a;
                    rgba[idx + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            });
        }
        pen_x += sf.h_advance(gid);
        prev = Some(gid);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_outlined_text(
    rgba: &mut [u8],
    font: &FontRef,
    text: &str,
    x: f32,
    y_baseline: f32,
    size: f32,
    fill: [u8; 3],
    stroke: [u8; 3],
    radius: i32,
) {
    for oy in -radius..=radius {
        for ox in -radius..=radius {
            if ox * ox + oy * oy <= radius * radius + 1 {
                draw_text_alpha(rgba, font, text, x + ox as f32, y_baseline + oy as f32, size, stroke);
            }
        }
    }
    draw_text_alpha(rgba, font, text, x, y_baseline, size, fill);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_outlined_centered(
    rgba: &mut [u8],
    font: &FontRef,
    text: &str,
    cx: f32,
    cy: f32,
    size: f32,
    fill: [u8; 3],
    stroke: [u8; 3],
    radius: i32,
) {
    let tw = measure_str(font, text, size);
    let sf = font.as_scaled(PxScale::from(size));
    let base_y = cy + sf.ascent() * 0.36;
    let x0 = cx - tw * 0.5;
    for oy in -radius..=radius {
        for ox in -radius..=radius {
            if ox * ox + oy * oy <= radius * radius + 1 {
                draw_text_alpha(rgba, font, text, x0 + ox as f32, base_y + oy as f32, size, stroke);
            }
        }
    }
    draw_text_alpha(rgba, font, text, x0, base_y, size, fill);
}

pub struct RichTextLayout {
    pub lines: Vec<String>,
    pub font_size: f32,
    pub overflow: bool,
}

/// Adaptive rich-text engine: automatically picks the largest crisp PT Serif size (42 -> 38 -> 34px)
/// that fits cleanly within `(max_w, max_h)` — making 2-line ideas 1.25x larger & crisp at 210px!
#[allow(clippy::too_many_arguments)]
pub fn draw_rich_text_adaptive(
    rgba: &mut [u8],
    fonts: &FontPack,
    runs: &[RichRun],
    cx: f32,
    cy: f32,
    max_w: f32,
    max_h: f32,
    candidate_sizes: &[f32],
    dark_bg: bool,
    pal: &PaletteFile,
    card_color: &str,
) -> RichTextLayout {
    draw_rich_text_bounded(
        rgba,
        fonts,
        runs,
        cx,
        cy,
        max_w,
        max_h,
        None,
        candidate_sizes,
        dark_bg,
        pal,
        card_color,
    )
}

/// Adaptive rich-text engine with an optional strict `max_lines` cap (used by 3×3 Grid cards
/// to enforce `≤ 3`-line PT Serif layout with zero overflow or clipping).
#[allow(clippy::too_many_arguments)]
pub fn draw_rich_text_bounded(
    rgba: &mut [u8],
    fonts: &FontPack,
    runs: &[RichRun],
    cx: f32,
    cy: f32,
    max_w: f32,
    max_h: f32,
    max_lines: Option<usize>,
    candidate_sizes: &[f32],
    dark_bg: bool,
    pal: &PaletteFile,
    card_color: &str,
) -> RichTextLayout {
    struct Tok { text: String, style: String, color: String, w: f32 }

    let wrap_at = |size: f32| -> (Vec<Vec<Tok>>, f32, f32) {
        let font_for = |st: &str| -> &FontRef {
            if st == "bold" || st == "aura" || st == "power" || st == "legendary" || st == "grafted_bold" { &fonts.bold } else { &fonts.regular }
        };
        let measure_tok = |txt: &str, st: &str| -> f32 {
            let mut total = 0.0;
            let base_f = font_for(st);
            for ch in txt.chars() {
                let (f, sz) = if is_symbol_char(ch) {
                    (&fonts.symbols, size * 0.78)
                } else {
                    (base_f, size)
                };
                total += measure_str(f, &ch.to_string(), sz);
            }
            total
        };
        let mut toks = Vec::new();
        for r in runs {
            let col = r.color.clone().unwrap_or_else(|| card_color.to_string());
            for (li, seg) in r.t.split('\n').enumerate() {
                if li > 0 {
                    toks.push(Tok { text: "\n".to_string(), style: "plain".to_string(), color: col.clone(), w: 0.0 });
                }
                let parts: Vec<&str> = seg.split(' ').collect();
                for (i, p) in parts.iter().enumerate() {
                    if !p.is_empty() {
                        toks.push(Tok { text: (*p).to_string(), style: r.style.clone(), color: col.clone(), w: measure_tok(p, &r.style) });
                    }
                    if i + 1 < parts.len() {
                        toks.push(Tok { text: " ".to_string(), style: "plain".to_string(), color: col.clone(), w: measure_str(&fonts.regular, " ", size) });
                    }
                }
            }
        }
        let mut lines: Vec<Vec<Tok>> = Vec::new();
        let mut cur: Vec<Tok> = Vec::new();
        let mut cur_w = 0.0f32;
        for t in toks {
            if t.text == "\n" {
                while cur.last().map(|x| x.text == " ").unwrap_or(false) { cur.pop(); }
                lines.push(cur);
                cur = Vec::new();
                cur_w = 0.0;
                continue;
            }
            let is_sp = t.text == " ";
            if !cur.is_empty() && cur_w + t.w > max_w && !is_sp {
                while cur.last().map(|x| x.text == " ").unwrap_or(false) { cur.pop(); }
                lines.push(cur);
                cur = Vec::new();
                cur_w = 0.0;
            }
            if cur.is_empty() && is_sp { continue; }
            cur_w += t.w;
            cur.push(t);
        }
        if !cur.is_empty() { lines.push(cur); }
        let line_h = size * if size <= 30.0 { 1.15 } else { 1.22 };
        let total_h = (lines.len() as f32) * line_h;
        let widest = lines.iter().map(|ln| ln.iter().map(|t| t.w).sum::<f32>()).fold(0.0f32, f32::max);
        (lines, total_h, widest)
    };

    // Pick largest size that fits comfortably inside max_w x max_h!
    let mut chosen_sz = *candidate_sizes.last().unwrap_or(&34.0);
    let mut chosen_lines = Vec::new();
    let mut overflow = true;
    for &sz in candidate_sizes {
        let (lns, th, mw) = wrap_at(sz);
        chosen_sz = sz;
        chosen_lines = lns;
        let lines_ok = max_lines.is_none_or(|cap| chosen_lines.len() <= cap);
        if lines_ok && th <= max_h && mw <= max_w + 1.0 {
            overflow = false;
            break;
        }
    }

    // Balance ragged lines: if any multi-line block (including the first paragraph of a grafted
    // card before `\n`) leaves a single orphan word alone on its line (e.g. "me."), gently narrow
    // wrap width in 14px steps down to 70% and keep the first balanced wrap with the exact same
    // line count and ZERO single-word lines!
    let has_orphan_line = |lns: &[Vec<Tok>]| -> bool {
        lns.len() > 1
            && lns
                .iter()
                .any(|ln| ln.iter().filter(|t| !t.text.trim().is_empty()).count() == 1)
    };
    if has_orphan_line(&chosen_lines) {
        let target_line_count = chosen_lines.len();
        let mut try_w = max_w - 14.0;
        let min_w = max_w * 0.70;
        while try_w >= min_w {
            let mut toks = Vec::new();
            let measure_tok = |text: &str, style: &str| -> f32 {
                let base_f = if style == "bold"
                    || style == "aura"
                    || style == "power"
                    || style == "legendary"
                    || style == "grafted_bold"
                {
                    &fonts.bold
                } else {
                    &fonts.regular
                };
                let mut total = 0.0f32;
                for ch in text.chars() {
                    let (f, sz) = if is_symbol_char(ch) {
                        (&fonts.symbols, chosen_sz * 0.78)
                    } else {
                        (base_f, chosen_sz)
                    };
                    total += measure_str(f, &ch.to_string(), sz);
                }
                total
            };
            for r in runs {
                let col = r.color.clone().unwrap_or_else(|| card_color.to_string());
                for (li, seg) in r.t.split('\n').enumerate() {
                    if li > 0 {
                        toks.push(Tok {
                            text: "\n".to_string(),
                            style: "plain".to_string(),
                            color: col.clone(),
                            w: 0.0,
                        });
                    }
                    let parts: Vec<&str> = seg.split(' ').collect();
                    for (i, p) in parts.iter().enumerate() {
                        if !p.is_empty() {
                            toks.push(Tok {
                                text: (*p).to_string(),
                                style: r.style.clone(),
                                color: col.clone(),
                                w: measure_tok(p, &r.style),
                            });
                        }
                        if i + 1 < parts.len() {
                            toks.push(Tok {
                                text: " ".to_string(),
                                style: "plain".to_string(),
                                color: col.clone(),
                                w: measure_str(&fonts.regular, " ", chosen_sz),
                            });
                        }
                    }
                }
            }
            let mut lines: Vec<Vec<Tok>> = Vec::new();
            let mut cur: Vec<Tok> = Vec::new();
            let mut cur_w = 0.0f32;
            for t in toks {
                if t.text == "\n" {
                    while cur.last().map(|x| x.text == " ").unwrap_or(false) {
                        cur.pop();
                    }
                    lines.push(cur);
                    cur = Vec::new();
                    cur_w = 0.0;
                    continue;
                }
                let is_sp = t.text == " ";
                if !cur.is_empty() && cur_w + t.w > try_w && !is_sp {
                    while cur.last().map(|x| x.text == " ").unwrap_or(false) {
                        cur.pop();
                    }
                    lines.push(cur);
                    cur = Vec::new();
                    cur_w = 0.0;
                }
                if cur.is_empty() && is_sp {
                    continue;
                }
                cur_w += t.w;
                cur.push(t);
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
            if lines.len() == target_line_count && !has_orphan_line(&lines) {
                chosen_lines = lines;
                break;
            }
            try_w -= 14.0;
        }
    }

    let line_h = chosen_sz * if chosen_sz <= 30.0 { 1.15 } else { 1.22 };
    let y_start = cy - ((chosen_lines.len().saturating_sub(1)) as f32 * line_h) * 0.5;
    let sf = fonts.regular.as_scaled(PxScale::from(chosen_sz));
    let mut line_strings = Vec::with_capacity(chosen_lines.len());

    let mut prev_was_grafted = false;
    for (li, ln) in chosen_lines.iter().enumerate() {
        let line_is_grafted = ln.iter().any(|t| t.style == "grafted" || t.style == "grafted_bold");
        if li > 0 && line_is_grafted && !prev_was_grafted && !dark_bg {
            // Subtle archival hairline separating Host A's intact sentence from Graft B's tinted sentence
            let rule_y = (y_start + (li as f32 - 0.5) * line_h).round().clamp(0.0, (H - 1) as f32) as usize;
            let rx0 = (cx - 160.0).max(0.0) as usize;
            let rx1 = (cx + 160.0).min(W as f32) as usize;
            for px in rx0..rx1 {
                let u = ((px - rx0) as f32 / (rx1 - rx0).max(1) as f32) * std::f32::consts::PI;
                let a = u.sin() * 0.42;
                let o = (rule_y * W + px) * 4;
                if rgba[o + 3] > 2 {
                    rgba[o]     = (rgba[o] as f32 * (1.0 - a) + 96.0 * a).round() as u8;
                    rgba[o + 1] = (rgba[o + 1] as f32 * (1.0 - a) + 86.0 * a).round() as u8;
                    rgba[o + 2] = (rgba[o + 2] as f32 * (1.0 - a) + 126.0 * a).round() as u8;
                }
            }
        }
        prev_was_grafted = line_is_grafted;

        let total_w: f32 = ln.iter().map(|t| t.w).sum();
        let mut x = cx - total_w * 0.5;
        let base_y = y_start + (li as f32) * line_h + sf.ascent() * 0.34;
        let mut s_line = String::new();
        for t in ln {
            s_line.push_str(&t.text);
            let rgb_f = match t.style.as_str() {
                "damage" => hex_rgb(if dark_bg { &pal.common.damage_dark } else { &pal.common.damage_light }),
                "power"  => hex_rgb(if dark_bg { &pal.common.power_dark } else { &pal.common.power_light }),
                "legendary" => if dark_bg { [252.0, 212.0, 122.0] } else { [143.0, 106.0, 32.0] },
                "copied" => if dark_bg { [145.0, 175.0, 238.0] } else { [51.0, 64.0, 158.0] },
                "grafted" | "grafted_bold" => {
                    let indigo = if dark_bg { [145.0, 175.0, 238.0] } else { [46.0, 58.0, 146.0] };
                    if let Some(cp) = pal.resolve_color(&t.color) {
                        let base = hex_rgb(if dark_bg { &cp.aura_text_accent } else { &cp.text_accent });
                        // Blend B's faction parchment accent with subtle archival indigo for unmistakable graft identity
                        [
                            base[0] * 0.72 + indigo[0] * 0.28,
                            base[1] * 0.72 + indigo[1] * 0.28,
                            base[2] * 0.72 + indigo[2] * 0.28,
                        ]
                    } else {
                        indigo
                    }
                }
                "aura"   => {
                    let cp = pal
                        .resolve_color(&t.color)
                        .unwrap_or_else(|| panic!("unknown aura text color '{}'", t.color));
                    hex_rgb(if dark_bg { &cp.aura_text_accent } else { &cp.text_accent })
                }
                _ => hex_rgb(if dark_bg { &pal.common.aura_text_cream } else { &pal.common.paper_ink }),
            };
            let rgb = [rgb_f[0] as u8, rgb_f[1] as u8, rgb_f[2] as u8];
            let base_f = if t.style == "bold" || t.style == "aura" || t.style == "power" || t.style == "legendary" || t.style == "grafted_bold" { &fonts.bold } else { &fonts.regular };
            // Subtle warm gilded parchment highlight behind Legendary bumped numbers/patches
            if t.style == "legendary" && !dark_bg && !t.text.trim().is_empty() {
                let bx0 = (x - 4.0).floor().max(0.0) as usize;
                let bx1 = (x + t.w + 4.0).ceil().min(W as f32) as usize;
                let by0 = (base_y - sf.ascent() * 0.92).floor().max(0.0) as usize;
                let by1 = (base_y + sf.descent().abs() * 0.55 + 3.0).ceil().min(H as f32) as usize;
                for py in by0..by1 {
                    let is_underline = py + 2 >= by1;
                    for px in bx0..bx1 {
                        let o = (py * W + px) * 4;
                        if rgba[o + 3] <= 2 { continue; }
                        let (tr, tg, tb, a) = if is_underline {
                            (184.0f32, 140.0, 52.0, 0.72)
                        } else {
                            (246.0f32, 232.0, 194.0, 0.62)
                        };
                        rgba[o]     = (rgba[o] as f32 * (1.0 - a) + tr * a).round().clamp(0.0, 255.0) as u8;
                        rgba[o + 1] = (rgba[o + 1] as f32 * (1.0 - a) + tg * a).round().clamp(0.0, 255.0) as u8;
                        rgba[o + 2] = (rgba[o + 2] as f32 * (1.0 - a) + tb * a).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            let mut cx_ch = x;
            for ch in t.text.chars() {
                let s = ch.to_string();
                let (f, sz) = if is_symbol_char(ch) {
                    (&fonts.symbols, chosen_sz * 0.78)
                } else {
                    (base_f, chosen_sz)
                };
                draw_text_alpha(rgba, f, &s, cx_ch, base_y, sz, rgb);
                cx_ch += measure_str(f, &s, sz);
            }
            x += t.w;
        }
        line_strings.push(s_line);
    }

    RichTextLayout { lines: line_strings, font_size: chosen_sz, overflow }
}

/// Renders a crisp, slightly tilted archival 1-word Print Mark stamp seal
/// (`FRUGAL`, `LEECH`, `STURDY`, `VOLATILE`, `HONED`) on warm parchment stock with a
/// double crimson-sepia border and subtle drop shadow, matching View 4 `.seal`.
pub fn draw_rotated_stamp_seal(
    rgba: &mut [u8],
    fonts: &FontPack,
    label: &str,
    cx: f32,
    cy: f32,
    angle_deg: f32,
) {
    let text = label.trim().to_uppercase();
    if text.is_empty() {
        return;
    }
    // 2x supersampled stamp canvas for razor-sharp rotated edges & serif typography.
    let ss = 2.0f32;
    let font_sz = 33.0f32 * ss;
    let tracking = 2.6f32 * ss;
    let sf = fonts.bold.as_scaled(PxScale::from(font_sz));
    let sf_sym = fonts.symbols.as_scaled(PxScale::from(font_sz * 0.84));
    let mut text_w = 0.0f32;
    let chars: Vec<char> = text.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        let adv = if is_symbol_char(ch) {
            sf_sym.h_advance(sf_sym.glyph_id(ch))
        } else {
            sf.h_advance(sf.glyph_id(ch))
        };
        text_w += adv;
        if idx + 1 < chars.len() {
            text_w += tracking;
        }
    }
    let pad_x = 18.0f32 * ss;
    let pad_y = 10.0f32 * ss;
    let cap_h = (sf.ascent() * 0.74).max(20.0 * ss);
    let sw = (text_w + pad_x * 2.0).ceil() as usize;
    let sh = (cap_h + pad_y * 2.0).ceil() as usize;
    let mut stamp = vec![0u8; sw * sh * 4];

    // Archival parchment fill `#ece4d1` + double crimson-sepia ink border `#6e2a1e`
    let bg = [236u8, 228, 209];
    let ink = [110u8, 42, 30];
    let ink_inner = [122u8, 52, 38];
    let hw = sw as f32 * 0.5;
    let hh = sh as f32 * 0.5;
    let corner_r = 6.0 * ss;
    for py in 0..sh {
        let ly = py as f32 + 0.5 - hh;
        for px in 0..sw {
            let lx = px as f32 + 0.5 - hw;
            let qx = lx.abs() - (hw - corner_r);
            let qy = ly.abs() - (hh - corner_r);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner_r;
            if d > 0.75 {
                continue;
            }
            let a = (0.5 - d).clamp(0.0, 1.0);
            let col = if d >= -2.4 * ss {
                ink
            } else if d >= -4.6 * ss {
                bg
            } else if d >= -6.2 * ss {
                ink_inner
            } else {
                bg
            };
            let o = (py * sw + px) * 4;
            stamp[o] = col[0];
            stamp[o + 1] = col[1];
            stamp[o + 2] = col[2];
            stamp[o + 3] = (a * 255.0).round() as u8;
        }
    }

    // Rasterize bold PT Serif uppercase letters (routing symbols through DejaVuSans-Bold) onto stamp buffer
    let mut pen_x = (sw as f32 - text_w) * 0.5;
    let base_y = hh + cap_h * 0.48;
    for (idx, &ch) in chars.iter().enumerate() {
        let (font_ref, f_sz, adv) = if is_symbol_char(ch) {
            let gid = sf_sym.glyph_id(ch);
            (&fonts.symbols, font_sz * 0.84, sf_sym.h_advance(gid))
        } else {
            let gid = sf.glyph_id(ch);
            (&fonts.bold, font_sz, sf.h_advance(gid))
        };
        let gid = font_ref.glyph_id(ch);
        let glyph = gid.with_scale_and_position(PxScale::from(f_sz), ab_glyph::point(pen_x, base_y));
        if let Some(og) = font_ref.outline_glyph(glyph) {
            let bb = og.px_bounds();
            og.draw(|gx, gy, cov| {
                let px = bb.min.x as i32 + gx as i32;
                let py = bb.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= sw as i32 || py >= sh as i32 {
                    return;
                }
                let a = cov.clamp(0.0, 1.0);
                if a <= 0.004 {
                    return;
                }
                let o = ((py as usize) * sw + (px as usize)) * 4;
                if stamp[o + 3] == 0 {
                    return;
                }
                for c in 0..3 {
                    let v = stamp[o + c] as f32 * (1.0 - a) + ink[c] as f32 * a;
                    stamp[o + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            });
        }
        pen_x += adv;
        if idx + 1 < chars.len() {
            pen_x += tracking;
        }
    }

    // Composite rotated stamp onto card `rgba` with soft drop shadow & bilinear sampling
    let rad = angle_deg.to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let half_w_card = hw / ss;
    let half_h_card = hh / ss;
    let bound = half_w_card.hypot(half_h_card) + 12.0;
    let x0 = (cx - bound).floor().max(0.0) as usize;
    let x1 = (cx + bound).ceil().min(W as f32) as usize;
    let y0 = (cy - bound).floor().max(0.0) as usize;
    let y1 = (cy + bound).ceil().min(H as f32) as usize;

    let sample_stamp = |sx: f32, sy: f32| -> [f32; 4] {
        if sx < -0.5 || sy < -0.5 || sx > sw as f32 - 0.5 || sy > sh as f32 - 0.5 {
            return [0.0; 4];
        }
        let fx = sx.clamp(0.0, (sw - 1) as f32);
        let fy = sy.clamp(0.0, (sh - 1) as f32);
        let ix0 = fx.floor() as usize;
        let iy0 = fy.floor() as usize;
        let ix1 = (ix0 + 1).min(sw - 1);
        let iy1 = (iy0 + 1).min(sh - 1);
        let tx = fx - ix0 as f32;
        let ty = fy - iy0 as f32;
        let mut out = [0.0f32; 4];
        let weights = [
            ((1.0 - tx) * (1.0 - ty), (iy0 * sw + ix0) * 4),
            (tx * (1.0 - ty), (iy0 * sw + ix1) * 4),
            ((1.0 - tx) * ty, (iy1 * sw + ix0) * 4),
            (tx * ty, (iy1 * sw + ix1) * 4),
        ];
        for (w, o) in weights {
            let a = stamp[o + 3] as f32 / 255.0;
            out[0] += stamp[o] as f32 * a * w;
            out[1] += stamp[o + 1] as f32 * a * w;
            out[2] += stamp[o + 2] as f32 * a * w;
            out[3] += a * w;
        }
        if out[3] > 1e-4 {
            out[0] /= out[3];
            out[1] /= out[3];
            out[2] /= out[3];
        }
        out
    };

    for py in y0..y1 {
        for px in x0..x1 {
            let dst_o = (py * W + px) * 4;
            if rgba[dst_o + 3] <= 2 {
                continue;
            }
            // Drop shadow offset (0, +3.5px)
            let sdx = px as f32 + 0.5 - cx;
            let sdy = py as f32 + 0.5 - (cy + 3.5);
            let sh_rx = sdx * cos_a + sdy * sin_a;
            let sh_ry = -sdx * sin_a + sdy * cos_a;
            let sh_d = (sh_rx.abs() - half_w_card)
                .max(sh_ry.abs() - half_h_card);
            if sh_d < 6.0 {
                let sa = ((1.0 - (sh_d + 1.0).max(0.0) / 7.0).clamp(0.0, 1.0)) * 0.42;
                for c in 0..3 {
                    rgba[dst_o + c] = (rgba[dst_o + c] as f32 * (1.0 - sa)).round().clamp(0.0, 255.0) as u8;
                }
            }

            // Stamp foreground
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let rx = dx * cos_a + dy * sin_a;
            let ry = -dx * sin_a + dy * cos_a;
            let sx = rx * ss + hw - 0.5;
            let sy = ry * ss + hh - 0.5;
            let s = sample_stamp(sx, sy);
            if s[3] > 0.004 {
                let a = s[3].clamp(0.0, 1.0);
                for c in 0..3 {
                    let v = rgba[dst_o + c] as f32 * (1.0 - a) + s[c] * a;
                    rgba[dst_o + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

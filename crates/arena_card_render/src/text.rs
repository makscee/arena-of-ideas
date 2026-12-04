use crate::badges::{H, W};
use crate::portrait::hex_rgb;
use crate::schema::{PaletteFile, RichRun};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

pub struct FontPack<'a> {
    pub bold: FontRef<'a>,
    pub regular: FontRef<'a>,
    pub symbols: FontRef<'a>,
}

impl<'a> FontPack<'a> {
    pub fn from_bytes(bold: &'a [u8], regular: &'a [u8], symbols: &'a [u8]) -> Result<Self, String> {
        Ok(Self {
            bold: FontRef::try_from_slice(bold).map_err(|e| format!("bold font: {e}"))?,
            regular: FontRef::try_from_slice(regular).map_err(|e| format!("regular font: {e}"))?,
            symbols: FontRef::try_from_slice(symbols).map_err(|e| format!("symbols font: {e}"))?,
        })
    }
}

pub fn is_symbol_char(ch: char) -> bool {
    matches!(ch, '◈' | '✦' | '★' | '↳' | '▲')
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

pub fn measure_str_with_symbols(fonts: &FontPack, base: &FontRef, text: &str, size: f32) -> f32 {
    let mut total = 0.0;
    for ch in text.chars() {
        let (f, sz) = if is_symbol_char(ch) {
            (&fonts.symbols, size * 0.82)
        } else {
            (base, size)
        };
        total += measure_str(f, &ch.to_string(), sz);
    }
    total
}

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
        let (f, sz, c) = if is_symbol_char(ch) {
            (&fonts.symbols, size * 0.82, symbol_col.unwrap_or(col))
        } else {
            (base, size, col)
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
                if px < 0 || py < 0 || px >= W as i32 || py >= H as i32 { return; }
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
    struct Tok { text: String, style: String, color: String, w: f32 }

    let wrap_at = |size: f32| -> (Vec<Vec<Tok>>, f32, f32) {
        let font_for = |st: &str| -> &FontRef {
            if st == "bold" || st == "aura" || st == "power" { &fonts.bold } else { &fonts.regular }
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
        let line_h = size * 1.24;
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
        if th <= max_h && mw <= max_w + 1.0 {
            overflow = false;
            break;
        }
    }

    let line_h = chosen_sz * 1.24;
    let y_start = cy - ((chosen_lines.len().saturating_sub(1)) as f32 * line_h) * 0.5;
    let sf = fonts.regular.as_scaled(PxScale::from(chosen_sz));
    let mut line_strings = Vec::with_capacity(chosen_lines.len());

    for (li, ln) in chosen_lines.iter().enumerate() {
        let total_w: f32 = ln.iter().map(|t| t.w).sum();
        let mut x = cx - total_w * 0.5;
        let base_y = y_start + (li as f32) * line_h + sf.ascent() * 0.34;
        let mut s_line = String::new();
        for t in ln {
            s_line.push_str(&t.text);
            let rgb_f = match t.style.as_str() {
                "damage" => hex_rgb(if dark_bg { &pal.common.damage_dark } else { &pal.common.damage_light }),
                "power"  => hex_rgb(if dark_bg { &pal.common.power_dark } else { &pal.common.power_light }),
                "copied" => if dark_bg { [145.0, 175.0, 238.0] } else { [51.0, 64.0, 158.0] },
                "aura"   => {
                    let cp = &pal.colors[&t.color];
                    hex_rgb(if dark_bg { &cp.aura_text_accent } else { &cp.text_accent })
                }
                _ => hex_rgb(if dark_bg { &pal.common.aura_text_cream } else { &pal.common.paper_ink }),
            };
            let rgb = [rgb_f[0] as u8, rgb_f[1] as u8, rgb_f[2] as u8];
            let base_f = if t.style == "bold" || t.style == "aura" || t.style == "power" { &fonts.bold } else { &fonts.regular };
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

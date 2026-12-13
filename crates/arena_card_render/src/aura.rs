use crate::badges::{
    apply_structural_clip, mix3, scale3, sd_box, sd_chamfer_box, sd_octagon, RgbCommon, RgbPal, UNIT_H as H, W,
};
use crate::frame::{compute_card_metrics, CardRenderOutput};
use crate::portrait::{bayer, hash21_u32, hex_rgb, render_portrait_3d};
use crate::portrait_v2::render_portrait_v2_full;
use crate::recipe::PortraitRecipe;
use crate::schema::{AuraCardSpec, PaletteFile, PortraitScene};
use crate::text::{draw_outlined_centered, draw_outlined_text, draw_rich_text_adaptive, draw_text_alpha, measure_str, FontPack};
use ab_glyph::{Font, PxScale, ScaleFont};

const AURA_PORTRAIT_X0: usize = 80;
const AURA_PORTRAIT_Y0: usize = 78;
const AURA_PORTRAIT_W: usize = 480;
const AURA_PORTRAIT_H: usize = 348;

pub struct CachedAuraChrome {
    pub base_rgba: Vec<u8>,
    pub d_port: Vec<f32>,
    pub lines: Vec<String>,
    pub body_font_size: f32,
    pub text_overflow: bool,
    pub seed: f32,
}

pub fn bake_aura_chrome_cached(
    aura: &AuraCardSpec,
    pal: &PaletteFile,
    fonts: &FontPack,
    seed: f32,
) -> CachedAuraChrome {
    let cid = aura.color.as_str();
    let s = seed + aura.seed_offset;
    let su = (s * 100.0) as u32;
    let cp = pal
        .resolve_color(cid)
        .unwrap_or_else(|| panic!("unknown aura color '{cid}'"));
    let p = RgbPal::from(cp);
    let cm = RgbCommon::from(&pal.common);

    let mut img = vec![[0.0f32; 3]; W * H];
    let mut d_port = vec![0.0f32; W * H];

    for y in 0..H {
        let fy = y as f32;
        for x in 0..W {
            let fx = x as f32;
            let idx = y * W + x;
            // Crisp 2x2 pixel-art dot matrix matching Hollow/Spore & Unit chrome!
            let bv = bayer(x / 2, y / 2);
            let chk = (((x / 2) + (y / 2)) & 1) == 0;
            let lit = (fx - 320.0) + (fy - 448.0) < 0.0;

            let d_outer = sd_chamfer_box(fx - 320.0, fy - 448.0, 286.0, 412.0, 34.0);
            let d_mid = sd_chamfer_box(fx - 320.0, fy - 448.0, 275.0, 401.0, 29.0);
            let d_inner = sd_chamfer_box(fx - 320.0, fy - 448.0, 267.0, 393.0, 25.0);

            let mut col = scale3(p.margin, 0.85);
            if d_outer < 0.0 { col = p.aura_body; }

            if d_inner < 0.0 && y > 64 && y < 480 && ((x % 28) == 0 || (y % 28) == 0) {
                col = mix3(p.aura_body, p.mid, 0.24);
            }

            // Bottom title band backing (y = 720..841) so downward-peeking Aura cards read cleanly
            // beneath stacked lane units (unit headers peek UP, aura footers peek DOWN).
            if d_inner < 0.0 && y >= 720 {
                if y <= 723 {
                    col = if y == 721 { p.trim_hi } else { cm.black };
                } else {
                    col = if (y % 4) == 0 {
                        mix3(p.aura_body, p.mid, 0.22)
                    } else {
                        mix3(p.aura_body, [10.0, 9.0, 12.0], 0.35)
                    };
                }
            }

            if d_outer < 0.0 && d_mid > 0.0 {
                col = if bv < 0.44 { p.trim_hi } else { scale3(p.aura_rail, 0.78) };
                if d_outer.abs() < 1.5 { col = if lit { p.trim_hi } else { scale3(p.mid, 0.72) }; }
            } else if d_mid <= 0.0 && d_mid > -3.5 {
                col = cm.black;
            } else if d_mid <= -3.5 && d_inner > 0.0 {
                col = if chk { scale3(p.aura_rail, 0.72) } else { scale3(p.mid, 0.56) };
                if d_inner.abs() < 1.3 { col = if lit { p.mid } else { p.trim_hi }; }
            }

            let bh = hash21_u32((x / 6) as u32, (y / 6) as u32, su + 67);
            let in_break = (!(56..=584).contains(&x) && (fy - 420.0).abs() < 54.0)
                || (x > 395 && x < 465 && y < 66);
            if in_break && bh > 0.78 && d_outer < 10.0 { col = scale3(p.margin, 0.85); }
            let in_deb = ((x > 16 && x < 44) || (x > 596 && x < 624)) && (fy - 420.0).abs() < 62.0;
            if in_deb && bh > 0.91 { col = p.trim_hi; }

            // Subtle gilded corner bloom on top-left border rail only
            if cp.frame_style.aura_bloom && d_inner >= 0.0 && x < 220 && y < 220 && d_outer < 14.0 {
                let bloom = (1.0 - (fx + fy) / 270.0).clamp(0.0, 1.0);
                if bloom > 0.10 && bloom * 0.88 > bv { col = p.trim_hi; }
            }

            // Portrait aperture sits cleanly in the top half (y = 78..426, 480x348)
            let (ap_x, ap_y) = (fx - 320.0, fy - 252.0);
            let d_p0 = sd_box(ap_x, ap_y, 240.0, 174.0);
            let sh = hash21_u32((x / 18) as u32, (y / 18) as u32, su + 19);
            let mut dp = if d_p0 < 12.0 && d_p0 > -12.0 && sh > 0.68 {
                d_p0 - 10.0
            } else if d_p0 < 16.0 && d_p0 > -4.0 && sh < 0.24 {
                d_p0 + 8.0
            } else { d_p0 };
            let c_cut = sd_box(ap_x.abs() - 240.0, ap_y.abs() - 174.0, 24.0, 24.0);
            dp = dp.max(-c_cut);
            if (0.0..3.5).contains(&dp) {
                col = cm.black;
                if dp < 1.8 { col = if (ap_x + ap_y) < 0.0 { p.mid } else { p.aura_rail }; }
            } else if dp < 0.0 {
                col = [0.0, 0.0, 0.0];
            }
            d_port[idx] = dp;

            // Rules parchment/slate tablet in middle band (y = 490..706)
            let d_ro = sd_chamfer_box(fx - 320.0, fy - 598.0, 248.0, 108.0, 16.0);
            let d_ri = sd_chamfer_box(fx - 320.0, fy - 598.0, 232.0, 92.0, 11.0);
            if d_ro < 0.0 && d_ri >= 0.0 {
                col = if bv < 0.58 { p.aura_rail } else { scale3(p.mid, 0.68) };
                if d_ro.abs() < 1.8 || d_ri.abs() < 1.8 { col = cm.black; }
                else if d_ro > -3.4 { col = if (fx - 320.0) + (fy - 598.0) < 0.0 { p.trim_hi } else { scale3(p.mid, 0.55) }; }
            } else if d_ri < 0.0 {
                col = if (y % 3) == 0 { mix3(p.aura_body, p.mid, 0.34) } else { [7.0, 6.0, 9.0] };
            }

            // Scope tab bridging portrait and rules (y = 446..492)
            let tab_top = fy - 446.0;
            let tab_bot = 492.0 - fy;
            let tab_hw = 128.0 + ((fy - 446.0) * 0.55).clamp(0.0, 26.0);
            if tab_top >= 0.0 && tab_bot >= 0.0 && (fx - 320.0).abs() <= tab_hw {
                let edge_l = (fx - 320.0 + tab_hw).abs() < 3.0;
                let edge_r = (fx - 320.0 - tab_hw).abs() < 3.0;
                if tab_top < 2.5 || edge_l || edge_r { col = cm.black; }
                else if tab_top < 4.5 { col = p.glow; }
                else if tab_bot < 3.0 { col = scale3(p.mid, 0.55); }
                else { col = if bv < 0.48 { p.trim_hi } else { scale3(p.aura_rail, 0.88) }; }
            }

            // Bottom-right Octagon charge/scope seal centered at (530, 782)
            let d_seal = sd_octagon(fx - 530.0, fy - 782.0, 50.0);
            if d_seal < 3.0 {
                let slit = (fx - 530.0) + (fy - 782.0) < 0.0;
                col = if d_seal >= 0.0 { cm.black }
                else if d_seal >= -2.2 { if slit { p.glow } else { scale3(p.mid, 0.52) } }
                else if d_seal >= -9.0 { if bv < 0.60 { p.aura_rail } else { scale3(p.mid, 0.68) } }
                else if d_seal >= -12.0 { cm.black }
                else if d_seal >= -13.8 { if slit { scale3(p.mid, 0.50) } else { p.trim_hi } }
                else if chk { scale3(p.mid, 0.74) }
                else { scale3(p.aura_body, 0.82) };
            }

            img[idx] = col;
        }
    }

    let mut base_rgba = apply_structural_clip(&img, cm.black);

    // Scope tab label
    let tab_w = measure_str(&fonts.bold, &aura.scope, 23.0);
    let sf_tab = fonts.bold.as_scaled(PxScale::from(23.0));
    draw_text_alpha(&mut base_rgba, &fonts.bold, &aura.scope, 320.0 - tab_w * 0.5, 471.0 + sf_tab.ascent() * 0.34, 23.0, [19, 16, 14]);

    // Rules copy in middle band
    let cy_rules = if aura.subline.is_some() { 582.0 } else { 598.0 };
    let max_h = if aura.subline.is_some() { 132.0 } else { 164.0 };
    let layout = draw_rich_text_adaptive(
        &mut base_rgba, fonts, &aura.idea, 320.0, cy_rules, 424.0, max_h,
        &[36.0, 33.0, 30.0], true, pal, cid,
    );

    if let Some(sub) = &aura.subline {
        let sub_f = mix3(hex_rgb(&cp.aura_rail), hex_rgb(&cp.trim_hi), 0.35);
        let sub_c = [sub_f[0] as u8, sub_f[1] as u8, sub_f[2] as u8];
        let sw = measure_str(&fonts.bold, sub, 19.0);
        draw_text_alpha(&mut base_rgba, &fonts.bold, sub, 320.0 - sw * 0.5, 676.0, 19.0, sub_c);
    }

    // Bottom title bar: Glyph + auto-fitted bold Name on left, Charge/Scope seal on right
    let title_f = hex_rgb(&cp.trim_hi);
    let title_c = [title_f[0] as u8, title_f[1] as u8, title_f[2] as u8];
    let glow_f = hex_rgb(&cp.glow);
    let glow_c = [glow_f[0] as u8, glow_f[1] as u8, glow_f[2] as u8];

    let max_name_w = 344.0;
    let mut name_sz = 44.0;
    for candidate in [44.0, 40.0, 36.0, 32.0] {
        if measure_str(&fonts.bold, &aura.name, candidate) <= max_name_w {
            name_sz = candidate;
            break;
        }
    }
    let sf_t = fonts.bold.as_scaled(PxScale::from(name_sz));
    let ty = 782.0 + sf_t.ascent() * 0.34;
    let glyph_sz = (name_sz * 0.88).clamp(32.0, 40.0);
    draw_outlined_text(&mut base_rgba, &fonts.symbols, &aura.glyph, 72.0, ty, glyph_sz, glow_c, [10, 9, 12], 2);
    let gw = measure_str(&fonts.symbols, &format!("{} ", aura.glyph), glyph_sz);
    draw_outlined_text(&mut base_rgba, &fonts.bold, &aura.name, 72.0 + gw, ty, name_sz, title_c, [10, 9, 12], 2);

    if aura.badge == "✦" {
        draw_outlined_centered(&mut base_rgba, &fonts.symbols, "✦", 530.0, 783.0, 48.0, glow_c, [10, 9, 12], 3);
    } else {
        draw_outlined_centered(&mut base_rgba, &fonts.bold, &aura.badge, 530.0, 783.0, 40.0, glow_c, [10, 9, 12], 3);
    }

    CachedAuraChrome {
        base_rgba, d_port, lines: layout.lines, body_font_size: layout.font_size,
        text_overflow: layout.overflow, seed: s,
    }
}

pub fn composite_aura_portrait(
    cached: &CachedAuraChrome,
    aura: &AuraCardSpec,
    scene: &PortraitScene,
    pal: &PaletteFile,
    tilt: [f32; 2],
    hover_energy: f32,
) -> CardRenderOutput {
    let cp = pal
        .resolve_color(aura.color.as_str())
        .unwrap_or_else(|| panic!("unknown aura color '{}'", aura.color));
    let (ax0, ay0, pw, ph) = (AURA_PORTRAIT_X0, AURA_PORTRAIT_Y0, AURA_PORTRAIT_W, AURA_PORTRAIT_H);
    let pres = render_portrait_3d(scene, pw, ph, cp, None, |_, _| 0, cached.seed, tilt, hover_energy);

    let mut rgba = cached.base_rgba.clone();
    for py in 0..ph {
        for px in 0..pw {
            let idx = (ay0 + py) * W + (ax0 + px);
            if cached.d_port[idx] < 0.0 {
                let c = pres.rgb[py * pw + px];
                let o = idx * 4;
                rgba[o]     = c[0].round().clamp(0.0, 255.0) as u8;
                rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    let (high_sv_pct, aperture_med) = compute_card_metrics(&rgba);
    CardRenderOutput {
        rgba,
        lines: cached.lines.clone(),
        body_font_size: cached.body_font_size,
        text_overflow: cached.text_overflow,
        pre_clip_leaks: pres.pre_clip_leaks,
        high_sv_pct,
        aperture_med,
        readability: pres.readability,
    }
}

pub fn render_aura_card(
    aura: &AuraCardSpec,
    scene: &PortraitScene,
    pal: &PaletteFile,
    fonts: &FontPack,
    seed: f32,
    tilt: [f32; 2],
    hover_energy: f32,
) -> CardRenderOutput {
    let cached = bake_aura_chrome_cached(aura, pal, fonts, seed);
    composite_aura_portrait(&cached, aura, scene, pal, tilt, hover_energy)
}

/// Fast cached composite for Aura cards using the 6-Stage PortraitRecipe engine!
pub fn composite_aura_recipe(
    cached: &CachedAuraChrome,
    aura: &AuraCardSpec,
    recipe: &PortraitRecipe,
    pal: &PaletteFile,
    tilt: [f32; 2],
    time_s: f32,
) -> Result<Vec<u8>, String> {
    let cid = aura.color.as_str();
    let cp = pal
        .resolve_color(cid)
        .ok_or_else(|| format!("unknown aura color '{cid}'"))?;
    let (ax0, ay0, pw, ph) = (AURA_PORTRAIT_X0, AURA_PORTRAIT_Y0, AURA_PORTRAIT_W, AURA_PORTRAIT_H);
    let rgb = render_portrait_v2_full(recipe, pw, ph, cp, None, 0, tilt, time_s, 6);

    let mut rgba = cached.base_rgba.clone();
    for py in 0..ph {
        for px in 0..pw {
            let idx = (ay0 + py) * W + (ax0 + px);
            if cached.d_port[idx] < 0.0 {
                let c = rgb[py * pw + px];
                let o = idx * 4;
                rgba[o]     = c[0].round().clamp(0.0, 255.0) as u8;
                rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Ok(rgba)
}

pub fn render_aura_card_recipe(
    aura: &AuraCardSpec,
    recipe: &PortraitRecipe,
    pal: &PaletteFile,
    fonts: &FontPack,
    tilt: [f32; 2],
) -> Result<Vec<u8>, String> {
    let cid = aura.color.as_str();
    if !pal.has_color(cid) {
        return Err(format!("unknown aura color '{cid}'"));
    }
    let cached = bake_aura_chrome_cached(aura, pal, fonts, recipe.seed as f32 * 0.01);
    composite_aura_recipe(&cached, aura, recipe, pal, tilt, 0.0)
}

/// Zero-allocation in-place composite of a 516×332 RGBA8 Portrait Forge v2 render
/// into an existing 640×896 Aura card chrome buffer, cover-fitted cleanly into the
/// 480×348 Aura aperture and clipped to `cached.d_port < 0.0`.
pub fn composite_aura_forge_into(
    dst_rgba: &mut [u8],
    cached: &CachedAuraChrome,
    portrait_rgba: &[u8],
) -> Result<(), String> {
    if dst_rgba.len() != W * H * 4 {
        return Err(format!("expected {} card RGBA bytes, got {}", W * H * 4, dst_rgba.len()));
    }
    let (fw, fh) = (crate::forge::FORGE_W, crate::forge::FORGE_H);
    if portrait_rgba.len() != fw * fh * 4 {
        return Err(format!(
            "expected {} portrait RGBA bytes, got {}",
            fw * fh * 4,
            portrait_rgba.len()
        ));
    }
    let (ax0, ay0, pw, ph) = (AURA_PORTRAIT_X0, AURA_PORTRAIT_Y0, AURA_PORTRAIT_W, AURA_PORTRAIT_H);
    // Aspect-preserving cover-crop from 516x332 into 480x348 (crop slight left/right edges)
    let scale_x = (pw as f32 / ph as f32) / (fw as f32 / fh as f32);
    for py in 0..ph {
        let sy = ((py as f32 + 0.5) / ph as f32 * fh as f32).floor().clamp(0.0, (fh - 1) as f32) as usize;
        let src_row = sy * fw * 4;
        let dst_row = (ay0 + py) * W;
        for px in 0..pw {
            let idx = dst_row + ax0 + px;
            if cached.d_port[idx] < 0.0 {
                let u = 0.5 + ((px as f32 + 0.5) / pw as f32 - 0.5) * scale_x;
                let sx = (u * fw as f32).floor().clamp(0.0, (fw - 1) as f32) as usize;
                let so = src_row + sx * 4;
                let doff = idx * 4;
                dst_rgba[doff] = portrait_rgba[so];
                dst_rgba[doff + 1] = portrait_rgba[so + 1];
                dst_rgba[doff + 2] = portrait_rgba[so + 2];
                dst_rgba[doff + 3] = 255;
            }
        }
    }
    Ok(())
}

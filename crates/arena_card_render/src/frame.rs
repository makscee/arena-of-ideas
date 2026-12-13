use crate::badges::{
    apply_structural_clip, draw_locked_badges_and_tier_rarity, mix3, scale3, sd_box, sd_chamfer_box,
    sd_rounded_box, RgbCommon, RgbPal, UNIT_H as H, W,
};
use crate::forge::apply_rarity_portrait_finish;
use crate::portrait::{bayer, hash21_u32, hex_rgb, render_portrait_3d, ReadabilityReport};
use crate::portrait_v2::render_portrait_v2_seam;
use crate::recipe::PortraitRecipe;
use crate::schema::{CardRarity, ColorPalette, EffectSpec, PaletteFile, PortraitScene, UnitCardSpec};
use crate::seam::{FusionSeam, FusionSplitSpec};
use crate::text::{
    draw_outlined_centered, draw_rich_text_adaptive, draw_rotated_stamp_seal, draw_text_alpha,
    draw_text_with_symbols, measure_str, measure_str_with_symbols, FontPack,
};
use ab_glyph::{Font, PxScale, ScaleFont};

/// Fusion seam modes:
/// 0 = Vertical Stepped (`x = 320`)
/// 1 = Diagonal Staircase
/// 2 = Horizontal Stepped Fracture through the occupied aperture (`y = 302`)
#[inline]
pub fn compute_seam(x: f32, y: f32, mode: u8, seed: f32) -> u8 {
    let su = (seed * 100.0) as u32;
    let d = match mode {
        0 => {
            let step = (y / 14.0).floor() as u32;
            let j = (hash21_u32(step, 1, su) - 0.5) * 30.0;
            x - (320.0 + (j / 6.0).round() * 6.0)
        }
        1 => {
            let step = ((y - x * 0.35 + 1000.0) / 18.0).floor() as u32;
            let j = (hash21_u32(step, 2, su) - 0.5) * 24.0;
            (x - 320.0) * 0.78 + (y - 448.0) * 0.42 + (j / 6.0).round() * 6.0
        }
        _ => {
            let step = (x / 18.0).floor() as u32;
            let j = (hash21_u32(step, 3, su) - 0.5) * 26.0;
            y - (302.0 + (j / 6.0).round() * 6.0)
        }
    };
    if d.abs() <= 1.4 { 2 } else if d > 0.0 { 1 } else { 0 }
}

/// 100% data-driven unit chrome pixel evaluator — ZERO hardcoded color-name branches!
pub(crate) fn sample_unit_chrome_px(
    x: usize,
    y: usize,
    cp: &ColorPalette,
    p: &RgbPal,
    cm: &RgbCommon,
    seed: f32,
) -> ([f32; 3], f32, f32) {
    let fs = &cp.frame_style;
    let (fx, fy) = (x as f32, y as f32);
    let su = (seed * 100.0) as u32;
    // Crisp 2x2 pixel-art dot matrix matching Hollow & Spore reference shading!
    let bv = bayer(x / 2, y / 2);
    let chk = (((x / 2) + (y / 2)) & 1) == 0;
    let diag = (x + y).is_multiple_of(3);
    let horz = (y & 1) == 0;
    let grid24 = x.is_multiple_of(24) || y.is_multiple_of(24);
    let rail_hi = if fs.use_aura_rail_on_unit { p.aura_rail } else { p.trim_hi };
    let rail_main = if fs.use_aura_rail_on_unit { p.aura_rail } else { p.trim };

    let d_frame = if fs.chamfer_outer {
        sd_chamfer_box(fx - 320.0, fy - 448.0, 290.0, 418.0, 18.0)
    } else {
        sd_rounded_box(fx - 320.0, fy - 448.0, 290.0, 418.0, 12.0)
    };
    let d_inner = if fs.chamfer_outer {
        sd_chamfer_box(fx - 320.0, fy - 448.0, 279.0, 407.0, 14.0)
    } else {
        sd_rounded_box(fx - 320.0, fy - 448.0, 279.0, 407.0, 9.0)
    };
    let in_footer_gap = y > 844 && (fx - 320.0).abs() < 76.0;
    let tl_lit = |cx: f32, cy: f32| -> bool { (fx - cx) + (fy - cy) < 0.0 };

    // 1. Data-driven body texture with crisp 2x2 pixel-art dot shading!
    let mut col = p.margin;
    if d_frame < 0.0 {
        let bezel_fade = (1.0 - (-d_frame) / 46.0).clamp(0.0, 1.0);
        col = match fs.body_pattern.as_str() {
            "subtle_hatch" => if bezel_fade * 0.52 > bv { p.mid } else if diag && bv < 0.35 { p.body_hi } else { p.body },
            "micro_rib" => if bezel_fade * 0.45 > bv { scale3(p.mid, 0.85) } else if horz { mix3(p.body, p.body_hi, 0.16) } else { p.body },
            "scanline" => if bezel_fade * 0.48 > bv { p.mid } else if horz { p.body_hi } else { p.body },
            "edge_stipple" => {
                // Spore signature: rich 2x2 pixel-art checkerboard dot gradient across bezel!
                let et = (1.0 - (-d_frame) / 68.0).clamp(0.0, 1.0) * 0.62;
                if et > bv { p.trim } else if (et * 1.45) > bv { p.mid } else { p.body }
            }
            "vram_grid_hatch" => {
                let mut c = if bezel_fade * 0.56 > bv { p.mid } else if chk && bv < 0.32 { p.body_hi } else { p.body };
                if grid24 { c = mix3(c, p.mid, 0.22); }
                c
            }
            _ => p.body,
        };
    }

    // 2. Data-driven outer rail style with top-left directional 1px bevels
    if !in_footer_gap {
        let in_rail = d_frame < 0.0 && d_inner > 0.0;
        let lit = tl_lit(320.0, 448.0);
        match fs.rail_style.as_str() {
            "stipple_double" => {
                if in_rail { col = if bv < 0.52 { rail_main } else { p.body }; }
                if d_frame.abs() < 1.5 { col = if lit { rail_hi } else { p.mid }; }
                else if d_inner.abs() < 1.4 { col = if lit { p.mid } else { rail_main }; }
            }
            "forged_rib" => {
                if in_rail { col = if chk { scale3(rail_main, 0.88) } else { scale3(p.mid, 0.65) }; }
                if d_frame.abs() < 1.5 { col = if lit { rail_hi } else { p.mid }; }
                else if d_inner.abs() < 1.4 { col = cm.black; }
            }
            "ghost_offset" => {
                if in_rail { col = if bv < 0.42 { p.mid } else { p.body }; }
                if d_frame.abs() < 1.5 { col = if lit { rail_hi } else { p.mid }; }
                let d_ghost = sd_rounded_box(fx - 323.0, fy - 450.0, 289.0, 417.0, 12.0);
                if d_ghost.abs() < 1.2 { col = scale3(p.glow, 0.85); }
                if d_inner.abs() < 1.2 { col = p.mid; }
            }
            "stipple_single" => {
                if in_rail { col = if chk { rail_main } else { p.body }; }
                if d_frame.abs() < 1.5 { col = if lit { rail_hi } else { p.mid }; }
                else if d_inner.abs() < 1.3 { col = cm.black; }
            }
            "hatch_double" => {
                if in_rail { col = if chk { rail_main } else { scale3(p.body, 0.80) }; }
                if d_frame.abs() < 1.5 { col = if lit { rail_hi } else { p.mid }; }
                else if d_inner.abs() < 1.3 { col = if lit { p.mid } else { rail_hi }; }
            }
            _ => {}
        }
    }
    if (fy - 865.0).abs() < 1.2 && (fx - 320.0).abs() >= 68.0 && (fx - 320.0).abs() <= 258.0 {
        col = rail_main;
    }

    // 3. Data-driven corner ornament
    match fs.corner_ornament.as_str() {
        "filigree_ticks" => {
            let cx = (fx - 320.0).abs() - 279.0;
            let cy = (fy - 448.0).abs() - 407.0;
            if cx.abs() < 12.0 && cy.abs() < 12.0 {
                let ds = cx.abs().max(cy.abs());
                col = if ds > 9.5 || (ds < 5.5 && ds > 3.5) { p.trim } else { p.body };
            }
            if !(22..=618).contains(&x) && (y % 44) < 2 && y > 60 && y < 830 && hash21_u32((y / 44) as u32, 0, su) > 0.45 {
                col = scale3(p.trim, 0.78);
            }
        }
        "crosshair" => {
            let cx = (fx - 320.0).abs() - 299.0;
            let cy = (fy - 448.0).abs() - 427.0;
            if (cx.abs() < 6.0 && cy.abs() < 1.1) || (cy.abs() < 6.0 && cx.abs() < 1.1) {
                col = scale3(p.glow, 0.85);
            }
        }
        "pixel_socket" => {
            let cx = (fx - 320.0).abs() - 285.0;
            let cy = (fy - 448.0).abs() - 413.0;
            if cx.abs() < 9.5 && cy.abs() < 9.5 {
                let ds = cx.abs().max(cy.abs());
                col = if !(3.0..=6.5).contains(&ds) { p.trim_hi } else { p.body };
            }
        }
        _ => {}
    }

    // 4. Recessed Header Nameplate
    let d_hdr = sd_chamfer_box(fx - 320.0, fy - 72.0, 260.0, 35.0, 9.0);
    if (0.0..2.2).contains(&d_hdr) {
        col = cm.black;
    } else if d_hdr < 0.0 {
        col = mix3(p.margin, p.body, 0.25);
        if d_hdr > -2.0 { col = if tl_lit(320.0, 72.0) { rail_main } else { scale3(p.mid, 0.70) }; }
    }

    // 5. Data-driven Recessed Aperture Rim (516 x 332 @ (320, 302))
    let (ap_x, ap_y) = (fx - 320.0, fy - 302.0);
    let mut d_port = sd_box(ap_x, ap_y, 258.0, 166.0);
    match fs.aperture_style.as_str() {
        "stepped_temple" | "stepped_nested" => {
            let n1 = sd_box(ap_x.abs() - 258.0, ap_y.abs() - 166.0, 20.0, 20.0);
            let n2 = sd_box(ap_x.abs() - 258.0, ap_y.abs() - 166.0, 10.0, 32.0);
            d_port = d_port.max(-n1.min(n2));
        }
        "chamfer" => { d_port = sd_chamfer_box(ap_x, ap_y, 258.0, 166.0, 16.0); }
        "eroded_notches" => {
            let bh = hash21_u32((x / 14) as u32, (y / 14) as u32, su + 23);
            if d_port < 10.0 && d_port > -8.0 && bh > 0.80 { d_port -= 8.0; }
        }
        _ => {}
    }

    if fs.aperture_style == "stepped_nested" && (0.0..10.0).contains(&d_port) {
        if horz { col = scale3(p.mid, 0.75); }
        if (5.5..7.0).contains(&d_port) { col = scale3(p.glow, 0.82); }
    }
    if (0.0..4.5).contains(&d_port) {
        col = cm.black;
        if d_port < 2.2 { col = if tl_lit(320.0, 302.0) { p.mid } else { rail_hi }; }
    } else if d_port < 0.0 {
        col = [0.0, 0.0, 0.0];
        if fs.aperture_interior == "scanline_tint" && y.is_multiple_of(3) {
            col = [6.0, 13.0, 24.0];
        } else if fs.aperture_interior == "vram_grid" && grid24 {
            let ep = (1.0 - (-d_port) / 86.0).clamp(0.0, 1.0);
            if ep > 0.05 { col = scale3(p.mid, 0.30 * ep); }
        }
    }

    // 6. Data-driven Middle Divider Ribbon
    let d_div = sd_box(fx - 320.0, fy - 506.0, 278.0, 17.0);
    if (0.0..2.0).contains(&d_div) {
        col = cm.black;
    } else if d_div < 0.0 {
        col = match fs.divider_style.as_str() {
            "forged_gash" => {
                if (fy - 506.0).abs() < 1.5 && x > 46 && x < 235 { cm.black }
                else if horz { scale3(p.trim, 0.78) } else { p.mid }
            }
            "scanline_bar" => if horz { p.body_hi } else { p.margin },
            "dropout_bar" => {
                if hash21_u32((x / 20) as u32, (y / 5) as u32, su + 51) > 0.84 { p.margin } else { scale3(p.body, 0.75) }
            }
            _ => p.margin,
        };
        if d_div > -1.8 { col = if fy < 506.0 { rail_hi } else { p.mid }; }
    }

    // 7. Lower Bone-Ash Idea Box + Crunchy 2x2 Pixel-Art Stipple Collar & Top Dot-Shadow
    let d_collar = sd_box(fx - 320.0, fy - 689.0, 268.0, 145.0);
    let d_paper = sd_box(fx - 320.0, fy - 689.0, 252.0, 129.0);
    if d_collar < 0.0 && d_paper >= 0.0 {
        let ct = (1.0 - d_paper / 16.0).clamp(0.18, 0.85);
        col = if ct > bv { rail_main } else { p.margin };
        if d_collar.abs() < 1.4 { col = p.mid; }
        if d_paper < 2.5 { col = cm.black; }
    } else if d_paper < 0.0 {
        col = if hash21_u32(x as u32, y as u32, su + 83) > 0.91 { cm.paper_grain } else { cm.paper_base };
        // Hollow/Spore signature crisp 2x2 dot-dither shadow along top inner parchment rim!
        let top_dist = fy - 560.0;
        if (0.0..16.0).contains(&top_dist) {
            let dt = (1.0 - top_dist / 16.0) * 0.72;
            if dt > bv { col = mix3(cm.paper_rule, p.mid, 0.42); }
        }
        if d_paper < -3.0 && d_paper > -4.3 { col = cm.paper_rule; }
        let ix = (fx - 320.0).abs() - 234.0;
        let iy = (fy - 689.0).abs() - 111.0;
        match fs.paper_corner.as_str() {
            "l_bracket" if ix.abs() < 7.0 && iy.abs() < 7.0 && (ix > 4.5 || iy > 4.5) => { col = p.paper_corner; }
            "crosshair" if (ix.abs() < 5.5 && iy.abs() < 1.1) || (iy.abs() < 5.5 && ix.abs() < 1.1) => { col = p.paper_corner; }
            _ => {}
        }
    }

    // 8. Data-driven Per-Color Procedural Artifact (Strictly Contained!)
    match fs.artifact.as_str() {
        "cellular_lichen" if d_hdr > 6.0 && !in_footer_gap => {
            let (cx, cy) = ((x / 8) as u32, (y / 8) as u32);
            let lh = hash21_u32(cx, cy, su + 27);
            let lh2 = hash21_u32(cx / 2, cy / 2, su + 11);
            let d_tl = ((fx - 64.0) / 138.0).hypot((fy - 142.0) / 122.0);
            let d_br = ((fx - 576.0) / 138.0).hypot((fy - 462.0) / 120.0);
            let d_bl = ((fx - 42.0) / 56.0).hypot((fy - 834.0) / 56.0);
            let d_tr = ((fx - 560.0) / 32.0).hypot((fy - 568.0) / 32.0);
            let prox_ap = if (134..=470).contains(&y) && (54..=586).contains(&x) {
                (1.0 - d_tl).max(1.0 - d_br)
            } else { 0.0 };
            let prox = prox_ap.max((1.0 - d_bl) * 0.42).max((1.0 - d_tr) * 0.48);
            if prox > 0.22 {
                let thr = 1.0 - prox * 1.05 + (lh2 - 0.5) * 0.22;
                if lh > thr + 0.30 { col = p.trim_hi; }
                else if lh > thr + 0.14 { col = p.trim; }
                else if lh > thr { col = p.mid; }
            }
        }
        "vram_erosion" => {
            let (bx, by) = ((x / 8) as u32, (y / 8) as u32);
            let vh = hash21_u32(bx, by, su + 43);
            if x > 518 && x < 580 && y > 548 && y < 606 {
                let bd = ((fx - 578.0) / 56.0).hypot((fy - 552.0) / 52.0);
                if bd < 0.72 + (vh - 0.5) * 0.42 {
                    col = if x.is_multiple_of(8) || y.is_multiple_of(8) { scale3(p.mid, 0.72) } else { p.margin };
                }
            }
            if ((fx - 32.0).abs() < 9.0 || (fx - 608.0).abs() < 9.0) && y > 130 && y < 810 && vh > 0.87 { col = p.margin; }
            if ((fx - 20.0).abs() < 6.0 || (fx - 620.0).abs() < 6.0) && y > 160 && y < 790 && vh > 0.945 { col = rail_main; }
        }
        "shear_notches" => {
            for &(yc, x0, x1) in &[(248.0f32, 20.0f32, 74.0f32), (356.0, 566.0, 620.0)] {
                let dy = (fy - yc).abs();
                if dy < 3.2 && fx >= x0 && fx <= x1 { col = if dy < 1.2 { p.glow } else { p.trim_hi }; }
            }
        }
        _ => {}
    }

    (col, d_port, d_paper)
}

pub struct CardRenderOutput {
    pub rgba: Vec<u8>,
    pub lines: Vec<String>,
    pub body_font_size: f32,
    pub text_overflow: bool,
    pub pre_clip_leaks: u32,
    pub high_sv_pct: f32,
    pub aperture_med: f32,
    pub readability: ReadabilityReport,
}

/// Cached static chrome layer (rendered ONCE per card; live tilt/hover only updates the 516x332 portrait!)
pub struct CachedUnitChrome {
    pub base_rgba: Vec<u8>,
    pub d_port: Vec<f32>,
    pub lines: Vec<String>,
    pub body_font_size: f32,
    pub text_overflow: bool,
    pub seam_mode: u8,
    pub seam_spec: FusionSplitSpec,
    pub seed: f32,
    pub rarity: CardRarity,
    pub print_seed: u64,
    pub is_dual: bool,
}

pub fn compute_card_metrics(rgba: &[u8]) -> (f32, f32) {
    let mut check_n = 0u32;
    let mut high_sv = 0u32;
    for y in 0..H {
        for x in 0..W {
            let o = (y * W + x) * 4;
            if rgba[o + 3] <= 128 { continue; }
            if x > 395 && x < 605 && y > 22 && y < 124 { continue; }
            check_n += 1;
            let (r, g, b) = (rgba[o] as f32 / 255.0, rgba[o + 1] as f32 / 255.0, rgba[o + 2] as f32 / 255.0);
            let mx = r.max(g).max(b);
            let mn = r.min(g).min(b);
            let sat = if mx > 1e-5 { (mx - mn) / mx } else { 0.0 };
            if sat > 0.6 && mx > 0.6 { high_sv += 1; }
        }
    }
    let mut ap_vals = Vec::with_capacity(26 * 40 * 3);
    for y in 156..182 {
        for x in 490..530 {
            let o = (y * W + x) * 4;
            ap_vals.push(rgba[o]); ap_vals.push(rgba[o + 1]); ap_vals.push(rgba[o + 2]);
        }
    }
    ap_vals.sort_unstable();
    let ap_med = ap_vals[ap_vals.len() / 2] as f32;
    ((high_sv as f32 / check_n.max(1) as f32) * 100.0, ap_med)
}

/// Bakes static card chrome + badges + arbitrary-angle Fusion split + adaptive PT Serif text ONCE.
pub fn bake_unit_chrome_angle(
    card: &UnitCardSpec,
    scene: &PortraitScene,
    pal: &PaletteFile,
    fonts: &FontPack,
    seam_spec: FusionSplitSpec,
    seed: f32,
) -> CachedUnitChrome {
    let cid1 = card.color.as_str();
    let cid2 = card.secondary.as_deref();
    let is_dual = cid2.is_some();
    let s = seed + card.seed_offset;
    let seam = FusionSeam::new(seam_spec);

    let cp1 = pal
        .resolve_color(cid1)
        .unwrap_or_else(|| panic!("unknown palette color '{cid1}'"));
    let cp2 = cid2
        .map(|k| {
            pal.resolve_color(k)
                .unwrap_or_else(|| panic!("unknown secondary color '{k}'"))
        })
        .unwrap_or(cp1);
    let p1 = RgbPal::from(cp1);
    let p2 = RgbPal::from(cp2);
    let cm = RgbCommon::from(&pal.common);

    let mut img = vec![[0.0f32; 3]; W * H];
    let mut d_port = vec![0.0f32; W * H];
    let mut d_paper_buf = vec![0.0f32; W * H];

    for y in 0..H {
        for x in 0..W {
            let idx = y * W + x;
            let (col, dp, dpap) = if is_dual {
                let side = seam.side_at_card(x as f32, y as f32);
                let on_edge = seam.is_seam_edge(x as f32, y as f32);
                let (c, dp, dpap) = if side == 1 {
                    sample_unit_chrome_px(x, y, cp2, &p2, &cm, s + 3.1)
                } else {
                    sample_unit_chrome_px(x, y, cp1, &p1, &cm, s)
                };
                let in_div_ribbon = (486..=526).contains(&y);
                // Crisp 1-cell beveled crack (side-1 = p2.trim_hi, side-0 = dark ink) — no muddy blend!
                let final_c = if on_edge && dpap > 0.0 && dp > 0.0 && y < 844 && !in_div_ribbon {
                    if side == 1 { p2.trim_hi } else { cm.black }
                } else { c };
                (final_c, dp, dpap)
            } else {
                sample_unit_chrome_px(x, y, cp1, &p1, &cm, s)
            };
            img[idx] = col;
            d_port[idx] = dp;
            d_paper_buf[idx] = dpap;
        }
    }

    // Golden (★) Foil Finish: radiant 24k metallic gold bezel rim, gilded corner sheen,
    // and crisp 2x2 dithered diagonal specular band across the chrome frame (leaving portrait & parchment crisp).
    if card.is_golden {
        let gold_hi = [255.0f32, 232.0, 148.0];
        let gold_mid = [226.0f32, 178.0, 68.0];
        let gold_lo = [148.0f32, 102.0, 26.0];
        for y in 0..H {
            let fy = y as f32;
            for x in 0..W {
                let idx = y * W + x;
                if d_port[idx] < 0.0 || d_paper_buf[idx] < 0.0 {
                    continue;
                }
                let fx = x as f32;
                let bv = bayer(x / 2, y / 2);
                let d_outer = sd_rounded_box(fx - 320.0, fy - 448.0, 304.0, 432.0, 18.0);
                let d_rail_in = sd_rounded_box(fx - 320.0, fy - 448.0, 274.0, 402.0, 10.0);
                // Diagonal metallic foil sheen bands across the card frame
                let diag = ((fx * 0.62 + fy * 0.48 - 320.0) / 145.0).sin() * 0.5 + 0.5;
                let spec = diag.powf(2.4);
                let foil_tone = if spec > 0.55 {
                    mix3(gold_mid, gold_hi, (spec - 0.55) / 0.45)
                } else {
                    mix3(gold_lo, gold_mid, spec / 0.55)
                };
                if d_outer < 0.0 && d_rail_in > 0.0 {
                    // Rich gilded outer border rail with directional specular glint
                    let lit = (fx - 320.0) + (fy - 448.0) < 0.0;
                    let rail_c = if d_outer > -3.5 || d_rail_in < 2.5 {
                        if lit { gold_hi } else { gold_mid }
                    } else if spec * 0.82 > bv {
                        gold_hi
                    } else {
                        foil_tone
                    };
                    img[idx] = mix3(img[idx], rail_c, 0.78);
                } else {
                    // Subtle warm metallic gold shimmer across dark bezel & aperture collar
                    let collar_boost = if d_port[idx] < 10.0 || d_paper_buf[idx] < 14.0 {
                        0.42
                    } else {
                        0.20 + spec * 0.22
                    };
                    if collar_boost > bv * 0.75 {
                        img[idx] = mix3(img[idx], foil_tone, collar_boost);
                    }
                }
            }
        }
    }

    // Controlled ±24px Crimson slash breakout on inner rim (still inside structural card_clip_mask!)
    let (ax0, ay0, pw, ph) = (62usize, 136usize, 516usize, 332usize);
    for eff in &scene.effects {
        if let EffectSpec::Slash { y, slope, x0, x1, use_secondary, .. } = eff {
            let ps = if *use_secondary && is_dual { &p2 } else { &p1 };
            if *x0 <= 0.01 {
                for py in 0..H {
                    for px in 22..=(ax0 + 2) {
                        let idx = py * W + px;
                        if d_port[idx] < 0.0 { continue; }
                        let yc = ay0 as f32 + y * ph as f32 + (px as f32 - 320.0) * slope;
                        let dy = (py as f32 - yc).abs();
                        if dy < 3.2 { img[idx] = if dy < 1.2 { [252.0, 224.0, 204.0] } else { ps.glow }; }
                    }
                }
            }
            if *x1 >= 0.98 {
                for py in 0..H {
                    for px in (ax0 + pw - 2)..=618 {
                        let idx = py * W + px;
                        if d_port[idx] < 0.0 { continue; }
                        let yc = ay0 as f32 + y * ph as f32 + (px as f32 - 320.0) * slope;
                        let dy = (py as f32 - yc).abs();
                        if dy < 3.2 { img[idx] = if dy < 1.2 { [252.0, 224.0, 204.0] } else { ps.glow }; }
                    }
                }
            }
        }
    }

    draw_locked_badges_and_tier_rarity(
        &mut img,
        is_dual,
        Some(seam),
        card.rarity,
        cp1,
        cp2,
        &p1,
        &p2,
        &cm,
    );

    // Dormant / Lit Fusion Crest halo directly on the divider around the Tier octagon!
    if let Some(ready) = card.fusion_crest_ready {
        for y in 454..558usize {
            let fy = y as f32;
            for x in 262..378usize {
                let fx = x as f32;
                let idx = y * W + x;
                let d_oct = crate::badges::sd_octagon(fx - 320.0, fy - 506.0, 41.0);
                if ready {
                    // Luminous burnished-gold Fusion Crest bloom around Tier octagon
                    if (0.0..13.0).contains(&d_oct) {
                        let t = (1.0 - d_oct / 13.0).powf(1.4);
                        let glow_c = if d_oct < 3.2 { [255.0, 236.0, 152.0] } else { [248.0, 192.0, 56.0] };
                        img[idx] = mix3(img[idx], glow_c, (t * 0.88).clamp(0.0, 1.0));
                    }
                } else if (0.0..6.0).contains(&d_oct) {
                    // Dormant silver-bronze crest bezel hinting at resonant pair potential
                    let t = (1.0 - d_oct / 6.0) * 0.58;
                    img[idx] = mix3(img[idx], [198.0, 186.0, 156.0], t);
                }
            }
        }
    }

    let mut base_rgba = apply_structural_clip(&img, cm.black);

    // Real PT Serif typography (auto-fits long card names like "Dual Wielder" / "Beastmaster")
    // When `card.is_true` or `card.is_golden` is set, ensure a compact gold `★ ` crest glyph
    // prefixes the title (rendered via DejaVuSans-Bold, zero tofu).
    let display_name = if (card.is_true || card.is_golden) && !card.name.starts_with('★') {
        format!("★ {}", card.name)
    } else {
        card.name.clone()
    };
    let ivory_f = hex_rgb(&pal.common.name_ivory);
    let ivory = [ivory_f[0] as u8, ivory_f[1] as u8, ivory_f[2] as u8];
    let mut name_sz = 48.0f32;
    while name_sz > 32.0 && measure_str_with_symbols(fonts, &fonts.bold, &display_name, name_sz) > 316.0 {
        name_sz -= 2.0;
    }
    let sf_name = fonts.bold.as_scaled(PxScale::from(name_sz));
    let name_y = 72.0 + sf_name.ascent() * 0.34;
    draw_text_with_symbols(
        &mut base_rgba,
        fonts,
        &fonts.bold,
        &display_name,
        74.0,
        name_y + 2.5,
        name_sz,
        [9, 8, 10],
        None,
    );
    draw_text_with_symbols(
        &mut base_rgba,
        fonts,
        &fonts.bold,
        &display_name,
        74.0,
        name_y,
        name_sz,
        ivory,
        Some([246, 206, 106]),
    );

    // Emerald buff halo ring + ▲ indicator around PWR diamond when PWR is buffed in battle
    if card.pwr_buffed {
        let (bx, by) = (446.0f32, 73.0f32);
        for py in 20..128usize {
            for px in 392..500usize {
                let r = (px as f32 - bx).hypot(py as f32 - by);
                if (44.0..=51.5).contains(&r) {
                    let o = (py * W + px) * 4;
                    if base_rgba[o + 3] > 2 {
                        let a = if (46.0..=49.5).contains(&r) { 0.92 } else { 0.45 };
                        let ec = [56.0f32, 214.0, 124.0];
                        for c in 0..3 {
                            base_rgba[o + c] = (base_rgba[o + c] as f32 * (1.0 - a) + ec[c] * a).round() as u8;
                        }
                    }
                }
            }
        }
        draw_outlined_centered(&mut base_rgba, &fonts.symbols, "▲", 446.0, 121.0, 20.0, [72, 228, 138], [10, 9, 12], 2);
    }

    draw_outlined_centered(&mut base_rgba, &fonts.bold, &card.pwr.to_string(), 446.0, 73.0, 50.0, [250, 246, 236], [10, 9, 12], 3);
    draw_outlined_centered(&mut base_rgba, &fonts.bold, &card.hp.to_string(), 550.0, 74.0, 50.0, [250, 246, 236], [10, 9, 12], 3);
    let tier_sz = match card.tier.len() {
        1 => 42.0,
        2 => if card.tier == "IV" { 36.0 } else { 39.0 },
        _ => 32.0,
    };
    draw_outlined_centered(&mut base_rgba, &fonts.bold, &card.tier, 320.0, 506.5, tier_sz, [250, 245, 234], [9, 8, 12], 3);

    // Origin Lineage names ALWAYS bound to their matching color-locked nameplate at ANY angle,
    // clearing the enlarged Fusion rarity pips at x = 254 / 386!
    if let Some(lin) = &card.lineage {
        let (left_is_c1, _, _) = seam.lineage_layout();
        let (l_txt, r_txt, l_glow, r_glow) = if left_is_c1 {
            (&lin[0], &lin[1], p1.glow, p2.glow)
        } else {
            (&lin[1], &lin[0], p2.glow, p1.glow)
        };
        let to_u8 = |c: [f32; 3]| -> [u8; 3] {
            let m = mix3(c, [248.0, 244.0, 236.0], 0.38);
            [m[0] as u8, m[1] as u8, m[2] as u8]
        };
        let mut lin_sz = 25.0f32;
        while lin_sz > 20.0
            && (measure_str(&fonts.bold, l_txt, lin_sz) > 196.0
                || measure_str(&fonts.bold, r_txt, lin_sz) > 196.0)
        {
            lin_sz -= 1.0;
        }
        let sf_l = fonts.bold.as_scaled(PxScale::from(lin_sz));
        let ly = 507.0 + sf_l.ascent() * 0.34;
        let lw0 = measure_str(&fonts.bold, l_txt, lin_sz);
        let lx = (232.0 - lw0).max(40.0);
        let rx = 408.0_f32.min(600.0 - measure_str(&fonts.bold, r_txt, lin_sz));
        draw_text_alpha(&mut base_rgba, &fonts.bold, l_txt, lx, ly + 1.5, lin_sz, [8, 7, 10]);
        draw_text_alpha(&mut base_rgba, &fonts.bold, l_txt, lx, ly, lin_sz, to_u8(l_glow));
        draw_text_alpha(&mut base_rgba, &fonts.bold, r_txt, rx, ly + 1.5, lin_sz, [8, 7, 10]);
        draw_text_alpha(&mut base_rgba, &fonts.bold, r_txt, rx, ly, lin_sz, to_u8(r_glow));
    }

    let has_mark = card.mark.as_deref().is_some_and(|m| !m.trim().is_empty());
    let has_footer_band = card.is_true
        || card.is_golden
        || card.footer_label.is_some()
        || card.fusion_crest_ready.is_some();
    let (idea_cy, idea_max_h) = if has_footer_band {
        (674.0, 192.0)
    } else if has_mark {
        (676.0, 198.0)
    } else {
        (691.0, 226.0)
    };
    let layout = draw_rich_text_adaptive(
        &mut base_rgba, fonts, &card.idea, 320.0, idea_cy, 482.0, idea_max_h,
        &[46.0, 42.0, 38.0, 35.0, 32.0, 30.0, 28.0, 26.0, 24.5], false, pal, cid1,
    );

    // Clean integrated footer inside the reserved lower parchment band (y = 771..808) — zero corner overlap!
    if has_footer_band {
        let tier_num = match card.tier.as_str() {
            "I" => 1,
            "II" => 2,
            "III" => 3,
            "IV" => 4,
            _ => 1,
        };
        let (footer_cx, rule_x0, rule_x1, footer_txt, text_rgb, sym_rgb, highlight_pill) =
            if let Some(ready) = card.fusion_crest_ready {
                let target = card
                    .fusion_target
                    .as_deref()
                    .unwrap_or("True Fusion");
                if ready {
                    (
                        320.0f32,
                        112usize,
                        528usize,
                        format!("★ FUSE · {target}"),
                        [134u8, 86, 12],
                        [206u8, 136, 14],
                        true,
                    )
                } else {
                    (
                        320.0f32,
                        116usize,
                        524usize,
                        format!("◇ {target} · 1 Battle"),
                        [102u8, 88, 68],
                        [132u8, 114, 86],
                        false,
                    )
                }
            } else if let Some(lbl) = card.footer_label.as_deref() {
                let is_gold_band = card.is_golden || lbl.contains("GOLDEN");
                (
                    if has_mark { 238.0f32 } else { 320.0f32 },
                    if has_mark { 104usize } else { 128usize },
                    if has_mark { 372usize } else { 512usize },
                    lbl.to_string(),
                    if is_gold_band { [136u8, 92, 16] } else { [124u8, 94, 34] },
                    if is_gold_band { [212u8, 148, 18] } else { [186u8, 128, 22] },
                    is_gold_band,
                )
            } else if card.is_golden {
                (
                    if has_mark { 238.0f32 } else { 320.0f32 },
                    if has_mark { 104usize } else { 128usize },
                    if has_mark { 372usize } else { 512usize },
                    "★ GOLDEN".to_string(),
                    [136u8, 92, 16],
                    [212u8, 148, 18],
                    true,
                )
            } else if has_mark {
                (
                    238.0f32,
                    104usize,
                    372usize,
                    "★ TRUE".to_string(),
                    [143u8, 106, 32],
                    [186u8, 128, 22],
                    false,
                )
            } else {
                (
                    320.0f32,
                    128usize,
                    512usize,
                    format!("★ TRUE · {tier_num}★ tier cost"),
                    [143u8, 106, 32],
                    [186u8, 128, 22],
                    false,
                )
            };

        if highlight_pill {
            // Subtle warm gilded sheen behind Lit Fusion Crest / Golden footer strip
            for py in 778..814usize {
                for px in rule_x0..rule_x1 {
                    let t = ((px - rule_x0) as f32 / (rule_x1 - rule_x0).max(1) as f32) * std::f32::consts::PI;
                    let a = t.sin() * 0.28;
                    let o = (py * W + px) * 4;
                    if base_rgba[o + 3] > 2 {
                        base_rgba[o]     = (base_rgba[o] as f32 * (1.0 - a) + 244.0 * a).round() as u8;
                        base_rgba[o + 1] = (base_rgba[o + 1] as f32 * (1.0 - a) + 206.0 * a).round() as u8;
                        base_rgba[o + 2] = (base_rgba[o + 2] as f32 * (1.0 - a) + 98.0 * a).round() as u8;
                    }
                }
            }
        }

        // Delicate warm gilded hairline separating rules body from footer
        for px in rule_x0..rule_x1 {
            let t = ((px - rule_x0) as f32 / (rule_x1 - rule_x0).max(1) as f32) * std::f32::consts::PI;
            let a = t.sin() * 0.48;
            let o = (776 * W + px) * 4;
            if base_rgba[o + 3] > 2 {
                base_rgba[o]     = (base_rgba[o] as f32 * (1.0 - a) + 143.0 * a).round() as u8;
                base_rgba[o + 1] = (base_rgba[o + 1] as f32 * (1.0 - a) + 106.0 * a).round() as u8;
                base_rgba[o + 2] = (base_rgba[o + 2] as f32 * (1.0 - a) + 32.0 * a).round() as u8;
            }
        }
        let mut fsz = 25.0f32;
        while fsz > 19.0 && measure_str_with_symbols(fonts, &fonts.bold, &footer_txt, fsz) > 410.0 {
            fsz -= 1.5;
        }
        let fw = measure_str_with_symbols(fonts, &fonts.bold, &footer_txt, fsz);
        let sf_f = fonts.bold.as_scaled(PxScale::from(fsz));
        let fy_base = 797.0 + sf_f.ascent() * 0.34;
        draw_text_with_symbols(
            &mut base_rgba,
            fonts,
            &fonts.bold,
            &footer_txt,
            footer_cx - fw * 0.5,
            fy_base,
            fsz,
            text_rgb,
            Some(sym_rgb),
        );
    }

    // Stamped 1-word Print Mark seal (`FRUGAL`, `LEECH`, `STURDY`, `VOLATILE`, `HONED`)
    if let Some(mark_label) = card.mark.as_deref().filter(|m| !m.trim().is_empty()) {
        draw_rotated_stamp_seal(&mut base_rgba, fonts, mark_label, 486.0, 804.0, -5.0);
    }

    let author_str = card.author.as_deref().unwrap_or("by @maks");
    let cred_f = hex_rgb(&pal.common.credit_muted);
    let cred = [cred_f[0] as u8, cred_f[1] as u8, cred_f[2] as u8];
    let cw = measure_str(&fonts.regular, author_str, 19.0);
    draw_text_alpha(&mut base_rgba, &fonts.regular, author_str, 320.0 - cw * 0.5, 871.0, 19.0, cred);

    CachedUnitChrome {
        base_rgba, d_port, lines: layout.lines, body_font_size: layout.font_size,
        text_overflow: layout.overflow, seam_mode: card.default_seam, seam_spec, seed: s,
        rarity: card.rarity, print_seed: card.print_seed, is_dual,
    }
}

pub fn bake_unit_chrome_cached(
    card: &UnitCardSpec,
    scene: &PortraitScene,
    pal: &PaletteFile,
    fonts: &FontPack,
    seam_mode: Option<u8>,
    seed: f32,
) -> CachedUnitChrome {
    let seed_u32 = ((seed + card.seed_offset) * 100.0) as u32;
    let spec = if let Some(ang) = card.seam_angle_deg {
        FusionSplitSpec { angle_deg: ang, jag_amp: 12.0, step_px: 16.0, seed: seed_u32 }
    } else {
        let sm = seam_mode.unwrap_or(card.default_seam);
        FusionSplitSpec::from_legacy_mode(sm, seed_u32)
    };
    bake_unit_chrome_angle(card, scene, pal, fonts, spec, seed)
}

/// Fast interactive composite: updates ONLY the 516x332 portrait layer on top of cached static chrome!
pub fn composite_unit_portrait(
    cached: &CachedUnitChrome,
    card: &UnitCardSpec,
    scene: &PortraitScene,
    pal: &PaletteFile,
    tilt: [f32; 2],
    hover_energy: f32,
) -> CardRenderOutput {
    let cid1 = card.color.as_str();
    let cid2 = card.secondary.as_deref();
    let is_dual = cid2.is_some();
    let cp1 = pal
        .resolve_color(cid1)
        .unwrap_or_else(|| panic!("unknown palette color '{cid1}'"));
    let cp2 = cid2
        .map(|k| {
            pal.resolve_color(k)
                .unwrap_or_else(|| panic!("unknown secondary color '{k}'"))
        })
        .unwrap_or(cp1);

    let (ax0, ay0, pw, ph) = (62usize, 136usize, 516usize, 332usize);
    let sm = cached.seam_mode;
    let s = cached.seed;
    let pres = render_portrait_3d(
        scene, pw, ph, cp1, if is_dual { Some(cp2) } else { None },
        |un, vn| {
            let gx = ax0 as f32 + un * pw as f32;
            let gy = ay0 as f32 + vn * ph as f32;
            if compute_seam(gx, gy, sm, s) == 1 { 1 } else { 0 }
        },
        s, tilt, hover_energy,
    );

    let mut port_rgba = vec![255u8; pw * ph * 4];
    for i in 0..(pw * ph) {
        let c = pres.rgb[i];
        let o = i * 4;
        port_rgba[o]     = c[0].round().clamp(0.0, 255.0) as u8;
        port_rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
        port_rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
    }
    apply_rarity_portrait_finish(
        &mut port_rgba,
        pw,
        ph,
        cached.rarity,
        cached.print_seed,
        cached.is_dual,
    );

    let mut rgba = cached.base_rgba.clone();
    for py in 0..ph {
        for px in 0..pw {
            let idx = (ay0 + py) * W + (ax0 + px);
            if cached.d_port[idx] < 0.0 {
                let so = (py * pw + px) * 4;
                let o = idx * 4;
                rgba[o]     = port_rgba[so];
                rgba[o + 1] = port_rgba[so + 1];
                rgba[o + 2] = port_rgba[so + 2];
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

#[allow(clippy::too_many_arguments)]
pub fn render_unit_card(
    card: &UnitCardSpec,
    scene: &PortraitScene,
    pal: &PaletteFile,
    fonts: &FontPack,
    seam_mode: Option<u8>,
    seed: f32,
    tilt: [f32; 2],
    hover_energy: f32,
) -> CardRenderOutput {
    let cached = bake_unit_chrome_cached(card, scene, pal, fonts, seam_mode, seed);
    composite_unit_portrait(&cached, card, scene, pal, tilt, hover_energy)
}

/// Zero-allocation in-place portrait update into an existing 640x896 RGBA8 image buffer.
/// Assumes static chrome (`cached.base_rgba`) has already been copied into `dst_rgba`.
pub fn composite_unit_recipe_into(
    dst_rgba: &mut [u8],
    cached: &CachedUnitChrome,
    card: &UnitCardSpec,
    recipe: &PortraitRecipe,
    pal: &PaletteFile,
    tilt: [f32; 2],
    time_s: f32,
) -> Result<(), String> {
    if dst_rgba.len() != W * H * 4 {
        return Err(format!("expected {} RGBA bytes, got {}", W * H * 4, dst_rgba.len()));
    }
    let cid1 = card.color.as_str();
    let cp1 = pal
        .resolve_color(cid1)
        .ok_or_else(|| format!("unknown palette color '{cid1}'"))?;
    let cp2 = match card.secondary.as_deref() {
        Some(c2) if !c2.is_empty() => Some(
            pal.resolve_color(c2)
                .ok_or_else(|| format!("unknown secondary color '{c2}'"))?,
        ),
        _ => None,
    };

    let (ax0, ay0, pw, ph) = (62usize, 136usize, 516usize, 332usize);
    let rgb = render_portrait_v2_seam(recipe, pw, ph, cp1, cp2, cached.seam_spec, tilt, time_s, 6);
    let mut port_rgba = vec![255u8; pw * ph * 4];
    for (i, c) in rgb.iter().enumerate().take(pw * ph) {
        let o = i * 4;
        port_rgba[o]     = c[0].round().clamp(0.0, 255.0) as u8;
        port_rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
        port_rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
    }
    apply_rarity_portrait_finish(
        &mut port_rgba,
        pw,
        ph,
        cached.rarity,
        cached.print_seed,
        cached.is_dual,
    );

    for py in 0..ph {
        for px in 0..pw {
            let idx = (ay0 + py) * W + (ax0 + px);
            if cached.d_port[idx] < 0.0 {
                let so = (py * pw + px) * 4;
                let o = idx * 4;
                dst_rgba[o]     = port_rgba[so];
                dst_rgba[o + 1] = port_rgba[so + 1];
                dst_rgba[o + 2] = port_rgba[so + 2];
                dst_rgba[o + 3] = 255;
            }
        }
    }
    Ok(())
}

/// Composite a 516×332 Forge plate. Grid prints use the original plate and an
/// opacity mask. Only legacy 640×896 units use the four-tier rarity finish.
pub fn composite_unit_forge_into(
    dst_rgba: &mut [u8],
    cached: &CachedUnitChrome,
    portrait_rgba: &[u8],
) -> Result<(), String> {
    if dst_rgba.len() != cached.base_rgba.len() {
        return Err(format!("expected {} card RGBA bytes, got {}", cached.base_rgba.len(), dst_rgba.len()));
    }
    let (ax0, ay0, pw, ph) = (62usize, 136usize, 516usize, 332usize);
    if portrait_rgba.len() != pw * ph * 4 {
        return Err(format!(
            "expected {} portrait RGBA bytes, got {}",
            pw * ph * 4,
            portrait_rgba.len()
        ));
    }
    if dst_rgba.len() == W * crate::badges::H * 4 {
        crate::grid::composite(dst_rgba, cached, portrait_rgba);
        return Ok(());
    }
    let mut finished = portrait_rgba.to_vec();
    apply_rarity_portrait_finish(
        &mut finished,
        pw,
        ph,
        cached.rarity,
        cached.print_seed,
        cached.is_dual,
    );
    for py in 0..ph {
        let src_row = py * pw * 4;
        let dst_row = (ay0 + py) * W;
        for px in 0..pw {
            let idx = dst_row + ax0 + px;
            if cached.d_port[idx] < 0.0 {
                let so = src_row + px * 4;
                let doff = idx * 4;
                dst_rgba[doff] = finished[so];
                dst_rgba[doff + 1] = finished[so + 1];
                dst_rgba[doff + 2] = finished[so + 2];
                dst_rgba[doff + 3] = 255;
            }
        }
    }
    Ok(())
}

/// Fast cached composite for Unit & Dual-Color Fusion cards using the 6-Stage PortraitRecipe engine!
pub fn composite_unit_recipe(
    cached: &CachedUnitChrome,
    card: &UnitCardSpec,
    recipe: &PortraitRecipe,
    pal: &PaletteFile,
    tilt: [f32; 2],
    time_s: f32,
) -> Result<Vec<u8>, String> {
    let mut rgba = cached.base_rgba.clone();
    composite_unit_recipe_into(&mut rgba, cached, card, recipe, pal, tilt, time_s)?;
    Ok(rgba)
}

/// Renders a full 640x896 unit or fusion card using the 6-Stage PortraitRecipe engine!
pub fn render_unit_card_recipe(
    card: &UnitCardSpec,
    recipe: &PortraitRecipe,
    pal: &PaletteFile,
    fonts: &FontPack,
    tilt: [f32; 2],
) -> Result<Vec<u8>, String> {
    let cid = card.color.as_str();
    if !pal.has_color(cid) {
        return Err(format!("unknown palette color '{cid}'"));
    }
    if let Some(c2) = card.secondary.as_deref()
        && !c2.is_empty() && !pal.has_color(c2) {
            return Err(format!("unknown secondary color '{c2}'"));
        }
    let dummy_scene = PortraitScene {
        camera: recipe.form.camera,
        composition: Default::default(),
        fill: 0.70,
        wire_primary: false,
        parts: Vec::new(),
        effects: Vec::new(),
    };
    let cached = bake_unit_chrome_cached(card, &dummy_scene, pal, fonts, None, recipe.seed as f32 * 0.01);
    composite_unit_recipe(&cached, card, recipe, pal, tilt, 0.0)
}

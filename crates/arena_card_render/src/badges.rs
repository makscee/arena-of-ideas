use crate::portrait::{bayer, hex_rgb};
use crate::schema::{CardRarity, ColorPalette, CommonPalette};
use crate::seam::FusionSeam;

pub const W: usize = 640;
/// Tabletop grid cards. The legacy unit / aura renderer keeps its original canvas.
pub const H: usize = 796;
pub(crate) const UNIT_H: usize = 896;

#[inline]
pub fn sd_rounded_box(x: f32, y: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = x.abs() - bx + r;
    let qy = y.abs() - by + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[inline]
pub fn sd_box(x: f32, y: f32, bx: f32, by: f32) -> f32 {
    let qx = x.abs() - bx;
    let qy = y.abs() - by;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
}

#[inline]
pub fn sd_chamfer_box(x: f32, y: f32, bx: f32, by: f32, c: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    (ax - bx)
        .max(ay - by)
        .max((ax + ay - (bx + by - c)) * std::f32::consts::FRAC_1_SQRT_2)
}

#[inline]
pub fn sd_diamond(x: f32, y: f32, r: f32) -> f32 {
    (x.abs() + y.abs() - r) * std::f32::consts::FRAC_1_SQRT_2
}

#[inline]
pub fn sd_octagon(x: f32, y: f32, r: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    (ax - r)
        .max(ay - r)
        .max((ax + ay - r * std::f32::consts::SQRT_2) * std::f32::consts::FRAC_1_SQRT_2)
}

#[inline]
pub fn sd_shield(x: f32, y: f32, s: f32) -> f32 {
    let qx = x.abs() / s;
    let qy = y / s;
    let top = -qy - 0.88 + 0.08 * qx * qx;
    let side = qx - 0.84;
    let lower_y = (qy + 0.10).max(0.0);
    let taper = qx * 0.88 + lower_y * 0.72 - 0.86;
    let tip = qx * 0.56 + qy * 0.90 - 0.96;
    top.max(side).max(taper).max(tip) * s
}

#[inline]
pub fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[inline]
pub fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub struct RgbPal {
    pub margin: [f32; 3],
    pub body: [f32; 3],
    pub body_hi: [f32; 3],
    pub mid: [f32; 3],
    pub trim: [f32; 3],
    pub trim_hi: [f32; 3],
    pub glow: [f32; 3],
    pub tier_bg: [f32; 3],
    pub aura_body: [f32; 3],
    pub aura_rail: [f32; 3],
    pub paper_corner: [f32; 3],
}

impl RgbPal {
    pub fn from(c: &ColorPalette) -> Self {
        Self {
            margin: hex_rgb(&c.margin),
            body: hex_rgb(&c.body),
            body_hi: hex_rgb(&c.body_hi),
            mid: hex_rgb(&c.mid),
            trim: hex_rgb(&c.trim),
            trim_hi: hex_rgb(&c.trim_hi),
            glow: hex_rgb(&c.glow),
            tier_bg: hex_rgb(&c.tier_bg),
            aura_body: hex_rgb(&c.aura_body),
            aura_rail: hex_rgb(&c.aura_rail),
            paper_corner: hex_rgb(&c.paper_corner_color),
        }
    }
}

pub struct RgbCommon {
    pub black: [f32; 3],
    pub paper_base: [f32; 3],
    pub paper_grain: [f32; 3],
    pub paper_rule: [f32; 3],
    pub pwr_hi: [f32; 3],
    pub pwr_lo: [f32; 3],
    pub pwr_rim: [f32; 3],
    pub hp_hi: [f32; 3],
    pub hp_lo: [f32; 3],
    pub hp_rim: [f32; 3],
}

impl RgbCommon {
    pub fn from(c: &CommonPalette) -> Self {
        Self {
            black: hex_rgb(&c.outline_black),
            paper_base: hex_rgb(&c.paper_base),
            paper_grain: hex_rgb(&c.paper_grain),
            paper_rule: hex_rgb(&c.paper_rule),
            pwr_hi: hex_rgb(&c.pwr_hi),
            pwr_lo: hex_rgb(&c.pwr_lo),
            pwr_rim: hex_rgb(&c.pwr_rim),
            hp_hi: hex_rgb(&c.hp_hi),
            hp_lo: hex_rgb(&c.hp_lo),
            hp_rim: hex_rgb(&c.hp_rim),
        }
    }
}

/// WoW rarity gem palette for the flanking `◆ I ◆` divider pips.
/// Outer card frames remain 100% locked to the 5 card colors; rarity lives here and in
/// the Portrait Forge craft ladder.
struct RarityPipColors {
    core: [f32; 3],
    hi: [f32; 3],
    lo: [f32; 3],
    glow: Option<[f32; 3]>,
}

fn rarity_pip_colors(rarity: CardRarity) -> RarityPipColors {
    match rarity {
        CardRarity::Common => RarityPipColors {
            core: [224.0, 220.0, 210.0], // muted warm white/grey (#e0dcd2)
            hi: [252.0, 250.0, 244.0],
            lo: [150.0, 145.0, 136.0],
            glow: None,
        },
        CardRarity::Rare => RarityPipColors {
            core: [66.0, 166.0, 255.0], // vivid WoW blue (#42a6ff)
            hi: [224.0, 244.0, 255.0],
            lo: [24.0, 96.0, 198.0],
            glow: Some([66.0, 166.0, 255.0]),
        },
        CardRarity::Epic => RarityPipColors {
            core: [196.0, 102.0, 255.0], // rich WoW purple (#c466ff)
            hi: [248.0, 224.0, 255.0],
            lo: [112.0, 34.0, 186.0],
            glow: Some([196.0, 102.0, 255.0]),
        },
        CardRarity::Legendary => RarityPipColors {
            core: [255.0, 152.0, 36.0], // radiant WoW orange/gold (#ff9824)
            hi: [255.0, 244.0, 206.0],
            lo: [188.0, 74.0, 12.0],
            glow: Some([255.0, 152.0, 36.0]),
        },
    }
}

/// Evaluates one faceted WoW rarity diamond pip with solid dark keyline (zero collision
/// against Cobalt/Violet/Crimson/Gold frames) and optional outer rarity bloom.
#[inline]
#[allow(clippy::too_many_arguments)]
fn blend_rarity_pip(
    dst: [f32; 3],
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    r: f32,
    keyline: f32,
    rc: &RarityPipColors,
) -> [f32; 3] {
    let lx = px - cx;
    let ly = py - cy;
    let d = sd_diamond(lx, ly, r);
    // Soft outer rarity glow beyond the dark keyline (Rare/Epic/Legendary)
    let glow_reach = r * 0.55;
    if d >= keyline {
        if let Some(gc) = rc.glow {
            let gd = d - keyline;
            if gd < glow_reach {
                let t = (1.0 - gd / glow_reach).powi(2) * 0.58;
                return mix3(dst, gc, t);
            }
        }
        return dst;
    }
    // Crisp obsidian keyline (#09080c) separating gem from any frame color
    let dark_key = [9.0f32, 8.0, 12.0];
    if d >= 0.0 {
        let edge_a = ((keyline - d).clamp(0.0, 1.0)).min(1.0);
        return mix3(dst, dark_key, edge_a);
    }
    // Faceted gem interior: specular highlight at top-left, vivid WoW core, deep lower-right facet
    let nx = (lx / r).clamp(-1.0, 1.0);
    let ny = (ly / r).clamp(-1.0, 1.0);
    let spec_d = (nx + 0.30).hypot(ny + 0.30);
    let mut col = if spec_d < 0.38 {
        let st = (1.0 - spec_d / 0.38).powf(1.3);
        mix3(rc.core, rc.hi, st * 0.92)
    } else {
        let shade = ((nx * 0.55 + ny * 0.65) * 0.5 + 0.5).clamp(0.0, 1.0);
        mix3(rc.core, rc.lo, (shade - 0.35).clamp(0.0, 1.0) * 0.68)
    };
    // Crisp bright inner bevel facet along upper-left edges
    if d > -2.4 && (nx + ny) < 0.15 {
        col = mix3(col, rc.hi, 0.45);
    }
    // Antialias inner keyline transition
    if d > -1.0 {
        col = mix3(dark_key, col, (-d).clamp(0.0, 1.0));
    }
    col
}

/// Draws the chamfered Tier I–III octagon (`320, 506`) and flanking rarity divider pips WITHOUT
/// legacy PWR/HP badges (used by zero-stat 3×3 Chain Grid cards).
#[allow(clippy::too_many_arguments)]
pub fn draw_tier_and_rarity_only(
    img: &mut [[f32; 3]],
    rarity: CardRarity,
    cp: &ColorPalette,
    p: &RgbPal,
    cm: &RgbCommon,
) {
    let r_pip = rarity_pip_colors(rarity);
    for y in 458..=554 {
        let fy = y as f32;
        for x in 150..=490 {
            let fx = x as f32;
            let idx = y * W + x;
            let bv = bayer(x / 2, y / 2);
            let chk = (((x / 2) + (y / 2)) & 1) == 0;

            let d_tier = sd_octagon(fx - 320.0, fy - 506.0, 40.0);
            if d_tier < 3.0 {
                let rim_c = if cp.frame_style.use_aura_rail_on_unit {
                    p.aura_rail
                } else {
                    p.trim_hi
                };
                let rim_brass = mix3(rim_c, [201.0, 173.0, 112.0], 0.38);
                img[idx] = if d_tier >= 0.0 {
                    cm.black
                } else if d_tier >= -5.6 {
                    if fy < 506.0 {
                        if bv < 0.72 { rim_brass } else { rim_c }
                    } else if bv < 0.55 {
                        scale3(rim_brass, 0.84)
                    } else {
                        scale3(p.mid, 0.76)
                    }
                } else if d_tier >= -8.2 {
                    cm.black
                } else {
                    let rad = ((fx - 320.0).hypot(fy - 506.0) / 34.0).clamp(0.0, 1.0);
                    let well_top = mix3([47.0, 41.0, 32.0], p.tier_bg, 0.45);
                    let well_bot = mix3([22.0, 19.0, 15.0], scale3(p.tier_bg, 0.65), 0.45);
                    let mut c = mix3(well_top, well_bot, rad);
                    if chk {
                        c = mix3(c, scale3(p.mid, 0.52), 0.18);
                    }
                    c
                };
            }

            if (fy - 506.0).abs() < 42.0 {
                for &(cx, rad, key) in &[
                    (196.0f32, 15.0f32, 4.0f32),
                    (444.0, 15.0, 4.0),
                    (238.0, 23.0, 4.6),
                    (402.0, 23.0, 4.6),
                ] {
                    if (fx - cx).abs() < rad + 18.0 {
                        img[idx] = blend_rarity_pip(img[idx], fx, fy, cx, 506.0, rad, key, &r_pip);
                    }
                }
            }
        }
    }
}

/// Draws 100% locked Lich-standard PWR diamond, HP heater shield, crisp Tier I–IV octagon,
/// enlarged flanking WoW rarity `◆ I ◆` divider pips, and Fusion Origin Lineage Nameplates.
#[allow(clippy::too_many_arguments)]
pub fn draw_locked_badges_and_tier_rarity(
    img: &mut [[f32; 3]],
    is_dual: bool,
    fusion_seam: Option<FusionSeam>,
    rarity: CardRarity,
    cp1: &ColorPalette,
    cp2: &ColorPalette,
    p1: &RgbPal,
    p2: &RgbPal,
    cm: &RgbCommon,
) {
    let seam = fusion_seam.unwrap_or_else(|| FusionSeam::new(Default::default()));
    let (left_is_c1, l_tab_dy, r_tab_dy) = seam.lineage_layout();
    let (left_p, right_p) = if left_is_c1 { (p1, p2) } else { (p2, p1) };
    let r_pip = rarity_pip_colors(rarity);

    for y in 0..UNIT_H {
        let fy = y as f32;
        for x in 0..W {
            let fx = x as f32;
            let idx = y * W + x;
            let bv = bayer(x / 2, y / 2);
            let chk = (((x / 2) + (y / 2)) & 1) == 0;

            // 0. Color-locked Origin Lineage Nameplates & Angle-Driven Tier Connector Tabs (Fusions!)
            if is_dual && (484..=528).contains(&y) && (40..=600).contains(&x) {
                // Left wing: [44, 280], Right wing: [360, 596]
                let d_wl = sd_chamfer_box(fx - 162.0, fy - 506.0, 118.0, 15.0, 6.0);
                let d_wr = sd_chamfer_box(fx - 478.0, fy - 506.0, 118.0, 15.0, 6.0);
                // Angle-driven connector tabs bridging each nameplate into its matching half of Tier octagon!
                let in_tab_l = (274.0..=290.0).contains(&fx) && (fy - (506.0 + l_tab_dy)).abs() <= 4.5;
                let in_tab_r = (350.0..=366.0).contains(&fx) && (fy - (506.0 + r_tab_dy)).abs() <= 4.5;

                if in_tab_l {
                    img[idx] = if (fy - (506.0 + l_tab_dy)).abs() > 2.8 { cm.black } else { left_p.trim_hi };
                } else if in_tab_r {
                    img[idx] = if (fy - (506.0 + r_tab_dy)).abs() > 2.8 { cm.black } else { right_p.trim_hi };
                }

                for &(dw, wp) in &[(d_wl, left_p), (d_wr, right_p)] {
                    if dw < 2.2 {
                        img[idx] = if dw >= 0.0 {
                            cm.black
                        } else if dw >= -1.8 {
                            if fy < 506.0 { wp.trim_hi } else { wp.mid }
                        } else {
                            let body_c = mix3(wp.margin, wp.body, 0.55);
                            if fy < 498.0 && bv < 0.35 { mix3(body_c, wp.mid, 0.35) } else { body_c }
                        };
                    }
                }
            }

            // 1. Crisp Restated Chamfered Tier I–IV Octagon (320, 506) — legible at 0.84x and 0.55x!
            let d_tier = sd_octagon(fx - 320.0, fy - 506.0, 40.0);
            if d_tier < 3.0 {
                let (side, on_tier_seam) = if is_dual { seam.tier_side(fx, fy) } else { (0, false) };
                let (cp, p) = if is_dual && side == 1 { (cp2, p2) } else { (cp1, p1) };
                let rim_c = if cp.frame_style.use_aura_rail_on_unit { p.aura_rail } else { p.trim_hi };
                let rim_brass = mix3(rim_c, [201.0, 173.0, 112.0], 0.38);
                img[idx] = if d_tier >= 0.0 || (is_dual && on_tier_seam && d_tier >= -12.0) {
                    cm.black
                } else if d_tier >= -5.6 {
                    if fy < 506.0 {
                        if bv < 0.72 { rim_brass } else { rim_c }
                    } else if bv < 0.55 {
                        scale3(rim_brass, 0.84)
                    } else {
                        scale3(p.mid, 0.76)
                    }
                } else if d_tier >= -8.2 {
                    cm.black
                } else {
                    // Clean high-contrast dark well so bold ivory Roman numeral pops at 0.55x!
                    let rad = ((fx - 320.0).hypot(fy - 506.0) / 34.0).clamp(0.0, 1.0);
                    let well_top = mix3([47.0, 41.0, 32.0], p.tier_bg, 0.45);
                    let well_bot = mix3([22.0, 19.0, 15.0], scale3(p.tier_bg, 0.65), 0.45);
                    let mut c = mix3(well_top, well_bot, rad);
                    if chk {
                        c = mix3(c, scale3(p.mid, 0.52), 0.18);
                    }
                    c
                };
            }

            // 1b. Enlarged Flanking WoW Rarity Divider Pips (`◆ I ◆`) with dark keylines!
            if (fy - 506.0).abs() < 42.0 {
                if is_dual {
                    // Fusion cards: 2 bold flanking rarity gems beside the Tier octagon (254, 386)
                    for &cx in &[254.0f32, 386.0] {
                        if (fx - cx).abs() < 38.0 {
                            img[idx] = blend_rarity_pip(img[idx], fx, fy, cx, 506.0, 19.5, 4.4, &r_pip);
                        }
                    }
                } else {
                    // Mono cards: 4 flanking rarity gems matching View 4 (196, 238 | I | 402, 444)
                    for &(cx, rad, key) in &[
                        (196.0f32, 15.0f32, 4.0f32),
                        (444.0, 15.0, 4.0),
                        (238.0, 23.0, 4.6),
                        (402.0, 23.0, 4.6),
                    ] {
                        if (fx - cx).abs() < rad + 18.0 {
                            img[idx] = blend_rarity_pip(img[idx], fx, fy, cx, 506.0, rad, key, &r_pip);
                        }
                    }
                }
            }

            // 2. Locked Lich-Standard PWR Diamond (446, 72) — crisp 2x2 dot-dither shading!
            let d_pwr = sd_diamond(fx - 446.0, fy - 72.0, 44.0);
            if d_pwr < 3.0 {
                let grad = (((fx - 446.0) + (fy - 72.0)) / 78.0 + 0.5).clamp(0.0, 1.0);
                img[idx] = if d_pwr >= 0.0 {
                    cm.black
                } else if d_pwr >= -2.5 {
                    cm.pwr_rim
                } else if d_pwr >= -4.8 {
                    cm.black
                } else if grad < 0.45 {
                    if (0.45 - grad) * 1.4 > bv { scale3(cm.pwr_rim, 0.90) } else { cm.pwr_hi }
                } else if (grad - 0.45) * 1.6 > bv {
                    cm.pwr_lo
                } else {
                    cm.pwr_hi
                };
            }

            // 3. Locked Lich-Standard HP Heater Shield (550, 73) — crisp 2x2 dot-dither shading!
            let d_hp = sd_shield(fx - 550.0, fy - 73.0, 43.0);
            if d_hp < 3.0 {
                let grad = (((fx - 550.0) * 0.7 + (fy - 73.0) * 0.5) / 68.0 + 0.5).clamp(0.0, 1.0);
                img[idx] = if d_hp >= 0.0 {
                    cm.black
                } else if d_hp >= -2.5 {
                    cm.hp_rim
                } else if d_hp >= -4.8 {
                    cm.black
                } else if grad < 0.48 {
                    if (0.48 - grad) * 1.3 > bv { scale3(cm.hp_rim, 0.85) } else { cm.hp_hi }
                } else if (grad - 0.48) * 1.5 > bv {
                    cm.hp_lo
                } else {
                    cm.hp_hi
                };
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_locked_badges_and_tier_ex(
    img: &mut [[f32; 3]],
    is_dual: bool,
    fusion_seam: Option<FusionSeam>,
    cp1: &ColorPalette,
    cp2: &ColorPalette,
    p1: &RgbPal,
    p2: &RgbPal,
    cm: &RgbCommon,
) {
    draw_locked_badges_and_tier_rarity(
        img,
        is_dual,
        fusion_seam,
        CardRarity::Common,
        cp1,
        cp2,
        p1,
        p2,
        cm,
    );
}

pub fn draw_locked_badges_and_tier(
    img: &mut [[f32; 3]],
    is_dual: bool,
    cp1: &ColorPalette,
    cp2: &ColorPalette,
    p1: &RgbPal,
    p2: &RgbPal,
    cm: &RgbCommon,
) {
    draw_locked_badges_and_tier_rarity(
        img,
        is_dual,
        None,
        CardRarity::Common,
        cp1,
        cp2,
        p1,
        p2,
        cm,
    );
}

pub fn apply_structural_clip(rgb: &[[f32; 3]], black: [f32; 3]) -> Vec<u8> {
    let mut rgba = vec![0u8; W * UNIT_H * 4];
    for y in 0..UNIT_H {
        for x in 0..W {
            let d = sd_rounded_box(x as f32 - 320.0, y as f32 - 448.0, 316.0, 444.0, 24.0);
            let idx = y * W + x;
            let o = idx * 4;
            let alpha = (0.5 - d).clamp(0.0, 1.0);
            if alpha <= 0.001 { continue; }
            let col = if d > -2.5 { black } else { rgb[idx] };
            rgba[o]     = col[0].round().clamp(0.0, 255.0) as u8;
            rgba[o + 1] = col[1].round().clamp(0.0, 255.0) as u8;
            rgba[o + 2] = col[2].round().clamp(0.0, 255.0) as u8;
            rgba[o + 3] = (alpha * 255.0).round() as u8;
        }
    }
    rgba
}

pub fn downscale_rgba(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut dst = vec![0u8; dw * dh * 4];
    let sx_f = sw as f32 / dw as f32;
    let sy_f = sh as f32 / dh as f32;
    for dy in 0..dh {
        let y0 = (dy as f32 * sy_f).floor() as usize;
        let y1 = (((dy + 1) as f32) * sy_f).ceil().min(sh as f32) as usize;
        for dx in 0..dw {
            let x0 = (dx as f32 * sx_f).floor() as usize;
            let x1 = (((dx + 1) as f32) * sx_f).ceil().min(sw as f32) as usize;
            let mut acc = [0.0f32; 4];
            let mut cnt = 0.0f32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let o = (sy * sw + sx) * 4;
                    for c in 0..4 { acc[c] += src[o + c] as f32; }
                    cnt += 1.0;
                }
            }
            let out_o = (dy * dw + dx) * 4;
            let inv = 1.0 / cnt.max(1.0);
            for c in 0..4 { dst[out_o + c] = (acc[c] * inv).round() as u8; }
        }
    }
    dst
}

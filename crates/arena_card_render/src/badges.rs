use crate::portrait::{bayer, hex_rgb};
use crate::schema::{ColorPalette, CommonPalette};
use crate::seam::FusionSeam;

pub const W: usize = 640;
pub const H: usize = 896;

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
    (ax - bx).max(ay - by).max((ax + ay - (bx + by - c)) * 0.70710678)
}

#[inline]
pub fn sd_diamond(x: f32, y: f32, r: f32) -> f32 {
    (x.abs() + y.abs() - r) * 0.70710678
}

#[inline]
pub fn sd_octagon(x: f32, y: f32, r: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    (ax - r).max(ay - r).max((ax + ay - r * 1.41421356) * 0.70710678)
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

/// Draws 100% locked Lich-standard PWR diamond, HP heater shield, angle-split Tier octagon,
/// and color-locked Origin Lineage Nameplates + angle-driven Tier connector tabs for Fusions!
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
    let seam = fusion_seam.unwrap_or_else(|| FusionSeam::new(Default::default()));
    let (left_is_c1, l_tab_dy, r_tab_dy) = seam.lineage_layout();
    let (left_p, right_p) = if left_is_c1 { (p1, p2) } else { (p2, p1) };

    for y in 0..H {
        let fy = y as f32;
        for x in 0..W {
            let fx = x as f32;
            let idx = y * W + x;
            let bv = bayer(x / 2, y / 2);
            let chk = (((x / 2) + (y / 2)) & 1) == 0;

            // 0. Color-locked Origin Lineage Nameplates & Angle-Driven Tier Connector Tabs (Fusions!)
            if is_dual && y >= 484 && y <= 528 && x >= 40 && x <= 600 {
                // Left wing: [44, 280], Right wing: [360, 596]
                let d_wl = sd_chamfer_box(fx - 162.0, fy - 506.0, 118.0, 15.0, 6.0);
                let d_wr = sd_chamfer_box(fx - 478.0, fy - 506.0, 118.0, 15.0, 6.0);
                // Angle-driven connector tabs bridging each nameplate into its matching half of Tier octagon!
                let in_tab_l = fx >= 276.0 && fx <= 290.0 && (fy - (506.0 + l_tab_dy)).abs() <= 4.5;
                let in_tab_r = fx >= 350.0 && fx <= 364.0 && (fy - (506.0 + r_tab_dy)).abs() <= 4.5;

                if in_tab_l {
                    img[idx] = if (fy - (506.0 + l_tab_dy)).abs() > 2.8 { cm.black } else { left_p.trim_hi };
                } else if in_tab_r {
                    img[idx] = if (fy - (506.0 + r_tab_dy)).abs() > 2.8 { cm.black } else { right_p.trim_hi };
                }

                for &(dw, wp, pip_x) in &[(d_wl, left_p, 268.0f32), (d_wr, right_p, 372.0f32)] {
                    if dw < 2.2 {
                        img[idx] = if dw >= 0.0 {
                            cm.black
                        } else if dw >= -1.8 {
                            if fy < 506.0 { wp.trim_hi } else { wp.mid }
                        } else {
                            let body_c = mix3(wp.margin, wp.body, 0.55);
                            if fy < 498.0 && bv < 0.35 { mix3(body_c, wp.mid, 0.35) } else { body_c }
                        };
                        let d_pip = sd_diamond(fx - pip_x, fy - 506.0, 6.2);
                        if d_pip < 1.2 {
                            img[idx] = if d_pip >= 0.0 { cm.black } else if d_pip > -2.4 { wp.trim_hi } else { wp.glow };
                        }
                    }
                }
            }

            // 1. Uniform Chamfered Tier Octagon (320, 506) — splits cleanly at ANY fusion angle!
            let d_tier = sd_octagon(fx - 320.0, fy - 506.0, 36.0);
            if d_tier < 2.5 {
                let (side, on_tier_seam) = if is_dual { seam.tier_side(fx, fy) } else { (0, false) };
                let (cp, p) = if is_dual && side == 1 { (cp2, p2) } else { (cp1, p1) };
                let rim_c = if cp.frame_style.use_aura_rail_on_unit { p.aura_rail } else { p.trim_hi };
                img[idx] = if d_tier >= 0.0 {
                    cm.black
                } else if is_dual && on_tier_seam && d_tier >= -12.0 {
                    cm.black
                } else if d_tier >= -5.5 {
                    if bv < 0.62 { rim_c } else { scale3(p.mid, 0.72) }
                } else if d_tier >= -7.8 {
                    cm.black
                } else if chk {
                    scale3(p.mid, 0.85)
                } else {
                    p.tier_bg
                };
            }

            // Mono-color divider diamonds (hollow vs solid driven by palette `frame_style`)
            if !is_dual && (fy - 506.0).abs() < 16.0 {
                let dx = (fx - 320.0).abs();
                let dm1 = sd_diamond(dx - 68.0, fy - 506.0, 9.5);
                let dm2 = sd_diamond(dx - 96.0, fy - 506.0, 6.0);
                if dm1 < 0.0 {
                    img[idx] = if cp1.frame_style.hollow_divider_mark && dm1 < -3.2 { p1.margin } else { p1.trim_hi };
                } else if dm2 < 0.0 {
                    img[idx] = p1.trim;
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

pub fn draw_locked_badges_and_tier(
    img: &mut [[f32; 3]],
    is_dual: bool,
    cp1: &ColorPalette,
    cp2: &ColorPalette,
    p1: &RgbPal,
    p2: &RgbPal,
    cm: &RgbCommon,
) {
    draw_locked_badges_and_tier_ex(img, is_dual, None, cp1, cp2, p1, p2, cm);
}

pub fn apply_structural_clip(rgb: &[[f32; 3]], black: [f32; 3]) -> Vec<u8> {
    let mut rgba = vec![0u8; W * H * 4];
    for y in 0..H {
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

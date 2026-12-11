use crate::deform::{apply_deformers, build_form_mesh_layered, rng_f32};
use crate::mesh::{cross3, dot3, mul_mat, norm3, rot_mat, sub3, Vec3};
use crate::portrait::{bayer, hash21_u32, hex_rgb};
use crate::recipe::{
    BackgroundSpec, BgKind, EdgeStyle, FillShader, ParticleSpec, PortraitRecipe, PostFxSpec,
    ToneMode,
};
use crate::schema::{CameraPreset, ColorPalette, PartRole};
use crate::seam::{FusionSeam, FusionSplitSpec};
use crate::surface::{is_surface_paradigm, render_surface_paradigm, SurfaceBuf};
use std::f32::consts::PI;

fn camera_params(preset: CameraPreset) -> ([f32; 3], f32) {
    match preset {
        CameraPreset::Hero3q => ([16.0, -22.0, 0.0], 3.4),
        CameraPreset::LowHeroic => ([10.0, -12.0, 0.0], 3.2),
        CameraPreset::Iso => ([24.0, -32.0, 0.0], 4.2),
        CameraPreset::Front3q => ([14.0, 0.0, 0.0], 3.5),
        CameraPreset::TopRing => ([34.0, -16.0, -18.0], 3.6),
    }
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[inline]
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [(a[0] * s).clamp(0.0, 255.0), (a[1] * s).clamp(0.0, 255.0), (a[2] * s).clamp(0.0, 255.0)]
}

/// 8x8 ordered Bayer threshold for silky `SoftWax` / porcelain shading
const BAYER8: [u8; 64] = [
     0, 32,  8, 40,  2, 34, 10, 42,
    48, 16, 56, 24, 50, 18, 58, 26,
    12, 44,  4, 36, 14, 46,  6, 38,
    60, 28, 52, 20, 62, 30, 54, 22,
     3, 35, 11, 43,  1, 33,  9, 41,
    51, 19, 59, 27, 49, 17, 57, 25,
    15, 47,  7, 39, 13, 45,  5, 37,
    63, 31, 55, 23, 61, 29, 53, 21,
];

#[inline]
fn bayer8(x: usize, y: usize) -> f32 {
    BAYER8[((y & 7) << 3) | (x & 7)] as f32 / 64.0
}

#[derive(Clone, Copy)]
struct ToneRamp {
    c0: [f32; 3],
    c1: [f32; 3],
    c2: [f32; 3],
    c3: [f32; 3],
    c4: [f32; 3],
    glow: [f32; 3],
}

fn build_ramp(pal: &ColorPalette, mode: ToneMode) -> ToneRamp {
    let body = hex_rgb(&pal.body);
    let mid = hex_rgb(&pal.mid);
    let trim = hex_rgb(&pal.trim);
    let hi = hex_rgb(&pal.trim_hi);
    let glow = hex_rgb(&pal.glow);

    match mode {
        ToneMode::ColorTinted => ToneRamp {
            c0: [7.0, 7.0, 10.0],
            c1: scale3(body, 0.72),
            c2: scale3(mid, 0.88),
            c3: trim,
            c4: mix3(hi, [238.0, 236.0, 242.0], 0.32),
            glow,
        },
        ToneMode::DarkMineral => {
            let mineral_mid = mix3([58.0, 64.0, 62.0], mid, 0.35);
            let mineral_hi = mix3([136.0, 148.0, 142.0], hi, 0.32);
            ToneRamp {
                c0: [5.0, 6.0, 7.0],
                c1: mix3([18.0, 22.0, 22.0], body, 0.40),
                c2: mineral_mid,
                c3: mix3(mineral_mid, mineral_hi, 0.58),
                c4: mineral_hi,
                glow,
            }
        }
        ToneMode::HighContrast => ToneRamp {
            c0: [4.0, 4.0, 6.0],
            c1: [16.0, 16.0, 20.0],
            c2: scale3(trim, 0.65),
            c3: hi,
            c4: [244.0, 242.0, 248.0],
            glow,
        },
        ToneMode::InvertedCore => ToneRamp {
            c0: [6.0, 6.0, 9.0],
            c1: scale3(glow, 0.92),
            c2: trim,
            c3: scale3(mid, 0.85),
            c4: scale3(body, 0.65),
            glow,
        },
    }
}

#[derive(Clone, Copy)]
struct DualRamp {
    r1: ToneRamp,
    r2: ToneRamp,
    is_dual: bool,
    seam: FusionSeam,
}

impl DualRamp {
    #[inline]
    fn card_xy(x: usize, y: usize, lw: usize, lh: usize) -> (f32, f32) {
        (
            62.0 + ((x as f32 + 0.5) / lw.max(1) as f32) * 516.0,
            136.0 + ((y as f32 + 0.5) / lh.max(1) as f32) * 332.0,
        )
    }

    #[inline]
    fn side(&self, x: usize, y: usize, lw: usize, lh: usize) -> u8 {
        if !self.is_dual { return 0; }
        let (gx, gy) = Self::card_xy(x, y, lw, lh);
        self.seam.side_at_card(gx, gy)
    }

    #[inline]
    fn is_seam_edge(&self, x: usize, y: usize, lw: usize, lh: usize) -> bool {
        if !self.is_dual { return false; }
        let (gx, gy) = Self::card_xy(x, y, lw, lh);
        self.seam.is_seam_edge(gx, gy)
    }

    #[inline]
    fn at(&self, x: usize, y: usize, lw: usize, lh: usize) -> &ToneRamp {
        if self.side(x, y, lw, lh) == 1 { &self.r2 } else { &self.r1 }
    }
}

#[inline]
fn quantize_5stop(t: f32, thresh: f32, spread: f32, ramp: &ToneRamp) -> [f32; 3] {
    let stops = [ramp.c0, ramp.c1, ramp.c2, ramp.c3, ramp.c4];
    let scaled = t.clamp(0.0, 0.9999) * 4.0;
    let lo = (scaled.floor() as usize).min(3);
    let frac = scaled - lo as f32;
    let d_frac = ((frac - 0.5) / spread.clamp(0.15, 1.5) + 0.5).clamp(0.0, 1.0);
    if d_frac > thresh { stops[lo + 1] } else { stops[lo] }
}

const HALFTONE4: [f32; 16] = [
    12.0/16.0,  5.0/16.0,  6.0/16.0, 13.0/16.0,
     4.0/16.0,  0.0/16.0,  1.0/16.0,  7.0/16.0,
    11.0/16.0,  3.0/16.0,  2.0/16.0,  8.0/16.0,
    15.0/16.0, 10.0/16.0,  9.0/16.0, 14.0/16.0,
];

#[inline]
fn halftone_thresh(x: usize, y: usize) -> f32 {
    HALFTONE4[((y & 3) << 2) | (x & 3)]
}

#[inline]
fn set_px(buf: &mut [[f32; 3]], w: usize, h: usize, x: i32, y: i32, col: [f32; 3]) {
    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
        buf[(y as usize) * w + (x as usize)] = col;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line_2d_dual(
    buf: &mut [[f32; 3]],
    zbuf: Option<&[f32]>,
    w: usize,
    h: usize,
    x0: f32,
    y0: f32,
    z0: f32,
    x1: f32,
    y1: f32,
    z1: f32,
    dr: &DualRamp,
    dashed: bool,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.hypot(dy).ceil().max(1.0) as usize;
    for i in 0..=steps {
        if dashed && ((i / 3) & 1) == 1 { continue; }
        let t = i as f32 / steps as f32;
        let px = (x0 + dx * t).round() as i32;
        let py = (y0 + dy * t).round() as i32;
        if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 { continue; }
        let idx = (py as usize) * w + (px as usize);
        if let Some(zb) = zbuf {
            let pz = z0 + (z1 - z0) * t;
            if pz > zb[idx] + 0.04 { continue; }
        }
        buf[idx] = dr.at(px as usize, py as usize, w, h).glow;
    }
}

/// Evaluates Stage 4 pixel-art fill shader for a single occupied surface cell!
#[allow(clippy::too_many_arguments)]
#[inline]
fn shade_cell(
    px: usize,
    py: usize,
    lum: f32,
    zz: f32,
    ndotl: f32,
    nm: [f32; 3],
    flow: [f32; 2],
    inside_d: f32,
    role: PartRole,
    shader: FillShader,
    spread: f32,
    seed: u32,
    time_s: f32,
    ramp: &ToneRamp,
) -> [f32; 3] {
    if role == PartRole::Glow {
        return if bayer(px, py) < 0.35 { [248.0, 246.0, 238.0] } else { ramp.glow };
    }
    let fx = px as f32 + 0.5;
    let fy = py as f32 + 0.5;

    match shader {
        FillShader::BayerDots => quantize_5stop(lum, bayer(px, py), spread, ramp),
        FillShader::StippleGrain => {
            let h1 = hash21_u32(px as u32, py as u32, seed + 71);
            quantize_5stop(lum, bayer(px, py) * 0.45 + h1 * 0.55, spread, ramp)
        }
        FillShader::HalftoneCluster => quantize_5stop(lum, halftone_thresh(px, py), spread * 0.9, ramp),
        FillShader::CrossHatch => {
            let ang = nm[1].atan2(nm[0] + 1e-4) + 0.72;
            let (ca, sa) = (ang.cos(), ang.sin());
            let hc1 = ((fx * ca + fy * sa) / 3.2).fract();
            let hc2 = ((fx * (-sa) + fy * ca) / 3.8).fract();
            let stroke = if hc1 < 0.34 { 0.22 } else if hc2 < 0.28 { -0.16 } else { 0.0 };
            quantize_5stop((lum + stroke).clamp(0.0, 0.99), bayer(px, py), spread * 0.7, ramp)
        }
        FillShader::ContourTopo => {
            let z_band = (zz * 9.5 + time_s * 0.25).fract();
            if z_band < 0.14 {
                if lum > 0.45 { ramp.glow } else { ramp.c3 }
            } else {
                quantize_5stop(lum * 0.65, bayer(px, py), spread, ramp)
            }
        }
        FillShader::ObsidianChrome => {
            let spec = (ndotl.powf(5.0) * 1.15).clamp(0.0, 1.0);
            let t = if spec > 0.42 { 0.68 + spec * 0.32 } else { lum * 0.55 };
            quantize_5stop(t.clamp(0.0, 0.99), bayer(px, py), spread * 0.65, ramp)
        }
        // NEW CLEAN SHADER 1: ENAMEL (flat graphic 3-tone planes + crisp narrow Bayer transitions!)
        FillShader::Enamel => {
            let bv = bayer(px, py);
            let band = if inside_d > 0.0 && inside_d < 4.5 { 0.12 } else { 0.055 };
            if lum > 0.84 {
                ramp.c4
            } else if lum > 0.84 - band {
                if (lum - (0.84 - band)) / band > bv { ramp.c4 } else { ramp.c3 }
            } else if lum > 0.56 {
                ramp.c3
            } else if lum > 0.56 - band {
                if (lum - (0.56 - band)) / band > bv { ramp.c3 } else { ramp.c2 }
            } else if lum > 0.30 {
                ramp.c2
            } else if lum > 0.30 - band {
                if (lum - (0.30 - band)) / band > bv { ramp.c2 } else { ramp.c1 }
            } else {
                ramp.c1
            }
        }
        // NEW CLEAN SHADER 2: ENGRAVE (banknote / cathedral copperplate parallel line screen!)
        FillShader::Engrave => {
            let fl = flow[0].hypot(flow[1]).max(1e-4);
            let (tx, ty) = (flow[0] / fl, flow[1] / fl);
            let perp = fx * (-ty) + fy * tx;
            let wave = 0.5 + 0.5 * (perp * (2.0 * PI / 3.4)).sin();
            if lum > 0.85 {
                if wave < 0.22 { ramp.c3 } else { ramp.c4 }
            } else if lum > wave * 0.92 {
                if lum > 0.55 { ramp.c3 } else { ramp.c2 }
            } else {
                if lum < 0.22 { ramp.c0 } else { ramp.c1 }
            }
        }
        // NEW CLEAN SHADER 3: SOFT WAX (wrap-lit jade/porcelain + 8x8 Bayer + soft subsurface rim!)
        FillShader::SoftWax => {
            let wrap = ((ndotl + 0.48) / 1.48).clamp(0.0, 1.0);
            let sss = if inside_d > 0.0 && inside_d < 4.0 { (1.0 - inside_d / 4.0) * 0.22 } else { 0.0 };
            let t = (wrap * 0.86 + sss).clamp(0.0, 0.99);
            quantize_5stop(t, bayer8(px, py), spread * 1.1, ramp)
        }
        // NEW CLEAN SHADER 4: RIM VOID (pitch-black core + blazing Fresnel grazing rim!)
        FillShader::RimVoid => {
            let fres = (1.0 - nm[2].abs()).powf(2.1);
            let t = (fres * 1.08 + lum * 0.18).clamp(0.0, 0.99);
            if t < 0.28 {
                ramp.c0
            } else {
                quantize_5stop(t, bayer(px, py), spread * 0.85, ramp)
            }
        }
    }
}

/// ============================================================================
/// STAGE 1: ATMOSPHERIC PIXEL-ART BACKGROUND (DUAL-COLOR + TIME-ANIMATED)
/// ============================================================================
fn render_background(
    buf: &mut [[f32; 3]],
    lw: usize,
    lh: usize,
    bg: &BackgroundSpec,
    dr: &DualRamp,
    seed: u32,
    time_s: f32,
) {
    let inten = bg.intensity.clamp(0.0, 1.5);
    if bg.kind == BgKind::SolidVoid || inten <= 0.01 { return; }
    let sc = bg.scale.clamp(0.4, 2.5);
    let cx = lw as f32 * 0.5;
    let cy = lh as f32 * 0.5;

    match bg.kind {
        BgKind::SolidVoid => {}
        BgKind::VoidGrid => {
            let step = (26.0 / sc).round().max(10.0) as i32;
            for y in 0..lh {
                for x in 0..lw {
                    let ramp = dr.at(x, y, lw, lh);
                    let dx = (x as f32 - cx) / cx;
                    let dy = (y as f32 - cy) / cy;
                    let r = dx.hypot(dy);
                    let wx = x as f32 + (dy * 4.0 + time_s * 0.6).sin() * bg.warp * 10.0;
                    let wy = y as f32 + (dx * 4.0 - time_s * 0.6).cos() * bg.warp * 10.0;
                    let gx = ((wx.round() as i32 - lw as i32 / 2).rem_euclid(step)) == 0;
                    let gy = ((wy.round() as i32 - lh as i32 / 2).rem_euclid(step)) == 0;
                    if gx || gy {
                        let fade = (1.15 - r * 0.45).clamp(0.2, 1.0);
                        if gx && gy {
                            buf[y * lw + x] = scale3(ramp.c3, 0.52 * inten * fade);
                        } else if ((x + y) & 1) == 0 || inten > 0.7 {
                            buf[y * lw + x] = scale3(ramp.c2, 0.36 * inten * fade);
                        }
                    }
                }
            }
        }
        BgKind::SporeCorners => {
            for y in 0..lh {
                for x in 0..lw {
                    let n = hash21_u32(x as u32, y as u32, seed + 17);
                    if n > 1.0 - 0.004 * inten {
                        let ramp = dr.at(x, y, lw, lh);
                        let tw = 0.72 + 0.28 * (time_s * 2.2 + n * 40.0).sin();
                        let edge = ((x as f32 / lw as f32 - 0.5).abs().max((y as f32 / lh as f32 - 0.5).abs()) * 2.0).clamp(0.0, 1.0);
                        buf[y * lw + x] = scale3(ramp.c2, (0.35 + edge * 0.5) * inten * tw);
                    }
                }
            }
        }
        BgKind::SunburstRays => {
            let ox = cx - lw as f32 * 0.04;
            let oy = cy - lh as f32 * 0.04;
            let rays = (12.0 * sc).round().max(6.0);
            let rot_t = time_s * 0.14;
            for y in 0..lh {
                for x in 0..lw {
                    let ramp = dr.at(x, y, lw, lh);
                    let dx = x as f32 - ox;
                    let dy = y as f32 - oy;
                    let r = dx.hypot(dy) / (lh as f32 * 0.65);
                    let ang = dy.atan2(dx) + rot_t + bg.warp * r * 1.1;
                    let beam = ((ang * rays).cos() * 0.5 + 0.5).powf(2.4);
                    let falloff = (1.0 - r * 0.85).clamp(0.0, 1.0) * (r * 2.6).clamp(0.0, 1.0);
                    let v = beam * falloff * 0.52 * inten;
                    let ring_hit = ((r * 3.0 * sc).fract() - 0.5).abs() < 0.018 && r < 1.05 && r > 0.25;
                    if ring_hit && ((x + y) & 1) == 0 {
                        buf[y * lw + x] = scale3(ramp.c3, 0.45 * inten);
                    } else if v > bayer(x, y) * 0.95 {
                        buf[y * lw + x] = scale3(ramp.c2, 0.62);
                    }
                }
            }
        }
        BgKind::ScanHorizon => {
            let line_gap = (4.0 / sc).round().max(2.0) as usize;
            let sweep_y = (time_s * 14.0).rem_euclid(lh as f32) ;
            for y in 0..lh {
                let d_sweep = (y as f32 - sweep_y).abs().min(lh as f32 - (y as f32 - sweep_y).abs());
                let sweep_boost = (1.0 - d_sweep / 8.0).clamp(0.0, 1.0) * 0.35;
                for x in 0..lw {
                    let ramp = dr.at(x, y, lw, lh);
                    let dx = (x as f32 - cx) / (lh as f32 * 0.55);
                    let dy = (y as f32 - cy) / (lh as f32 * 0.55);
                    let r = dx.hypot(dy);
                    if y % line_gap == 0 && (x & 1) == 0 {
                        let band = (1.0 - dy.abs() * 0.7).clamp(0.15, 1.0);
                        buf[y * lw + x] = scale3(ramp.c1, (0.65 + sweep_boost) * inten * band);
                    }
                    if ((r - 0.72).abs() < 0.012 || (r - 1.08).abs() < 0.010)
                        && ((x + y) % 3) != 0 { buf[y * lw + x] = scale3(ramp.c2, 0.55 * inten); }
                    if y == lh / 2 && (x % 12) < 4 {
                        buf[y * lw + x] = scale3(ramp.c3, 0.45 * inten);
                    }
                }
            }
        }
        BgKind::EmberRift => {
            let pulse = 0.88 + 0.16 * (time_s * 2.6).sin();
            for y in 0..lh {
                let jag = (hash21_u32((y / 6) as u32, 3, seed + 41) - 0.5) * 14.0 * (0.4 + bg.warp);
                let rift_x = cx + (y as f32 - cy) * 0.38 + jag;
                for x in 0..lw {
                    let dist = (x as f32 - rift_x).abs() / (22.0 / sc);
                    if dist < 2.2 {
                        let heat = (1.0 - dist / 2.2).powf(2.0) * 0.65 * inten * pulse;
                        if heat > bayer(x, y) {
                            let ramp = dr.at(x, y, lw, lh);
                            let col = if dist < 0.25 { ramp.c3 } else if dist < 0.9 { ramp.c2 } else { ramp.c1 };
                            buf[y * lw + x] = scale3(col, 0.75);
                        }
                    }
                }
            }
        }
        BgKind::VortexWell => {
            let phase = time_s * 1.4;
            for y in 0..lh {
                for x in 0..lw {
                    let dx = (x as f32 - cx) / (lh as f32 * 0.52);
                    let dy = (y as f32 - cy) / (lh as f32 * 0.52);
                    let r = dx.hypot(dy);
                    let a = dy.atan2(dx);
                    let w_r = r + (a * 3.0 + r * 4.0 * bg.warp - phase * 0.4).sin() * 0.06;
                    let ring = (w_r * 8.0 * sc + phase).sin();
                    let fade = (1.15 - r * 0.65).clamp(0.0, 1.0) * (r * 2.2).clamp(0.0, 1.0);
                    if ring > 0.78 && bayer(x, y) < fade * 0.72 * inten {
                        let ramp = dr.at(x, y, lw, lh);
                        buf[y * lw + x] = scale3(ramp.c2, 0.68);
                    }
                }
            }
        }
    }
}

/// ============================================================================
/// STAGE 5: MASK-AWARE SIGNATURE PARTICLE GENERATORS
/// ============================================================================
#[allow(clippy::too_many_arguments)]
fn render_particles(
    buf: &mut [[f32; 3]],
    hit: &[bool],
    lw: usize,
    lh: usize,
    particles: &[ParticleSpec],
    dr: &DualRamp,
    seed: u32,
    time_s: f32,
    anchor_cx: f32,
    anchor_cy: f32,
    anchor_r: f32,
) {
    if particles.is_empty() { return; }

    // Keep particle center & radius anchored to the stable rest pose so rotating/breathing
    // forms NEVER cause particles to jerk or teleport!
    let (mut min_x, mut max_x, mut min_y, mut max_y, mut count_hit) = (lw, 0usize, lh, 0usize, 0usize);
    for y in 1..(lh - 1) {
        for x in 1..(lw - 1) {
            if hit[y * lw + x] {
                count_hit += 1;
                min_x = min_x.min(x); max_x = max_x.max(x);
                min_y = min_y.min(y); max_y = max_y.max(y);
            }
        }
    }

    let cx = anchor_cx;
    let cy = anchor_cy;
    let subj_r = anchor_r.max(18.0);

    for (pi, pspec) in particles.iter().enumerate() {
        let pseed = seed.wrapping_add((pi as u32 + 1).wrapping_mul(4999));
        match pspec {
            ParticleSpec::WhirlStipple { arms, density, twist, inner_vortex, speed } => {
                let n_arms = (*arms).clamp(2, 8) as f32;
                let dens = density.clamp(0.2, 2.2);
                let tw = twist.clamp(0.5, 6.0);
                let spd = speed.clamp(-3.0, 3.0);
                // Calmer default rotation (0.42 rad/s instead of 1.45) + per-card speed & direction!
                let rot_t = -time_s * 0.42 * spd;
                let flow_t = time_s * 0.36 * spd;
                for y in 0..lh {
                    for x in 0..lw {
                        let idx = y * lw + x;
                        if hit[idx] { continue; }
                        let dx = x as f32 - cx;
                        let dy = y as f32 - cy;
                        let r = dx.hypot(dy);
                        let rn = r / subj_r;
                        if rn > 1.48 || (!*inner_vortex && rn < 0.55) { continue; }
                        let ang = dy.atan2(dx);
                        let spiral_phase = (ang + rot_t) * n_arms + (r.max(3.0).ln()) * tw * 2.2 + flow_t + (pseed as f32 * 0.13);
                        let arm_val = (spiral_phase.cos() * 0.5 + 0.5).powf(2.6);
                        let inner_env = if *inner_vortex { (1.0 - ((rn - 0.38) / 0.28).abs()).clamp(0.0, 1.0) * 1.15 } else { 0.0 };
                        let outer_env = (1.0 - ((rn - 1.06) / 0.36).abs()).clamp(0.0, 1.0) * 0.85;
                        let prob = arm_val * inner_env.max(outer_env) * 0.62 * dens;
                        let sa = -rot_t * 0.55;
                        let rx = (dx * sa.cos() - dy * sa.sin() + cx).round() as u32;
                        let ry = (dx * sa.sin() + dy * sa.cos() + cy).round() as u32;
                        let hval = hash21_u32(rx, ry, pseed + 19);
                        if hval < prob {
                            let ramp = dr.at(x, y, lw, lh);
                            buf[idx] = if hval < prob * 0.42 { ramp.c4 } else { ramp.c3 };
                        }
                    }
                }
            }
            ParticleSpec::RisingSpores { count, max_size, rise, filaments, speed } => {
                let n = (*count).clamp(3, 24) as usize;
                let max_sz = (*max_size).clamp(2, 6) as i32;
                let rise_mul = rise.clamp(0.4, 1.8);
                let spd_mul = speed.clamp(-3.0, 3.0);
                // Stable horizontal columns (independent of per-frame hit bbox!) so spores never jump sideways
                let top_span_x0 = lw as f32 * 0.26;
                let top_span_x1 = lw as f32 * 0.74;
                let base_start_y = (anchor_cy - anchor_r * 0.12).clamp(lh as f32 * 0.38, lh as f32 * 0.72) as i32;
                for i in 0..n {
                    let fi = i as f32 / n as f32;
                    let target_x = top_span_x0 + (fi + (rng_f32(pseed + 7, i as u32) - 0.5) * 0.08).clamp(0.05, 0.95) * (top_span_x1 - top_span_x0);
                    let px = target_x.round() as i32;
                    let start_y = base_start_y + ((rng_f32(pseed + 13, i as u32) - 0.5) * 14.0).round() as i32;
                    let full_sz = (2 + (rng_f32(pseed + 31, i as u32) * (max_sz - 1) as f32).round() as i32).clamp(2, max_sz);
                    let exit_y = -(max_sz as f32 + 12.0);
                    let full_span = ((start_y as f32 - exit_y) * rise_mul.clamp(0.75, 1.35)).max(32.0);
                    // Continuous from t=0 -> t>0: base_phase places spores nicely across visible top space,
                    // then animates smoothly all the way past y=0 offscreen before budding organically at start_y!
                    let max_vis_phase = ((start_y as f32 - 8.0) / full_span).clamp(0.45, 0.84);
                    let base_phase = 0.14 + (max_vis_phase - 0.14) * rng_f32(pseed + 19, i as u32);
                    let rate = (0.11 + 0.10 * rng_f32(pseed + 47, i as u32)) * spd_mul;
                    let phase = (base_phase + time_s * rate).rem_euclid(1.0);
                    let sz = if phase < 0.08 {
                        ((full_sz as f32) * (phase / 0.08)).ceil().max(1.0) as i32
                    } else {
                        full_sz
                    };
                    let spore_y = (start_y as f32 - phase * full_span).round() as i32;
                    let ramp = dr.at(px.clamp(0, lw as i32 - 1) as usize, spore_y.clamp(0, lh as i32 - 1) as usize, lw, lh);
                    if *filaments {
                        let fy_start = (spore_y + sz / 2 + 2).max(0);
                        let tail_len = (36.0 + 26.0 * rise_mul) as i32;
                        let tail_cap = (spore_y + tail_len).min(start_y - 1);
                        if fy_start < tail_cap {
                            let span = (tail_cap - fy_start).max(1) as f32;
                            for fy in fy_start..tail_cap {
                                let rel = fy - spore_y; // rides smoothly upward with each spore!
                                let t = (fy - fy_start) as f32 / span;
                                if (rel.rem_euclid(3) == 0 || (rel.rem_euclid(2) == 0 && t < 0.35)) && (fy as usize) < lh {
                                    let idx = (fy as usize) * lw + (px as usize);
                                    if !hit[idx] { buf[idx] = scale3(ramp.c3, (1.0 - t * 0.65).clamp(0.22, 0.85)); }
                                }
                            }
                        }
                    }
                    let style = i % 3;
                    let half = sz / 2;
                    for dy in -half..(sz - half) {
                        for dx in -half..(sz - half) {
                            let on_border = dx == -half || dy == -half || dx == sz - half - 1 || dy == sz - half - 1;
                            let checker = ((dx + dy) & 1) == 0;
                            let col = match style {
                                0 => if checker { ramp.glow } else { scale3(ramp.c1, 0.8) },
                                1 => if on_border && !checker { ramp.c4 } else { [242.0, 246.0, 238.0] },
                                _ => if on_border { ramp.glow } else if dx == 0 && dy == 0 { [244.0, 248.0, 242.0] } else { [8.0, 12.0, 10.0] },
                            };
                            set_px(buf, lw, lh, px + dx, spore_y + dy, col);
                        }
                    }
                    set_px(buf, lw, lh, px + if i % 2 == 0 { sz + 2 } else { -(sz + 2) }, spore_y + 3, ramp.glow);
                }
            }
            ParticleSpec::EmberSparks { count, angle_deg, intensity, speed } => {
                let n = (*count).clamp(4, 48) as usize;
                let rad = angle_deg.to_radians();
                let (vx, vy) = (rad.cos(), rad.sin());
                let inten = intensity.clamp(0.3, 1.8);
                let spd = speed.clamp(-3.0, 3.0);
                for i in 0..n {
                    // Stable deterministic angular anchor around subject (zero edge-index teleporting!)
                    let ang = (i as f32 / n as f32) * 2.0 * PI + rng_f32(pseed + 11, i as u32) * 0.45;
                    let r_start = subj_r * (0.48 + 0.50 * rng_f32(pseed + 17, i as u32));
                    let ex = (cx + ang.cos() * r_start).clamp(4.0, lw as f32 - 5.0);
                    let ey = (cy + ang.sin() * r_start * 0.85).clamp(4.0, lh as f32 - 5.0);
                    let base_d = rng_f32(pseed + 23, i as u32);
                    let anim_d = (base_d + time_s * (0.36 + 0.28 * rng_f32(pseed + 61, i as u32)) * spd).rem_euclid(1.0);
                    let dist0 = 2.0 + anim_d * 24.0;
                    let len = (3.0 + rng_f32(pseed + 37, i as u32) * 8.0 * inten) as i32;
                    let sx0 = ex + vx * dist0;
                    let sy0 = ey + vy * dist0;
                    let ramp = dr.at(ex as usize, ey as usize, lw, lh);
                    for s in 0..len {
                        let t = s as f32 / len.max(1) as f32;
                        let px = (sx0 + vx * s as f32).round() as i32;
                        let py = (sy0 + vy * s as f32).round() as i32;
                        if px >= 1 && py >= 1 && (px as usize) < lw - 1 && (py as usize) < lh - 1 {
                            let idx = (py as usize) * lw + (px as usize);
                            if !hit[idx] {
                                buf[idx] = if s == 0 { [252.0, 232.0, 206.0] } else if t < 0.45 { ramp.glow } else if (s & 1) == 0 { ramp.c3 } else { continue; };
                            }
                        }
                    }
                }
            }
            ParticleSpec::GildedMotes { count, orbit_r, intensity, speed } => {
                let n = (*count).clamp(4, 36) as usize;
                let r_orb = subj_r * (0.82 + orbit_r.clamp(0.15, 0.85));
                let inten = intensity.clamp(0.3, 1.8);
                let spd = speed.clamp(-3.0, 3.0);
                for s in 0..120 {
                    if s % 3 != 0 { continue; }
                    let a = (s as f32 / 120.0) * 2.0 * PI + time_s * 0.24 * spd;
                    let px = (cx + a.cos() * r_orb * 1.15).round() as i32;
                    let py = (cy + a.sin() * r_orb * 0.72).round() as i32;
                    if px >= 1 && py >= 1 && (px as usize) < lw - 1 && (py as usize) < lh - 1 {
                        let idx = (py as usize) * lw + (px as usize);
                        if !hit[idx] { buf[idx] = scale3(dr.at(px as usize, py as usize, lw, lh).c3, 0.55 * inten); }
                    }
                }
                for i in 0..n {
                    let a = (i as f32 / n as f32) * 2.0 * PI + rng_f32(pseed + 5, i as u32) * 0.5 + time_s * 0.18 * spd;
                    let rr = r_orb * (0.78 + rng_f32(pseed + 17, i as u32) * 0.58);
                    let px = (cx + a.cos() * rr * 1.15).round() as i32;
                    let py = (cy + a.sin() * rr * 0.85).round() as i32;
                    if px < 3 || py < 3 || (px as usize) >= lw - 3 || (py as usize) >= lh - 3 || hit[(py as usize) * lw + (px as usize)] { continue; }
                    let ramp = dr.at(px as usize, py as usize, lw, lh);
                    let pulse = (time_s * 2.2 * spd.abs().max(0.4) + i as f32 * 1.7).sin();
                    let big = rng_f32(pseed + 29, i as u32) > 0.55 || pulse > 0.65;
                    set_px(buf, lw, lh, px, py, [252.0, 245.0, 224.0]);
                    if big {
                        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] { set_px(buf, lw, lh, px + dx, py + dy, ramp.glow); }
                        if rng_f32(pseed + 41, i as u32) > 0.65 {
                            for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] { set_px(buf, lw, lh, px + dx, py + dy, scale3(ramp.c3, 0.75)); }
                        }
                    }
                }
            }
            ParticleSpec::DataRain { density, block_size, speed } => {
                let count = (14.0 * density.clamp(0.3, 2.2)) as usize;
                let bsz = (*block_size).clamp(2, 5) as i32;
                let drift = (time_s * 12.0 * speed.clamp(-3.0, 3.0)).floor() as i32;
                for i in 0..count {
                    let a = (i as f32 / count.max(1) as f32) * 2.0 * PI + rng_f32(pseed + 3, i as u32) * 0.4;
                    let rr = subj_r * (0.85 + rng_f32(pseed + 13, i as u32) * 0.62);
                    let px = (cx + a.cos() * rr * 1.25).round() as i32;
                    let raw_py = (cy + a.sin() * rr * 0.85).round() as i32;
                    let py = if i % 3 == 0 { raw_py } else { (raw_py + drift).rem_euclid(lh as i32 - 8) + 4 };
                    if px < 4 || py < 4 || (px as usize) >= lw - 4 || (py as usize) >= lh - 4 || hit[(py as usize) * lw + (px as usize)] { continue; }
                    let ramp = dr.at(px as usize, py as usize, lw, lh);
                    if i % 3 == 0 {
                        for dy in 0..bsz { for dx in 0..bsz { if dx == 0 || dy == 0 || dx == bsz - 1 || dy == bsz - 1 { set_px(buf, lw, lh, px + dx, py + dy, ramp.glow); } } }
                    } else {
                        let len = 4 + (i % 6) as i32;
                        for k in 0..len { if (k & 1) == 0 { set_px(buf, lw, lh, px, py + k, if k == 0 { ramp.glow } else { scale3(ramp.c3, 0.75) }); } }
                    }
                }
            }
            ParticleSpec::OrbitShards { count, radius, tilt_deg, speed } => {
                let n = (*count).clamp(3, 20) as usize;
                let r_orb = subj_r * (0.78 + radius.clamp(0.15, 0.85));
                let tilt = tilt_deg.to_radians();
                let (ct, st) = (tilt.cos(), tilt.sin());
                let spd = speed.clamp(-3.0, 3.0);
                for i in 0..n {
                    let a = (i as f32 / n as f32) * 2.0 * PI + rng_f32(pseed + 9, i as u32) * 0.35 + time_s * 0.65 * spd;
                    let lx = a.cos() * r_orb * 1.25;
                    let ly = a.sin() * r_orb * 0.45;
                    let px = (cx + lx * ct - ly * st).round() as i32;
                    let py = (cy + lx * st + ly * ct).round() as i32;
                    if a.sin() <= 0.0 && px >= 0 && py >= 0 && (px as usize) < lw && (py as usize) < lh && hit[(py as usize) * lw + (px as usize)] { continue; }
                    let ramp = dr.at(px.clamp(0, lw as i32 - 1) as usize, py.clamp(0, lh as i32 - 1) as usize, lw, lh);
                    let rad = 2 + (i % 2) as i32;
                    for dy in -rad..=rad {
                        for dx in -rad..=rad {
                            if dx.abs() + dy.abs() <= rad {
                                set_px(buf, lw, lh, px + dx, py + dy, if dx + dy < 0 { ramp.c4 } else if dx == 0 && dy == 0 { ramp.glow } else { ramp.c2 });
                            }
                        }
                    }
                }
            }
            // NEW SHIELD SIGNATURE: Incoming dashed rays stopping at shield edge & reflecting as chevrons!
            ParticleSpec::DeflectRays { count, intensity, speed } => {
                let n = (*count).clamp(4, 16) as usize;
                let inten = intensity.clamp(0.3, 1.8);
                let spd = speed.clamp(-3.0, 3.0);
                for i in 0..n {
                    let phase = (time_s * 8.5 * spd + i as f32 * 0.37).floor() as i32;
                    let side_l = (i % 2) == 0;
                    let frac = (i / 2) as f32 / n.div_ceil(2).max(1) as f32;
                    let start_x = if side_l { 8.0 } else { lw as f32 - 9.0 };
                    // Keep rays aimed inside the shield flanks so gentle hover never flickers rays off top/bottom tips
                    let start_y = lh as f32 * 0.24 + frac * (lh as f32 * 0.52) + (rng_f32(pseed + 13, i as u32) - 0.5) * 6.0;
                    let dx = if side_l { 1.0 } else { -1.0 };
                    let dy = (cy - start_y) * 0.004;
                    let mut x = start_x;
                    let mut y = start_y;
                    let mut hit_x = x;
                    let mut hit_y = y;
                    let mut struck = false;
                    for s in 0..110 {
                        let ix = x.round() as i32;
                        let iy = y.round() as i32;
                        if ix < 2 || iy < 2 || (ix as usize) >= lw - 2 || (iy as usize) >= lh - 2 { break; }
                        if hit[(iy as usize) * lw + (ix as usize)] {
                            struck = true;
                            break;
                        }
                        hit_x = x; hit_y = y;
                        if ((s - phase).rem_euclid(5)) < 2 {
                            let ramp = dr.at(ix as usize, iy as usize, lw, lh);
                            buf[(iy as usize) * lw + (ix as usize)] = scale3(ramp.c3, 0.72 * inten);
                        }
                        x += dx; y += dy;
                    }
                    if struck {
                        let hx = (hit_x - dx * 2.0).round() as i32;
                        let hy = (hit_y - dy * 2.0).round() as i32;
                        let ramp = dr.at(hx.clamp(0, lw as i32 - 1) as usize, hy.clamp(0, lh as i32 - 1) as usize, lw, lh);
                        // Bright impact spark + deflected 45° rebound chevron!
                        set_px(buf, lw, lh, hx, hy, [252.0, 246.0, 224.0]);
                        for k in 1..=5 {
                            let rx = hx - (dx as i32) * k;
                            set_px(buf, lw, lh, rx, hy - k, if k <= 2 { ramp.glow } else { ramp.c3 });
                            set_px(buf, lw, lh, rx, hy + k, if k <= 2 { ramp.glow } else { ramp.c3 });
                        }
                    }
                }
            }
            // NEW COBALT SIGNATURE: Precision architectural dimension lines, arrowheads & ruler ticks!
            ParticleSpec::BlueprintTicks { density } => {
                if count_hit == 0 { continue; }
                let pad_x = (min_x.saturating_sub(10)).max(6);
                let pad_x2 = (max_x + 10).min(lw - 7);
                let pad_y = (min_y.saturating_sub(8)).max(6);
                let pad_y2 = (max_y + 8).min(lh - 7);
                let step = (10.0 / density.clamp(0.4, 2.0)).round().max(5.0) as usize;

                // Top horizontal dimension ruler + end ticks
                for x in pad_x..=pad_x2 {
                    let ramp = dr.at(x, pad_y, lw, lh);
                    if (x % 3) != 0 { set_px(buf, lw, lh, x as i32, pad_y as i32, scale3(ramp.c3, 0.75)); }
                    if (x - pad_x) % step == 0 {
                        set_px(buf, lw, lh, x as i32, pad_y as i32 - 2, ramp.glow);
                        set_px(buf, lw, lh, x as i32, pad_y as i32 - 1, ramp.c3);
                    }
                }
                // Right vertical dimension caliper + end caps
                for y in pad_y..=pad_y2 {
                    let ramp = dr.at(pad_x2, y, lw, lh);
                    if (y % 3) != 0 { set_px(buf, lw, lh, pad_x2 as i32, y as i32, scale3(ramp.c3, 0.75)); }
                    if (y - pad_y) % step == 0 {
                        set_px(buf, lw, lh, pad_x2 as i32 + 2, y as i32, ramp.glow);
                        set_px(buf, lw, lh, pad_x2 as i32 + 1, y as i32, ramp.c3);
                    }
                }
                // Corner crosshair markers
                for &(mx, my) in &[(pad_x as i32, pad_y as i32), (pad_x2 as i32, pad_y as i32), (pad_x2 as i32, pad_y2 as i32)] {
                    let ramp = dr.at(mx as usize, my as usize, lw, lh);
                    for k in -2..=2 {
                        set_px(buf, lw, lh, mx + k, my, ramp.glow);
                        set_px(buf, lw, lh, mx, my + k, ramp.glow);
                    }
                }
            }
        }
    }
}

/// ============================================================================
/// STAGE 6: PIXEL-ART POST-FX & APERTURE CORNER FRAMING
/// ============================================================================
#[allow(clippy::too_many_arguments)]
fn apply_post_fx(
    buf: &mut [[f32; 3]],
    hit: &[bool],
    lw: usize,
    lh: usize,
    fx_list: &[PostFxSpec],
    dr: &DualRamp,
    seed: u32,
    time_s: f32,
) {
    for (fi, fx) in fx_list.iter().enumerate() {
        let fseed = seed.wrapping_add((fi as u32 + 1).wrapping_mul(9137));
        match fx {
            PostFxSpec::DitherHalo { radius, intensity } => {
                let rad = radius.clamp(2.0, 22.0).round() as i32;
                let inten = intensity.clamp(0.1, 1.5);
                let mut dist = vec![999.0f32; lw * lh];
                for i in 0..(lw * lh) { if hit[i] { dist[i] = 0.0; } }
                for y in 1..lh {
                    for x in 1..lw {
                        let i = y * lw + x;
                        dist[i] = dist[i].min(dist[i - 1] + 1.0).min(dist[i - lw] + 1.0).min(dist[i - lw - 1] + 1.414);
                    }
                }
                for y in (0..(lh - 1)).rev() {
                    for x in (0..(lw - 1)).rev() {
                        let i = y * lw + x;
                        dist[i] = dist[i].min(dist[i + 1] + 1.0).min(dist[i + lw] + 1.0).min(dist[i + lw + 1] + 1.414);
                    }
                }
                let rf = rad as f32;
                for y in 0..lh {
                    for x in 0..lw {
                        let i = y * lw + x;
                        let d = dist[i];
                        if d > 0.5 && d <= rf {
                            let t = (1.0 - d / rf).powf(1.8) * 0.58 * inten;
                            if t > bayer(x, y) {
                                let ramp = dr.at(x, y, lw, lh);
                                let hc = if d < rf * 0.35 { scale3(ramp.c3, 0.72) } else { scale3(ramp.c2, 0.55) };
                                buf[i] = [buf[i][0].max(hc[0]), buf[i][1].max(hc[1]), buf[i][2].max(hc[2])];
                            }
                        }
                    }
                }
            }
            PostFxSpec::ScanGlitch { bands, shift_px } => {
                let nb = (*bands).clamp(1, 16);
                let max_sh = (*shift_px).clamp(1, 18);
                // Keep scanline glitch bands anchored stably from seed (gentle smooth sway, never random 3Hz pops!)
                let snapshot = buf.to_vec();
                for b in 0..nb {
                    let y0 = (rng_f32(fseed + 11, b) * (lh.saturating_sub(8)) as f32) as usize;
                    let bh = 1 + (rng_f32(fseed + 23, b) * 3.0) as usize;
                    let dir = if rng_f32(fseed + 37, b) > 0.5 { 1.0f32 } else { -1.0f32 };
                    let base_sh = 1.0 + rng_f32(fseed + 53, b) * max_sh as f32;
                    let sway = 1.0 + 0.25 * (time_s * 1.4 + b as f32 * 1.9).sin();
                    let sh = (dir * base_sh * sway).round() as i32;
                    for y in y0..(y0 + bh).min(lh) {
                        for x in 0..lw {
                            let sx = (x as i32 - sh).clamp(0, lw as i32 - 1) as usize;
                            buf[y * lw + x] = snapshot[y * lw + sx];
                        }
                    }
                }
            }
            PostFxSpec::ChromaticEcho { dx, dy } => {
                let ox = (*dx).clamp(-6, 6);
                let oy = (*dy).clamp(-6, 6);
                for y in 0..lh {
                    for x in 0..lw {
                        let i = y * lw + x;
                        if hit[i] { continue; }
                        let sx = x as i32 - ox;
                        let sy = y as i32 - oy;
                        if sx >= 0 && sy >= 0 && (sx as usize) < lw && (sy as usize) < lh
                            && hit[(sy as usize) * lw + (sx as usize)] && ((x + y) & 1) == 0 {
                                buf[i] = scale3(dr.at(x, y, lw, lh).glow, 0.58);
                            }
                    }
                }
            }
            PostFxSpec::SlashGash { y, slope, thickness } => {
                let yc_base = y.clamp(0.15, 0.85) * lh as f32;
                let th = thickness.clamp(1.0, 6.0);
                for py in 0..lh {
                    for px in 0..lw {
                        let u = px as f32 / lw as f32;
                        if !(0.08..=0.92).contains(&u) { continue; }
                        let env = ((u - 0.08) / 0.84 * PI).sin().powf(0.8);
                        let local_th = th * env;
                        let yc = yc_base + (px as f32 - lw as f32 * 0.5) * slope;
                        let dy = (py as f32 - yc).abs();
                        let i = py * lw + px;
                        let ramp = dr.at(px, py, lw, lh);
                        if dy < local_th * 0.38 { buf[i] = [252.0, 236.0, 218.0]; }
                        else if dy < local_th * 0.95 { buf[i] = ramp.glow; }
                        else if dy < local_th * 1.85 && bayer(px, py) < 0.45 { buf[i] = ramp.c3; }
                    }
                }
            }
            PostFxSpec::DitherVignette { strength } => {
                let st = strength.clamp(0.0, 1.2);
                let cx = lw as f32 * 0.5;
                let cy = lh as f32 * 0.5;
                for y in 0..lh {
                    for x in 0..lw {
                        let r = ((x as f32 - cx) / cx).hypot((y as f32 - cy) / cy);
                        if r > 0.78 {
                            let v = ((r - 0.78) / 0.52 * st).clamp(0.0, 0.92);
                            if v > bayer(x, y) { buf[y * lw + x] = scale3(buf[y * lw + x], 0.32); }
                        }
                    }
                }
            }
            PostFxSpec::CornerFraming { style, density } => {
                let dens = density.clamp(0.3, 1.8);
                match style.as_str() {
                    "spore_debris" => {
                        let clusters = (14.0 * dens) as usize;
                        for &(corner_x, corner_y, sx, sy) in &[(0i32, 0i32, 1i32, 1i32), (lw as i32 - 1, lh as i32 - 1, -1i32, -1i32)] {
                            let ramp = dr.at(corner_x as usize, corner_y as usize, lw, lh);
                            for k in 0..clusters {
                                let t = k as f32 / clusters.max(1) as f32;
                                let rx = (rng_f32(fseed + 13, k as u32) * 34.0 * (1.0 - t * 0.45)) as i32;
                                let ry = (rng_f32(fseed + 29, k as u32) * 28.0 * (0.25 + t * 0.85)) as i32;
                                if rx + ry > 36 { continue; }
                                let bx = corner_x + sx * (2 + rx);
                                let by = corner_y + sy * (2 + ry);
                                let sz = if k % 3 == 0 { 4 } else if k % 2 == 0 { 3 } else { 2 };
                                let hollow = sz >= 3 && (k % 2 == 0);
                                let col = if k % 5 == 0 { ramp.c3 } else { ramp.c2 };
                                for dy in 0..sz {
                                    for dx in 0..sz {
                                        let px = bx + sx * dx;
                                        let py = by + sy * dy;
                                        if px >= 0 && py >= 0 && (px as usize) < lw && (py as usize) < lh && !hit[(py as usize) * lw + (px as usize)]
                                            && (!hollow || dx == 0 || dy == 0 || dx == sz - 1 || dy == sz - 1) {
                                                buf[(py as usize) * lw + (px as usize)] = col;
                                            }
                                    }
                                }
                            }
                        }
                    }
                    "hollow_notches" => {
                        for side in 0..4 {
                            let nticks = (4.0 * dens) as u32;
                            for k in 0..nticks {
                                let frac = 0.08 + rng_f32(fseed + side * 31, k) * 0.84;
                                let len = 4 + (rng_f32(fseed + side * 47, k) * 9.0) as i32;
                                let th = 2 + (k % 2) as i32;
                                match side {
                                    0 => { let x0 = (frac * lw as f32) as i32; let col = dr.at(x0.clamp(0, lw as i32 - 1) as usize, 0, lw, lh).c3; for dy in 0..th { for dx in 0..len { set_px(buf, lw, lh, x0 + dx, dy, col); } } }
                                    1 => { let x0 = (frac * lw as f32) as i32; let col = dr.at(x0.clamp(0, lw as i32 - 1) as usize, lh - 1, lw, lh).c3; for dy in 0..th { for dx in 0..len { set_px(buf, lw, lh, x0 + dx, lh as i32 - 1 - dy, col); } } }
                                    2 => { let y0 = (frac * lh as f32) as i32; let col = dr.at(0, y0.clamp(0, lh as i32 - 1) as usize, lw, lh).c3; for dx in 0..th { for dy in 0..len { set_px(buf, lw, lh, dx, y0 + dy, col); } } }
                                    _ => { let y0 = (frac * lh as f32) as i32; let col = dr.at(lw - 1, y0.clamp(0, lh as i32 - 1) as usize, lw, lh).c3; for dx in 0..th { for dy in 0..len { set_px(buf, lw, lh, lw as i32 - 1 - dx, y0 + dy, col); } } }
                                }
                            }
                        }
                    }
                    "reticle" => {
                        let arm = (10.0 * dens).round() as i32;
                        for &(cx0, cy0, sx, sy) in &[(4, 4, 1, 1), (lw as i32 - 5, 4, -1, 1), (4, lh as i32 - 5, 1, -1), (lw as i32 - 5, lh as i32 - 5, -1, -1)] {
                            let ramp = dr.at(cx0 as usize, cy0 as usize, lw, lh);
                            let col = scale3(ramp.glow, 0.72);
                            for k in 0..arm { set_px(buf, lw, lh, cx0 + sx * k, cy0, col); set_px(buf, lw, lh, cx0, cy0 + sy * k, col); }
                            set_px(buf, lw, lh, cx0 + sx * 3, cy0 + sy * 3, ramp.c4);
                        }
                    }
                    "cathedral_brackets" => {
                        for &(cx0, cy0, sx, sy) in &[(3, 3, 1, 1), (lw as i32 - 4, 3, -1, 1), (3, lh as i32 - 4, 1, -1), (lw as i32 - 4, lh as i32 - 4, -1, -1)] {
                            let ramp = dr.at(cx0 as usize, cy0 as usize, lw, lh);
                            for k in 0..12 { set_px(buf, lw, lh, cx0 + sx * k, cy0, ramp.c3); set_px(buf, lw, lh, cx0, cy0 + sy * k, ramp.c3); }
                            for k in 0..6 { set_px(buf, lw, lh, cx0 + sx * (2 + k), cy0 + sy * 2, ramp.c2); set_px(buf, lw, lh, cx0 + sx * 2, cy0 + sy * (2 + k), ramp.c2); }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// ============================================================================
/// MAIN 6-STAGE PORTRAIT RENDERER (Supports Arbitrary-Angle Fusion, 2.5D Clean
/// Surface Paradigms, Multi-Layer 3D Meshes, 10 Shaders, & Live Animation!)
/// ============================================================================
#[allow(clippy::too_many_arguments)]
pub fn render_portrait_v2_seam(
    recipe: &PortraitRecipe,
    w: usize,
    h: usize,
    pal1: &ColorPalette,
    pal2: Option<&ColorPalette>,
    seam_spec: FusionSplitSpec,
    tilt: [f32; 2],
    time_s: f32,
    max_stage: u8,
) -> Vec<[f32; 3]> {
    let base_recipe = recipe;
    let has_time_mods = !recipe.time_mods.is_empty();
    let eval_rec = recipe.evaluate_at(time_s);
    let recipe = &eval_rec;

    let pscale = recipe.pixel_scale.clamp(1, 4) as usize;
    let lw = (w / pscale).max(32);
    let lh = (h / pscale).max(32);

    let r1 = build_ramp(pal1, recipe.material.tone);
    let r2 = pal2.map(|p| build_ramp(p, recipe.material.tone)).unwrap_or(r1);
    let dr = DualRamp {
        r1,
        r2,
        is_dual: pal2.is_some(),
        seam: FusionSeam::new(seam_spec),
    };

    let mut lbuf = vec![[0.0f32; 3]; lw * lh];
    let mut zbuf = vec![1e9f32; lw * lh];
    let mut hit = vec![false; lw * lh];
    let mut feat_mask = vec![false; lw * lh];

    // ---- STAGE 1: BACKGROUND ----
    render_background(&mut lbuf, lw, lh, &recipe.background, &dr, recipe.seed, time_s);

    // ---- STAGE 2, 3, 4: CLEAN SURFACE PARADIGMS OR 3D MESH PIPELINE ----
    if max_stage >= 2 {
        let la = recipe.material.light_angle.to_radians();
        let key_light = norm3([la.cos() * 0.74, -la.sin() * 0.74, 0.67]);
        let light_2d = [la.cos(), la.sin()];
        let flat_preview = max_stage < 4;
        let mat = &recipe.material;
        let contrast = mat.contrast.clamp(0.5, 2.0);
        let spread = mat.dither_spread.clamp(0.15, 1.5);

        if is_surface_paradigm(recipe.form.archetype) {
            // --- NEW CLEAN / NON-JAGGED 2.5D SURFACE PARADIGM PATH ---
            let mut surf = SurfaceBuf::new(lw, lh);
            render_surface_paradigm(
                &mut surf,
                &recipe.form,
                &recipe.deformers,
                recipe.seed,
                tilt,
                time_s,
                max_stage >= 3,
            );

            for py in 0..lh {
                for px in 0..lw {
                    let i = py * lw + px;
                    // Optical/blueprint crisp linework (even outside solid `hit`!)
                    if surf.line_ink[i] > 0.01 && !surf.hit[i] {
                        let ramp = dr.at(px, py, lw, lh);
                        let li = surf.line_ink[i];
                        lbuf[i] = if li > 0.72 { ramp.c4 } else if li > 0.45 { ramp.c3 } else { scale3(ramp.c2, 0.82) };
                    }
                    if !surf.hit[i] { continue; }
                    hit[i] = true;
                    zbuf[i] = surf.z[i];
                    feat_mask[i] = surf.crease[i];

                    let side = dr.side(px, py, lw, lh);
                    let ramp = if side == 1 { &dr.r2 } else { &dr.r1 };
                    let nm = surf.normal[i];
                    let ndotl = dot3(nm, key_light).max(0.0);
                    let rim_n = (1.0 - nm[2].abs()).powf(2.0);
                    let mut lum = (0.08 + ndotl * 0.82 + rim_n * 0.14).clamp(0.0, 1.0);
                    lum = ((lum - 0.45) * contrast + 0.45).clamp(0.02, 0.98);
                    if surf.role[i] == PartRole::DarkSolid { lum *= 0.48; }
                    else if surf.role[i] == PartRole::Glow { lum = 1.0; }

                    // Crisp 1-cell edge-detected beveled Fusion seam inside portrait!
                    let on_seam = dr.is_seam_edge(px, py, lw, lh);
                    lbuf[i] = if on_seam && !flat_preview {
                        if side == 1 { dr.r2.c4 } else { [8.0, 8.0, 12.0] }
                    } else if surf.line_ink[i] > 0.20 && !flat_preview {
                        let li = surf.line_ink[i];
                        if surf.role[i] == PartRole::Glow { ramp.glow } else if li > 0.65 { ramp.c4 } else { ramp.c3 }
                    } else if flat_preview {
                        if surf.crease[i] { ramp.c4 } else { mix3(ramp.c1, ramp.c3, lum) }
                    } else {
                        shade_cell(px, py, lum, surf.z[i], ndotl, nm, surf.flow[i], surf.inside_d[i], surf.role[i], mat.shader, spread, recipe.seed, time_s, ramp)
                    };
                }
            }
        } else {
            // --- 3D MESH PIPELINE (supports multi-layer + Smooth & Faceted archetypes) ---
            let (mut mesh, static_layers) = build_form_mesh_layered(&recipe.form, recipe.seed);
            if max_stage >= 3 {
                apply_deformers(&mut mesh, &recipe.deformers, recipe.seed);
            }
            mesh.tris.extend(static_layers.tris);
            mesh.segs.extend(static_layers.segs);

            if !mesh.tris.is_empty() || !mesh.segs.is_empty() {
                let (base_rot, cam_dist) = camera_params(recipe.form.camera);
                // Freeze camera normalization (center, norm_scale, bcx, bcy, fit) to the t=0 rest pose
                // so rotating/tilting/animating NEVER causes zoom-pumping or sideways bbox jumps!
                let base_cam_rot = [
                    base_rot[0] + base_recipe.form.pitch,
                    base_rot[1] + base_recipe.form.yaw,
                    base_rot[2] + base_recipe.form.roll,
                ];
                let r_base = rot_mat(base_cam_rot);

                let (idle_yaw, idle_pitch) = if time_s == 0.0 || has_time_mods {
                    (0.0, 0.0)
                } else {
                    ((time_s * 0.55).sin() * 2.8, (time_s * 0.42).cos() * 1.6)
                };
                let cam_rot = [
                    base_rot[0] + recipe.form.pitch + tilt[1] * 10.0 + idle_pitch,
                    base_rot[1] + recipe.form.yaw + tilt[0] * 12.0 + idle_yaw,
                    base_rot[2] + recipe.form.roll,
                ];
                let r_cam = rot_mat(cam_rot);

                // Compute stable model-space center & scale from rest mesh when animated
                let rest_mesh = if time_s != 0.0 && has_time_mods {
                    let (mut rm, rs) = build_form_mesh_layered(&base_recipe.form, base_recipe.seed);
                    if max_stage >= 3 {
                        apply_deformers(&mut rm, &base_recipe.deformers, base_recipe.seed);
                    }
                    rm.tris.extend(rs.tris);
                    rm.segs.extend(rs.segs);
                    Some(rm)
                } else {
                    None
                };
                let ref_mesh = rest_mesh.as_ref().unwrap_or(&mesh);

                let (mut rmin, mut rmax) = ([1e9f32; 3], [-1e9f32; 3]);
                for t in &ref_mesh.tris {
                    for p in &t.v {
                        let rp = mul_mat(&r_base, *p);
                        for k in 0..3 { rmin[k] = rmin[k].min(rp[k]); rmax[k] = rmax[k].max(rp[k]); }
                    }
                }
                for s in &ref_mesh.segs {
                    for p in [&s.a, &s.b] {
                        let rp = mul_mat(&r_base, *p);
                        for k in 0..3 { rmin[k] = rmin[k].min(rp[k]); rmax[k] = rmax[k].max(rp[k]); }
                    }
                }
                let center_cam_rest = [(rmin[0] + rmax[0]) * 0.5, (rmin[1] + rmax[1]) * 0.5, (rmin[2] + rmax[2]) * 0.5];
                // Compute model-space center so rotation pivots around the object's true center!
                let (mut mmin, mut mmax) = ([1e9f32; 3], [-1e9f32; 3]);
                for t in &ref_mesh.tris { for p in &t.v { for k in 0..3 { mmin[k] = mmin[k].min(p[k]); mmax[k] = mmax[k].max(p[k]); } } }
                for s in &ref_mesh.segs { for p in [&s.a, &s.b] { for k in 0..3 { mmin[k] = mmin[k].min(p[k]); mmax[k] = mmax[k].max(p[k]); } } }
                let m_center = [(mmin[0] + mmax[0]) * 0.5, (mmin[1] + mmax[1]) * 0.5, (mmin[2] + mmax[2]) * 0.5];
                let max_ext = (rmax[0] - rmin[0]).max(rmax[1] - rmin[1]).max(rmax[2] - rmin[2]).max(1e-4);
                let norm_scale = 1.8 / max_ext;

                let project_rest = |p: Vec3| -> (f32, f32, f32) {
                    let rp = mul_mat(&r_base, p);
                    let q = [(rp[0] - center_cam_rest[0]) * norm_scale, (rp[1] - center_cam_rest[1]) * norm_scale, (rp[2] - center_cam_rest[2]) * norm_scale];
                    let z_eye = (cam_dist - q[2]).max(0.4);
                    let persp = cam_dist / z_eye;
                    (q[0] * persp, -q[1] * persp, z_eye)
                };
                let (mut bx0, mut bx1, mut by0, mut by1) = (1e9f32, -1e9f32, 1e9f32, -1e9f32);
                for t in &ref_mesh.tris { for p in &t.v { let (sx, sy, _) = project_rest(*p); bx0 = bx0.min(sx); bx1 = bx1.max(sx); by0 = by0.min(sy); by1 = by1.max(sy); } }
                for s in &ref_mesh.segs { for p in [&s.a, &s.b] { let (sx, sy, _) = project_rest(*p); bx0 = bx0.min(sx); bx1 = bx1.max(sx); by0 = by0.min(sy); by1 = by1.max(sy); } }

                let bw = (bx1 - bx0).max(1e-4);
                let bh = (by1 - by0).max(1e-4);
                let bcx = (bx0 + bx1) * 0.5;
                let bcy = (by0 + by1) * 0.5;
                let fill = recipe.form.fill.clamp(0.35, 0.90);
                let fit = ((lw as f32 * 0.78) / bw).min((lh as f32 * fill) / bh);
                let ox = lw as f32 * 0.5;
                let oy = lh as f32 * (0.51 + recipe.form.offset_y.clamp(-0.25, 0.25));

                let mut cam_tris = Vec::with_capacity(mesh.tris.len());
                let mut cam_segs = Vec::with_capacity(mesh.segs.len());
                let rest_pivot_shift = mul_mat(&r_base, m_center);
                let pivot_delta = [
                    rest_pivot_shift[0] - center_cam_rest[0],
                    rest_pivot_shift[1] - center_cam_rest[1],
                    rest_pivot_shift[2] - center_cam_rest[2],
                ];
                let xform = |p: Vec3| -> Vec3 {
                    let local = [p[0] - m_center[0], p[1] - m_center[1], p[2] - m_center[2]];
                    let rot = mul_mat(&r_cam, local);
                    [rot[0] + pivot_delta[0], rot[1] + pivot_delta[1], rot[2] + pivot_delta[2]]
                };

                for t in &mesh.tris {
                    let v0 = xform(t.v[0]);
                    let v1 = xform(t.v[1]);
                    let v2 = xform(t.v[2]);
                    let nm = norm3(cross3(sub3(v1, v0), sub3(v2, v0)));
                    cam_tris.push(([v0, v1, v2], nm, t.role, t.feature_edge));
                }
                for s in &mesh.segs {
                    cam_segs.push((xform(s.a), xform(s.b)));
                }

                let to_screen = |p: Vec3| -> (f32, f32, f32) {
                    let q = [p[0] * norm_scale, p[1] * norm_scale, p[2] * norm_scale];
                    let z_eye = (cam_dist - q[2]).max(0.4);
                    let persp = cam_dist / z_eye;
                    let (sx, sy) = (q[0] * persp, -q[1] * persp);
                    ((sx - bcx) * fit + ox, (sy - bcy) * fit + oy, z_eye)
                };

                for (v, nm_orig, role, fe) in &cam_tris {
                    let (x0, y0, z0) = to_screen(v[0]);
                    let (mut x1, mut y1, mut z1) = to_screen(v[1]);
                    let (mut x2, mut y2, mut z2) = to_screen(v[2]);
                    let mut fe_local = *fe;

                    let mut area2 = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
                    if area2.abs() < 0.12 { continue; }
                    let mut nm = *nm_orig;
                    if area2 < 0.0 {
                        std::mem::swap(&mut x1, &mut x2);
                        std::mem::swap(&mut y1, &mut y2);
                        std::mem::swap(&mut z1, &mut z2);
                        fe_local.swap(0, 2);
                        area2 = -area2;
                    }
                    if nm[2] < 0.0 { nm = [-nm[0], -nm[1], -nm[2]]; }

                    let minx = x0.min(x1).min(x2).floor().max(0.0) as usize;
                    let maxx = x0.max(x1).max(x2).ceil().min((lw - 1) as f32) as usize;
                    let miny = y0.min(y1).min(y2).floor().max(0.0) as usize;
                    let maxy = y0.max(y1).max(y2).ceil().min((lh - 1) as f32) as usize;
                    if minx > maxx || miny > maxy { continue; }

                    let tri_cx = (x0 + x1 + x2) / 3.0;
                    let tri_cy = (y0 + y1 + y2) / 3.0;
                    let tri_rad = ((x0 - tri_cx).hypot(y0 - tri_cy)
                        .max((x1 - tri_cx).hypot(y1 - tri_cy))
                        .max((x2 - tri_cx).hypot(y2 - tri_cy))).max(4.0);

                    let ndotl = dot3(nm, key_light).max(0.0);
                    let rim_n = (1.0 - nm[2].abs()).powf(2.0);
                    let mut base_lum = (0.06 + ndotl * 0.84 + rim_n * 0.14).clamp(0.0, 1.0);
                    base_lum = ((base_lum - 0.45) * contrast + 0.45).clamp(0.02, 0.98);
                    if *role == PartRole::DarkSolid { base_lum *= 0.52; }
                    else if *role == PartRole::Glow { base_lum = 1.0; }

                    let inv_l0 = 1.0 / (x1 - x0).hypot(y1 - y0).max(1e-5);
                    let inv_l1 = 1.0 / (x2 - x1).hypot(y2 - y1).max(1e-5);
                    let inv_l2 = 1.0 / (x0 - x2).hypot(y0 - y2).max(1e-5);
                    let flow = [-nm[1], nm[0]];

                    for py in miny..=maxy {
                        let fy = py as f32 + 0.5;
                        for px in minx..=maxx {
                            let fx = px as f32 + 0.5;
                            let w0 = ((x1 - fx) * (y2 - fy) - (y1 - fy) * (x2 - fx)) / area2;
                            let w1 = ((x2 - fx) * (y0 - fy) - (y2 - fy) * (x0 - fx)) / area2;
                            let w2 = 1.0 - w0 - w1;
                            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 { continue; }
                            let zz = w0 * z0 + w1 * z1 + w2 * z2;
                            let idx = py * lw + px;
                            if zz >= zbuf[idx] { continue; }

                            let mut is_crease = false;
                            if fe_local[0] && (((y1 - y0) * fx - (x1 - x0) * fy + x1 * y0 - y1 * x0).abs() * inv_l0) < 0.72 { is_crease = true; }
                            if !is_crease && fe_local[1] && (((y2 - y1) * fx - (x2 - x1) * fy + x2 * y1 - y2 * x1).abs() * inv_l1) < 0.72 { is_crease = true; }
                            if !is_crease && fe_local[2] && (((y0 - y2) * fx - (x0 - x2) * fy + x0 * y2 - y0 * x2).abs() * inv_l2) < 0.72 { is_crease = true; }

                            let side = dr.side(px, py, lw, lh);
                            let ramp = if side == 1 { &dr.r2 } else { &dr.r1 };

                            if *role == PartRole::Wire && !flat_preview {
                                if is_crease {
                                    zbuf[idx] = zz;
                                    lbuf[idx] = mix3(ramp.c3, ramp.glow, 0.72);
                                    hit[idx] = true;
                                    feat_mask[idx] = true;
                                } else if bayer(px, py) < 0.14 {
                                    zbuf[idx] = zz;
                                    lbuf[idx] = ramp.c1;
                                    hit[idx] = true;
                                }
                                continue;
                            }

                            let mut lum = base_lum;
                            if mat.facet_gradient && !flat_preview && *role != PartRole::Glow {
                                let gx = (fx - tri_cx) / tri_rad;
                                let gy = (fy - tri_cy) / tri_rad;
                                let grad = (gx * light_2d[0] + gy * light_2d[1]) * 0.22;
                                let z_fade = ((cam_dist - zz) * 0.14).clamp(-0.18, 0.18);
                                lum = (lum + grad + z_fade).clamp(0.0, 0.99);
                            }

                            let on_seam = dr.is_seam_edge(px, py, lw, lh);
                            let col = if on_seam && !flat_preview {
                                if side == 1 { dr.r2.c4 } else { [8.0, 8.0, 12.0] }
                            } else if flat_preview {
                                if is_crease { ramp.c4 } else { mix3(ramp.c1, ramp.c3, base_lum) }
                            } else {
                                shade_cell(px, py, lum, zz, ndotl, nm, flow, 3.0, *role, mat.shader, spread, recipe.seed, time_s, ramp)
                            };

                            zbuf[idx] = zz;
                            lbuf[idx] = col;
                            hit[idx] = true;
                            feat_mask[idx] = is_crease;
                        }
                    }
                }

                // Dual-color aware wireframe segments (fixes single-color wireframe bug!)
                for (a, b) in &cam_segs {
                    let sa = to_screen(*a);
                    let sb = to_screen(*b);
                    draw_line_2d_dual(&mut lbuf, Some(&zbuf), lw, lh, sa.0, sa.1, sa.2, sb.0, sb.1, sb.2, &dr, false);
                }
            }
        }

        // ---- STAGE 4B: SILHOUETTE & CREASE EDGE PASS ----
        if !flat_preview && mat.edge != EdgeStyle::None {
            let orig = lbuf.clone();
            for y in 1..(lh - 1) {
                for x in 1..(lw - 1) {
                    let i = y * lw + x;
                    if !hit[i] { continue; }
                    let ramp = dr.at(x, y, lw, lh);
                    let is_sil = !hit[i - 1] || !hit[i + 1] || !hit[i - lw] || !hit[i + lw];
                    let z_here = zbuf[i];
                    let z_jump = (zbuf[i - 1] - z_here).abs() > 0.22
                        || (zbuf[i + 1] - z_here).abs() > 0.22
                        || (zbuf[i - lw] - z_here).abs() > 0.22
                        || (zbuf[i + lw] - z_here).abs() > 0.22;
                    let is_crease = feat_mask[i];

                    match mat.edge {
                        EdgeStyle::BrightRim => {
                            if is_sil || z_jump { lbuf[i] = ramp.c4; }
                            else if is_crease {
                                let br = (orig[i][0] + orig[i][1] + orig[i][2]) / 3.0;
                                lbuf[i] = if br > 55.0 { ramp.c4 } else { [8.0, 8.0, 12.0] };
                            }
                        }
                        EdgeStyle::DarkInk => {
                            if is_sil {
                                let tl = !hit[i - lw] || !hit[i - 1];
                                lbuf[i] = if tl { ramp.c3 } else { [6.0, 8.0, 8.0] };
                            } else if z_jump || is_crease {
                                lbuf[i] = [6.0, 7.0, 8.0];
                            }
                        }
                        EdgeStyle::DoubleEtch => {
                            if is_sil { lbuf[i] = [6.0, 6.0, 8.0]; }
                            else if is_crease || z_jump { lbuf[i] = ramp.c4; }
                        }
                        EdgeStyle::GlowWire => {
                            if is_sil || z_jump { lbuf[i] = mix3(ramp.c3, ramp.glow, 0.65); }
                            else if is_crease { lbuf[i] = mix3(ramp.c2, ramp.c3, 0.65); }
                        }
                        EdgeStyle::SilhouetteOnly => {
                            if is_sil { lbuf[i] = ramp.c4; }
                        }
                        EdgeStyle::TopBevelOnly => {
                            if is_sil {
                                let tl = !hit[i - lw] || !hit[i - 1];
                                if tl { lbuf[i] = ramp.c4; }
                            }
                        }
                        EdgeStyle::None => {}
                    }
                }
            }
        }
    }

    // ---- STAGE 5: SIGNATURE PARTICLES ----
    if max_stage >= 5 {
        let anchor_cx = lw as f32 * 0.5;
        let anchor_cy = lh as f32 * (0.50 + base_recipe.form.offset_y.clamp(-0.25, 0.25));
        let anchor_r = lh as f32 * 0.45 * base_recipe.form.fill.clamp(0.35, 0.90);
        render_particles(&mut lbuf, &hit, lw, lh, &recipe.particles, &dr, recipe.seed, time_s, anchor_cx, anchor_cy, anchor_r);
    }

    // ---- STAGE 6: POST-FX & CORNER FRAMING ----
    if max_stage >= 6 {
        apply_post_fx(&mut lbuf, &hit, lw, lh, &recipe.post_fx, &dr, recipe.seed, time_s);
    }

    let mut out = vec![[0.0f32; 3]; w * h];
    for py in 0..h {
        let ly = (py * lh / h).min(lh - 1);
        for px in 0..w {
            let lx = (px * lw / w).min(lw - 1);
            out[py * w + px] = lbuf[ly * lw + lx];
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn render_portrait_v2_full(
    recipe: &PortraitRecipe,
    w: usize,
    h: usize,
    pal1: &ColorPalette,
    pal2: Option<&ColorPalette>,
    seam_mode: u8,
    tilt: [f32; 2],
    time_s: f32,
    max_stage: u8,
) -> Vec<[f32; 3]> {
    let spec = FusionSplitSpec::from_legacy_mode(seam_mode, recipe.seed);
    render_portrait_v2_seam(recipe, w, h, pal1, pal2, spec, tilt, time_s, max_stage)
}

pub fn render_portrait_v2(
    recipe: &PortraitRecipe,
    w: usize,
    h: usize,
    pal: &ColorPalette,
    tilt: [f32; 2],
    max_stage: u8,
) -> Vec<[f32; 3]> {
    render_portrait_v2_seam(recipe, w, h, pal, None, FusionSplitSpec::default(), tilt, 0.0, max_stage)
}

pub fn rgb_to_rgba8(rgb: &[[f32; 3]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgb.len() * 4);
    for c in rgb {
        out.push(c[0].round().clamp(0.0, 255.0) as u8);
        out.push(c[1].round().clamp(0.0, 255.0) as u8);
        out.push(c[2].round().clamp(0.0, 255.0) as u8);
        out.push(255);
    }
    out
}

use crate::deform::rng_f32;
use crate::mesh::norm3;
use crate::portrait::hash21_u32;
use crate::recipe::{ArchetypeKind, DeformSpec, FormSpec};
use crate::schema::PartRole;
use std::f32::consts::PI;

/// ============================================================================
/// UNIFIED 2.5D SURFACE BUFFER (`SurfaceBuf`)
///
/// Decouples Stage 2-3 geometry (whether 3D triangle mesh OR clean 2D SDF relief,
/// calligraphic strokes, smooth organic metaballs, orthographic architecture, or
/// optical ridge/lensing fields) from Stage 4 dot-dither shading & Stage 5-6 FX!
/// ============================================================================
pub struct SurfaceBuf {
    pub lw: usize,
    pub lh: usize,
    pub hit: Vec<bool>,
    pub z: Vec<f32>,
    pub normal: Vec<[f32; 3]>,
    pub role: Vec<PartRole>,
    pub crease: Vec<bool>,
    /// Tangent / stroke direction for `Engrave` and flow-aligned shading
    pub flow: Vec<[f32; 2]>,
    /// Approximate local bevel / distance inside silhouette (0 = boundary, >0 = interior)
    pub inside_d: Vec<f32>,
    /// Direct optical/blueprint linework intensity (0 = none, 0..1 = crisp hairline / contour)
    pub line_ink: Vec<f32>,
}

impl SurfaceBuf {
    pub fn new(lw: usize, lh: usize) -> Self {
        let n = lw * lh;
        Self {
            lw,
            lh,
            hit: vec![false; n],
            z: vec![1e9; n],
            normal: vec![[0.0, 0.0, 1.0]; n],
            role: vec![PartRole::Solid; n],
            crease: vec![false; n],
            flow: vec![[1.0, 0.0]; n],
            inside_d: vec![0.0; n],
            line_ink: vec![0.0; n],
        }
    }
}

pub fn is_surface_paradigm(arch: ArchetypeKind) -> bool {
    matches!(
        arch,
        ArchetypeKind::BastionShield
            | ArchetypeKind::RoseMandorla
            | ArchetypeKind::TwinSlash
            | ArchetypeKind::EnsoScar
            | ArchetypeKind::PhyllotaxisLotus
            | ArchetypeKind::CoralFrond
            | ArchetypeKind::MachinedArray
            | ArchetypeKind::AstrolabeDial
            | ArchetypeKind::RidgeMask
            | ArchetypeKind::EventHorizon
    )
}

// ============================================================================
// 2D ANALYTIC SDF PRIMITIVES (Inigo Quilez exact formulas)
// ============================================================================

#[inline]
fn sd_circle(px: f32, py: f32, r: f32) -> f32 {
    px.hypot(py) - r
}

#[inline]
fn sd_box2(px: f32, py: f32, bx: f32, by: f32) -> f32 {
    let qx = px.abs() - bx;
    let qy = py.abs() - by;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
}

#[inline]
fn sd_rbox2(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    sd_box2(px, py, bx - r, by - r) - r
}

#[inline]
fn sd_hex(px: f32, py: f32, r: f32) -> f32 {
    let (mut x, mut y) = (px.abs(), py.abs());
    // k = (-0.866025404, 0.5, 0.577350269)
    let dot = (-0.8660254 * x + 0.5 * y).min(0.0);
    x -= 2.0 * dot * -0.8660254;
    y -= 2.0 * dot * 0.5;
    x -= x.clamp(-0.57735027 * r, 0.57735027 * r);
    y -= r;
    x.hypot(y) * y.signum()
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    ((pax - bax * h).hypot(pay - bay * h), h)
}

#[inline]
fn sd_vesica(px: f32, py: f32, r: f32, d: f32) -> f32 {
    let x = px.abs();
    let y = py.abs();
    let b = (r * r - d * d).max(0.0).sqrt();
    if (y - b) * d > x * b {
        x.hypot(y - b)
    } else {
        (x - (-d)).hypot(y) - r
    }
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Applies optional 2D roll + Stage 3 2D domain deformers to normalized portrait coordinates `(u, v)`.
/// When roll == 0 and deformers are empty, returns exact clean `(u, v)` untouched!
fn warp_domain_2d(mut u: f32, mut v: f32, roll_deg: f32, deformers: &[DeformSpec], seed: u32) -> (f32, f32) {
    if roll_deg.abs() > 1e-4 {
        let rad = -roll_deg.to_radians();
        let (c, s) = (rad.cos(), rad.sin());
        (u, v) = (u * c - v * s, u * s + v * c);
    }
    for (di, def) in deformers.iter().enumerate() {
        let dseed = seed.wrapping_add((di as u32 + 1).wrapping_mul(3313));
        match def {
            DeformSpec::Twist { angle_deg, .. } => {
                let r = u.hypot(v);
                let ang = angle_deg.clamp(-140.0, 140.0).to_radians() * 0.45 * (1.0 - r * 0.45).max(0.0);
                let (c, s) = (ang.cos(), ang.sin());
                (u, v) = (u * c - v * s, u * s + v * c);
            }
            DeformSpec::RadialWarp { amount, lobes } => {
                let amp = amount.clamp(0.0, 0.40);
                let lb = (*lobes).clamp(2, 12) as f32;
                let a = v.atan2(u);
                let ph = rng_f32(dseed, 1) * 6.283;
                let m = 1.0 / (1.0 + (a * lb + ph).sin() * amp).max(0.45);
                u *= m;
                v *= m;
            }
            DeformSpec::SliceShear { cuts, shift, angle_deg } => {
                let nc = (*cuts).clamp(2, 8) as f32;
                let sh = shift.clamp(0.0, 0.35);
                let rad = angle_deg.to_radians();
                let (ca, sa) = (rad.cos(), rad.sin());
                let proj = (v * ca + u * sa + 1.0) * 0.5;
                let band = (proj.clamp(0.0, 0.999) * nc).floor() as u32;
                let off = (rng_f32(dseed, band) - 0.5) * 2.0 * sh;
                u -= off * ca;
                v += off * sa * 0.5;
            }
            DeformSpec::TaperBend { taper, bend_deg } => {
                let tp = taper.clamp(-0.5, 0.5);
                let bd = bend_deg.clamp(-60.0, 60.0).to_radians() * 0.5;
                u /= (1.0 - v * tp).max(0.4);
                u -= v * v * bd;
            }
            DeformSpec::FacetJitter { amount, freq } => {
                let amp = amount.clamp(0.0, 0.25) * 0.35;
                let fr = freq.clamp(1.0, 8.0);
                u += (v * fr * 2.2 + dseed as f32 * 0.3).sin() * amp;
                v += (u * fr * 2.2 - dseed as f32 * 0.5).cos() * amp;
            }
            DeformSpec::Crumble { .. } => {}
        }
    }
    (u, v)
}

/// Evaluates one of the 10 clean / non-jagged surface paradigms directly into `SurfaceBuf`.
pub fn render_surface_paradigm(
    surf: &mut SurfaceBuf,
    form: &FormSpec,
    deformers: &[DeformSpec],
    seed: u32,
    tilt: [f32; 2],
    time_s: f32,
    apply_deform: bool,
) {
    let lw = surf.lw;
    let lh = surf.lh;
    let fill = form.fill.clamp(0.40, 0.92);
    let comp = form.complexity.clamp(3, 18) as f32;
    let asym = form.asymmetry.clamp(0.0, 1.0);
    let sp = form.spread.clamp(0.5, 1.6);
    let scale = (lh as f32 * 0.5 * fill).max(20.0);
    let cx = lw as f32 * 0.5 + tilt[0] * 7.0;
    let cy = lh as f32 * (0.50 + form.offset_y.clamp(-0.25, 0.25)) + tilt[1] * 5.0;

    let active_defs: &[DeformSpec] = if apply_deform { deformers } else { &[] };
    let roll_deg = form.roll;
    let crumble_amt = if apply_deform {
        deformers.iter().find_map(|d| match d { DeformSpec::Crumble { amount } => Some(*amount), _ => None }).unwrap_or(0.0)
    } else { 0.0 };

    // Helper: write a 2.5D SDF relief pass using a scalar height field `h(u,v)` + role
    match form.archetype {
        // ====================================================================
        // 1. BASTION SHIELD (Fresh SHIELD Aura! Grounded Hex/Cathedral Ward!)
        // Nested rounded hexagonal bastion plates + inner honeycomb + impact ripple!
        // ====================================================================
        ArchetypeKind::BastionShield => {
            let mut hbuf = vec![0.0f32; lw * lh];
            let mut dbuf = vec![1e9f32; lw * lh];
            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    // Rotate hex 30° so flat horizontal shoulders & pointed top/bottom keel read monumental!
                    let (hx, hy) = (u / (1.06 * sp), v);
                    // 3 nested concentric ward shells separated by razor void gaps
                    let d_outer = (sd_hex(hx, hy, 0.86) - 0.06).abs() - 0.055;
                    let d_mid = (sd_hex(hx, hy, 0.64) - 0.04).abs() - 0.048;
                    let d_core = sd_hex(hx, hy, 0.44) - 0.03;

                    // Vertical + horizontal ward cross channel carved into the inner core!
                    let d_slot_v = sd_rbox2(hx, hy, 0.042, 0.28, 0.015);
                    let d_slot_h = sd_rbox2(hx, hy + 0.04, 0.24, 0.038, 0.015);
                    let d_boss = sd_hex(hx, hy + 0.04, 0.13);

                    // Flanking detached lane-ward curved brackets left & right!
                    let d_wing_r = (sd_circle(u.abs() - 0.56 * sp, v, 0.62)).abs() - 0.032;
                    let d_wing_clip = sd_box2(u.abs() - 1.06 * sp, v, 0.22, 0.58);
                    let d_wings = d_wing_r.max(d_wing_clip);

                    let d_core_carved = d_core.max(-d_slot_v.min(d_slot_h)).min(d_boss);
                    let d_all = d_outer.min(d_mid).min(d_core_carved).min(d_wings);

                    // Ghost "×2 stack" shadow copy offset (+0.07, -0.05) behind outer plate
                    let d_ghost = (sd_hex(hx - 0.075, hy + 0.055, 0.86) - 0.06).abs() - 0.035;

                    // Subtle honeycomb pattern etched inside core
                    let hex_p = ((hx * 9.0).sin() * (hy * 9.0).cos()).abs();
                    // Smoothly faded impact ripple radiating from upper-left shoulder (zero t=0 jump!)
                    let imp_r = (hx + 0.35).hypot(hy + 0.35);
                    let ripple_env = (time_s * 1.2).clamp(0.0, 1.0);
                    let ripple = ((imp_r * 12.0 - time_s * 4.2).sin() * (-imp_r * 1.8).exp()) * 0.14 * ripple_env;

                    if d_all <= 0.0 {
                        let bevel = smoothstep(0.0, 0.065, -d_all);
                        // Medial vertical keel ridge across shield face!
                        let keel = (1.0 - hx.abs() * 0.65).clamp(0.3, 1.0);
                        let h = bevel * 0.68 + keel * 0.32 + ripple;
                        hbuf[i] = h;
                        dbuf[i] = -d_all * scale;
                        surf.hit[i] = true;
                        surf.z[i] = 2.0 - h * 0.4;
                        surf.inside_d[i] = -d_all * scale;
                        surf.flow[i] = [1.0, 0.0];
                        if d_boss <= 0.0 {
                            surf.role[i] = PartRole::Glow;
                        } else if d_core_carved <= 0.0 && hex_p < 0.10 {
                            surf.role[i] = PartRole::DarkSolid;
                            surf.crease[i] = true;
                        } else if d_wings <= 0.0 {
                            surf.role[i] = PartRole::Solid;
                        } else {
                            surf.role[i] = PartRole::Solid;
                        }
                    } else if d_ghost <= 0.0 {
                        // Subtle stacked "×2" offset shadow plate behind main shield
                        hbuf[i] = 0.25;
                        surf.hit[i] = true;
                        surf.z[i] = 2.6;
                        surf.role[i] = PartRole::DarkSolid;
                        surf.inside_d[i] = -d_ghost * scale;
                    } else if (d_all - 0.085).abs() < 0.012 || (d_all - 0.165).abs() < 0.010 {
                        // Crisp dotted force-field contour rings around bastion!
                        if ((x + y) % 3) == 0 {
                            surf.line_ink[i] = 0.62;
                        }
                    }
                }
            }
            synthesize_relief_normals(surf, &hbuf, 3.8);
        }

        // ====================================================================
        // 2. ROSE MANDORLA (Gold Reliquary Goldsmith: Symmetrical Cathedral Rose!)
        // Clean radial-folded gothic petals, onion rings, central almond mandorla!
        // ====================================================================
        ArchetypeKind::RoseMandorla => {
            let mut hbuf = vec![0.0f32; lw * lh];
            let folds = (comp as i32).clamp(6, 12) as f32;
            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    let r = u.hypot(v);
                    let ang = v.atan2(u);
                    // Radial kaleidoscope fold
                    let sector = 2.0 * PI / folds;
                    let fa = (ang + PI).rem_euclid(sector) - sector * 0.5;
                    let pu = r * fa.cos();
                    let pv = r * fa.sin().abs();

                    // Outer scalloped ring + carved lancet petals + inner mandorla vesica
                    let d_rim = (r - 0.84).abs() - 0.048;
                    let d_inner_ring = (r - 0.54).abs() - 0.032;
                    let d_petal = sd_vesica(pu - 0.68, pv, 0.22, 0.12).abs() - 0.025;
                    let d_spoke = sd_box2(pu - 0.42, pv, 0.40, 0.022);
                    let d_mandorla = sd_vesica(u, v, 0.56, 0.30);
                    let d_mandorla_hole = sd_vesica(u, v, 0.38, 0.22);
                    let d_core_gem = sd_circle(u, v, 0.11);

                    let d_tracery = d_rim.min(d_inner_ring).min(d_petal).min(d_spoke);
                    let d_center = d_mandorla.max(-d_mandorla_hole).min(d_core_gem);
                    let d_all = d_tracery.min(d_center);

                    if d_all <= 0.0 {
                        let h = smoothstep(0.0, 0.045, -d_all) * 0.8 + (1.0 - r * 0.35).clamp(0.2, 1.0) * 0.2;
                        hbuf[i] = h;
                        surf.hit[i] = true;
                        surf.z[i] = 2.0 - h * 0.35;
                        surf.inside_d[i] = -d_all * scale;
                        surf.flow[i] = [-v / r.max(0.01), u / r.max(0.01)];
                        surf.role[i] = if d_core_gem <= 0.0 { PartRole::Glow } else { PartRole::Solid };
                        if (d_rim.abs() < 0.015) || (d_mandorla.abs() < 0.015) {
                            surf.crease[i] = true;
                        }
                    }
                }
            }
            synthesize_relief_normals(surf, &hbuf, 4.2);
        }

        // ====================================================================
        // 3. TWIN SLASH (Crimson Forge & Brush Duel: Sweeping Calligraphic Blades!)
        // Tapered cubic Bézier pressure strokes with dry-brush bristle grain & hot ridge!
        // ====================================================================
        ArchetypeKind::TwinSlash => {
            let mut hbuf = vec![0.0f32; lw * lh];
            let strokes = ((comp as usize) / 3).clamp(2, 4);
            // Generate sweeping diagonal calligraphic arcs
            let mut segs: Vec<([f32; 2], [f32; 2], f32, f32, bool)> = Vec::new();
            for s in 0..strokes {
                let fs = s as f32;
                let off = (fs - (strokes as f32 - 1.0) * 0.5) * 0.42;
                let p0 = [-1.08 * sp + off * 0.35, 0.72 + off * 0.45];
                let p1 = [-0.28 + off * 0.2, 0.08 + off * 0.35 - 0.32 * (if s % 2 == 0 { 1.0 } else { -1.0 })];
                let p2 = [0.32 + off * 0.15, -0.34 + off * 0.25];
                let p3 = [1.10 * sp + off * 0.25, -0.76 + off * 0.35 + (rng_f32(seed + 11, s as u32) - 0.5) * 0.22 * asym];
                let w_max = if s == 0 { 0.22 } else { 0.13 };
                let steps = 28;
                let mut prev = p0;
                for k in 1..=steps {
                    let t = k as f32 / steps as f32;
                    let mt = 1.0 - t;
                    let cur = [
                        mt*mt*mt*p0[0] + 3.0*mt*mt*t*p1[0] + 3.0*mt*t*t*p2[0] + t*t*t*p3[0],
                        mt*mt*mt*p0[1] + 3.0*mt*mt*t*p1[1] + 3.0*mt*t*t*p2[1] + t*t*t*p3[1],
                    ];
                    let w_here = w_max * (t * PI).sin().powf(0.75) * (1.0 - t * 0.25);
                    segs.push((prev, cur, w_here, t, s == 0));
                    prev = cur;
                }
            }

            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    let mut best_d = 1e9f32;
                    let mut best_t = 0.0f32;
                    let mut best_dir = [1.0f32, 0.0];
                    let mut best_hero = false;
                    let mut best_signed = 0.0f32;

                    for &(a, b, r, t_curve, is_hero) in &segs {
                        let (dist, h_seg) = sd_segment(u, v, a[0], a[1], b[0], b[1]);
                        let sd = dist - r;
                        if sd < best_d {
                            best_d = sd;
                            let r_safe = r.max(0.01);
                            best_t = t_curve;
                            let dx = b[0] - a[0];
                            let dy = b[1] - a[1];
                            let dl = dx.hypot(dy).max(1e-5);
                            best_dir = [dx / dl, dy / dl];
                            let px = a[0] + dx * h_seg;
                            let py = a[1] + dy * h_seg;
                            best_signed = ((u - px) * (-best_dir[1]) + (v - py) * best_dir[0]) / r_safe;
                            best_hero = is_hero;
                        }
                    }

                    if best_d <= 0.0 {
                        // Dry-brush bristle streaks near stroke tail (t > 0.65)!
                        let bristle = ((best_signed * 0.5 + 0.5) * 9.0).floor() as u32;
                        let tail_dry = ((best_t - 0.62) / 0.38).clamp(0.0, 1.0);
                        if tail_dry > 0.15 && hash21_u32(bristle, (best_t * 14.0) as u32, seed + 53) < tail_dry * 0.58 {
                            continue;
                        }
                        let lat = best_signed.clamp(-1.0, 1.0);
                        let h = (1.0 - lat * lat).max(0.0).sqrt();
                        hbuf[i] = h;
                        surf.hit[i] = true;
                        surf.z[i] = if best_hero { 1.8 - h * 0.3 } else { 2.2 - h * 0.3 };
                        surf.inside_d[i] = -best_d * scale;
                        surf.flow[i] = best_dir;
                        // Analytic blade cross-section normal: sharp glowing cutting edge on one side!
                        surf.normal[i] = norm3([-best_dir[1] * lat * 0.85, best_dir[0] * lat * 0.85, h.max(0.25)]);
                        if best_hero && lat > 0.62 {
                            surf.role[i] = PartRole::Glow;
                        } else if !best_hero {
                            surf.role[i] = PartRole::DarkSolid;
                        } else {
                            surf.role[i] = PartRole::Solid;
                        }
                        if lat.abs() < 0.10 {
                            surf.crease[i] = true;
                        }
                    }
                }
            }
        }

        // ====================================================================
        // 4. ENSO SCAR (Calligraphic Broken Crescent Ring + Sharp Tension Cut!)
        // Sweeping sumi-e ink circle tapering to a hairline + counter-stroke!
        // ====================================================================
        ArchetypeKind::EnsoScar => {
            let mut hbuf = vec![0.0f32; lw * lh];
            let gap_ang = 0.65 + asym * 0.55;
            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    let r = u.hypot(v);
                    let a = (v.atan2(u) + PI * 1.25).rem_euclid(2.0 * PI);
                    let span = 2.0 * PI - gap_ang;
                    let in_arc = a < span;
                    let t = (a / span).clamp(0.0, 1.0);
                    let ring_r = 0.68 + (t * 2.0 * PI).sin() * 0.04 * asym;
                    let w_ring = 0.16 * (t * PI).sin().powf(0.55) + 0.015;
                    let d_arc = if in_arc { (r - ring_r).abs() - w_ring } else { 1e9 };

                    // Diagonal piercing needle/lance cutting cleanly across the enso opening!
                    let (d_cut, cut_h) = sd_segment(u, v, -0.95 * sp, 0.55, 0.98 * sp, -0.52);
                    let w_cut = 0.045 * (cut_h * PI).sin().powf(0.5);
                    let d_lance = d_cut - w_cut;

                    let d_all = d_arc.min(d_lance);
                    if d_all <= 0.0 {
                        // Dry-brush bristle fade at tail of enso
                        if d_arc <= d_lance && t > 0.72 {
                            let b_idx = (((r - ring_r) / w_ring * 0.5 + 0.5) * 10.0) as u32;
                            if hash21_u32(b_idx, (t * 24.0) as u32, seed + 89) < (t - 0.72) * 2.2 {
                                continue;
                            }
                        }
                        let h = smoothstep(0.0, 0.08, -d_all);
                        hbuf[i] = h;
                        surf.hit[i] = true;
                        surf.z[i] = if d_lance < d_arc { 1.6 } else { 2.0 - h * 0.3 };
                        surf.inside_d[i] = -d_all * scale;
                        surf.flow[i] = [-v / r.max(0.01), u / r.max(0.01)];
                        surf.role[i] = if d_lance < d_arc { PartRole::Glow } else { PartRole::Solid };
                    }
                }
            }
            synthesize_relief_normals(surf, &hbuf, 4.0);
        }

        // ====================================================================
        // 5. PHYLLOTAXIS LOTUS (Emerald Botanist: Smooth Golden-Angle Seed-Head!)
        // Soft overlapping metaball/dome petals spiraled at 137.508° — ZERO spikes!
        // ====================================================================
        ArchetypeKind::PhyllotaxisLotus => {
            let mut hbuf = vec![0.0f32; lw * lh];
            let count = (comp as usize * 3).clamp(18, 44);
            let golden = 2.39996323f32; // 137.508° in radians
            let mut seeds_pts: Vec<([f32; 2], f32, f32)> = Vec::with_capacity(count);
            let rot_t = time_s * 0.12;
            for k in 0..count {
                let fk = (k as f32 + 0.5) / count as f32;
                let rr = 0.82 * fk.sqrt();
                let aa = k as f32 * golden + rot_t;
                let pr = (0.11 + 0.10 * (1.0 - fk * 0.45)) * sp;
                seeds_pts.push(([aa.cos() * rr, aa.sin() * rr], pr, fk));
            }

            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    let mut best_h = 0.0f32;
                    let mut best_fk = 1.0f32;
                    let mut best_n = [0.0f32, 0.0, 1.0];
                    let mut best_d = -1e9f32;

                    for &(c, pr, fk) in &seeds_pts {
                        let dx = u - c[0];
                        let dy = v - c[1];
                        let r2 = (dx * dx + dy * dy) / (pr * pr);
                        if r2 < 1.0 {
                            let dome = (1.0 - r2).sqrt();
                            // Outer petals sit slightly behind inner buds for natural layered depth!
                            let z_height = dome * 0.55 + (1.0 - fk) * 0.65;
                            if z_height > best_h {
                                best_h = z_height;
                                best_fk = fk;
                                best_n = norm3([dx / pr, dy / pr, dome.max(0.18)]);
                                best_d = (1.0 - r2.sqrt()) * pr * scale;
                            }
                        }
                    }

                    if best_h > 0.0 {
                        hbuf[i] = best_h;
                        surf.hit[i] = true;
                        surf.z[i] = 2.5 - best_h;
                        surf.normal[i] = best_n;
                        surf.inside_d[i] = best_d;
                        surf.flow[i] = [-best_n[1], best_n[0]];
                        surf.role[i] = if best_fk < 0.08 { PartRole::Glow } else { PartRole::Solid };
                    }
                }
            }
        }

        // ====================================================================
        // 6. CORAL FROND (Emerald Organic Metaballs & Branching Growth!)
        // Compact polynomial metaball lobes branching upward from a grounded base!
        // ====================================================================
        ArchetypeKind::CoralFrond => {
            let mut blobs: Vec<([f32; 2], f32, bool)> = Vec::new();
            // Deterministic recursive organic frond skeleton
            let mut stack: Vec<([f32; 2], f32, f32, f32, u8)> = vec![
                ([0.0, 0.72], -PI * 0.5, 0.42, 0.19 * sp, 0),
            ];
            let max_depth = if comp >= 11.0 { 4 } else { 3 };
            let mut bidx = 0u32;
            while let Some((p, ang, len, rad, depth)) = stack.pop() {
                bidx += 1;
                let end = [p[0] + ang.cos() * len, p[1] + ang.sin() * len];
                let sway = if time_s > 0.0 { (time_s * 1.4 + depth as f32).sin() * 0.03 * depth as f32 } else { 0.0 };
                let mid = [(p[0] + end[0]) * 0.5 + sway, (p[1] + end[1]) * 0.5];
                blobs.push((p, rad, false));
                blobs.push((mid, rad * 0.92, false));
                blobs.push(([end[0] + sway, end[1]], rad * 0.85, depth == max_depth));
                if depth < max_depth {
                    let spread_a = 0.46 + (rng_f32(seed + 17, bidx) - 0.5) * 0.28 * asym;
                    stack.push(([end[0] + sway, end[1]], ang - spread_a, len * 0.76, rad * 0.76, depth + 1));
                    stack.push(([end[0] + sway, end[1]], ang + spread_a * 0.92, len * 0.74, rad * 0.74, depth + 1));
                }
            }

            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    let mut f = 0.0f32;
                    let mut gx = 0.0f32;
                    let mut gy = 0.0f32;
                    let mut tip_glow = 0.0f32;

                    // Compact polynomial metaball kernel: w * max(0, 1 - r^2)^2 (smooth + analytic gradient!)
                    for &(c, r, is_tip) in &blobs {
                        let dx = u - c[0];
                        let dy = v - c[1];
                        let inv_r2 = 1.0 / (r * r * 3.1).max(1e-4);
                        let r2 = (dx * dx + dy * dy) * inv_r2;
                        if r2 < 1.0 {
                            let t = 1.0 - r2;
                            f += t * t;
                            let df = -4.0 * t * inv_r2;
                            gx += df * dx;
                            gy += df * dy;
                            if is_tip && r2 < 0.28 {
                                tip_glow = tip_glow.max(1.0 - r2 / 0.28);
                            }
                        }
                    }

                    let iso = 0.42;
                    if f >= iso {
                        let excess = (f - iso).clamp(0.0, 2.0);
                        let n = norm3([-gx * 0.22, -gy * 0.22, 1.0]);
                        surf.hit[i] = true;
                        surf.z[i] = 2.0 - excess.sqrt() * 0.45;
                        surf.normal[i] = n;
                        surf.inside_d[i] = excess * 18.0;
                        surf.flow[i] = [-n[1], n[0]];
                        surf.role[i] = if tip_glow > 0.45 { PartRole::Glow } else { PartRole::Solid };
                    }
                }
            }
        }

        // ====================================================================
        // 7. MACHINED ARRAY (Cobalt Precision Instrument Maker!)
        // Clean orthographic architectural modules separated by uniform air gaps!
        // ====================================================================
        ArchetypeKind::MachinedArray => {
            let count = (comp as usize / 2 + 2).clamp(4, 8);
            struct ModBlock { cx: f32, cy: f32, bx: f32, by: f32, ext: f32, glow: bool }
            let mut blocks: Vec<ModBlock> = Vec::with_capacity(count);
            for k in 0..count {
                let fk = k as f32 / (count - 1).max(1) as f32;
                let gx = ((rng_f32(seed + 13, k as u32) - 0.5) * 1.10 * sp / 0.16).round() * 0.16;
                let gy = ((fk - 0.5) * 1.25 / 0.16).round() * 0.16;
                let bx = (0.16 + 0.28 * rng_f32(seed + 29, k as u32)) * sp;
                let by = 0.12 + 0.16 * rng_f32(seed + 41, k as u32);
                let ext = 0.08 + 0.09 * rng_f32(seed + 53, k as u32);
                blocks.push(ModBlock { cx: gx, cy: gy, bx, by, ext, glow: k == count / 2 });
            }

            // Oblique precision isometric projection vector for extruded side/top faces
            let (ox, oy) = (0.58f32, -0.42f32);
            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    for (bi, b) in blocks.iter().enumerate() {
                        let z_base = 2.5 - bi as f32 * 0.15;
                        let df = sd_box2(u - b.cx, v - b.cy, b.bx, b.by);
                        // Extruded top face (clean flat tone 1)
                        let dt = sd_box2(u - (b.cx + b.ext * ox), v - (b.cy + b.ext * oy), b.bx, b.by);
                        // Connecting side slab approximation
                        let ds_r = sd_box2(u - (b.cx + b.bx + b.ext * ox * 0.5), v - (b.cy + b.ext * oy * 0.5), b.ext * ox * 0.52, b.by);

                        if df <= 0.0 && z_base < surf.z[i] {
                            surf.hit[i] = true;
                            surf.z[i] = z_base;
                            surf.normal[i] = [0.0, 0.0, 1.0]; // Front machined plane
                            surf.inside_d[i] = -df * scale;
                            surf.role[i] = if b.glow && df < -0.05 { PartRole::Glow } else { PartRole::Solid };
                            // Crisp inset registration line inside each machined plate!
                            if (df + 0.045).abs() < 0.008 || df > -0.015 {
                                surf.crease[i] = true;
                            }
                        } else if dt <= 0.0 && (z_base + 0.05) < surf.z[i] {
                            surf.hit[i] = true;
                            surf.z[i] = z_base + 0.05;
                            surf.normal[i] = norm3([-0.25, 0.85, 0.46]); // Bright top bevel plane
                            surf.inside_d[i] = -dt * scale;
                            surf.role[i] = PartRole::Solid;
                            if dt > -0.014 { surf.crease[i] = true; }
                        } else if ds_r <= 0.0 && (z_base + 0.06) < surf.z[i] {
                            surf.hit[i] = true;
                            surf.z[i] = z_base + 0.06;
                            surf.normal[i] = norm3([0.85, -0.15, 0.35]); // Shaded side return
                            surf.inside_d[i] = -ds_r * scale;
                            surf.role[i] = PartRole::DarkSolid;
                            if ds_r > -0.014 { surf.crease[i] = true; }
                        }
                    }
                }
            }
        }

        // ====================================================================
        // 8. ASTROLABE DIAL (Cobalt & Gold: Precision Concentric Instrument!)
        // Clean construction circles, degree ticks, intersecting arcs & dial needle!
        // ====================================================================
        ArchetypeKind::AstrolabeDial => {
            let mut hbuf = vec![0.0f32; lw * lh];
            let rot_t = time_s * 0.25;
            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;

                    let r = u.hypot(v);
                    let ang = v.atan2(u);
                    // Outer calibrated bezel ring + eccentric inner astrolabe ring + center reticle
                    let d_r1 = (r - 0.84).abs() - 0.036;
                    let d_r2 = ((u - 0.14 * rot_t.cos()).hypot(v - 0.14 * rot_t.sin()) - 0.52).abs() - 0.028;
                    let d_r3 = (r - 0.24).abs() - 0.022;
                    let d_core = sd_circle(u, v, 0.085);

                    // Rotating pointer alidade bar
                    let pa = -0.58 + rot_t;
                    let (d_bar_seg, _) = sd_segment(u, v, -0.92 * pa.cos(), -0.92 * pa.sin(), 0.92 * pa.cos(), 0.92 * pa.sin());
                    let d_bar = d_bar_seg - 0.022;

                    // Crisp degree ticks around outer dial
                    let tick_ang = ((ang + PI) / (2.0 * PI) * 24.0).fract();
                    let on_tick = r > 0.72 && r < 0.82 && (tick_ang < 0.12 || tick_ang > 0.88);

                    let d_all = d_r1.min(d_r2).min(d_r3).min(d_bar).min(d_core);
                    if d_all <= 0.0 || on_tick {
                        let h = if d_all <= 0.0 { smoothstep(0.0, 0.03, -d_all) } else { 0.65 };
                        hbuf[i] = h;
                        surf.hit[i] = true;
                        surf.z[i] = if d_bar < d_r1 { 1.7 } else { 2.0 - h * 0.3 };
                        surf.inside_d[i] = (-d_all).max(0.01) * scale;
                        surf.flow[i] = [-v / r.max(0.01), u / r.max(0.01)];
                        surf.role[i] = if d_core <= 0.0 { PartRole::Glow } else { PartRole::Solid };
                    } else if (r - 0.66).abs() < 0.010 || (r - 0.38).abs() < 0.009 || u.abs() < 0.009 || v.abs() < 0.009 {
                        if r < 0.96 && ((x + y) & 1) == 0 {
                            surf.line_ink[i] = 0.55;
                        }
                    }
                }
            }
            synthesize_relief_normals(surf, &hbuf, 3.6);
        }

        // ====================================================================
        // 9. RIDGE MASK (Violet Occult Op-Art: Stacked Profile Ridge Lines!)
        // Joy-Division / haunted elevation waves occluding each other in pure void!
        // ====================================================================
        ArchetypeKind::RidgeMask => {
            let n_lines = (comp as usize + 10).clamp(14, 26);
            let y_top = lh as f32 * 0.16;
            let y_bot = lh as f32 * 0.84;
            let phase = time_s * 1.1;

            // Render back-to-front so foreground mountain/mask ridges cleanly occlude lines behind them!
            for li in 0..n_lines {
                let fl = li as f32 / (n_lines - 1).max(1) as f32;
                let base_y = y_top + fl * (y_bot - y_top);
                let vy = (base_y - cy) / scale;

                for x in 10..(lw - 10) {
                    let u0 = (x as f32 - cx) / scale;
                    let (u, v) = warp_domain_2d(u0, vy, roll_deg, active_defs, seed);
                    let r = u.hypot(v * 1.1);
                    let env = (-r * r * 2.1).exp();
                    // Sculptural occult double-peaked wave / hollow crest heightfield
                    let wave = (u * 5.2 + phase).cos() * 0.45
                        + (u * 10.5 - v * 4.0 + seed as f32).sin() * 0.22 * (0.4 + asym)
                        + (1.0 - (u.abs() - 0.28).abs() * 2.4).clamp(0.0, 1.0) * 0.65;
                    let amp = (env * (0.55 + wave.max(0.0) * 0.95) * lh as f32 * 0.22).max(0.0);
                    let ridge_y = (base_y - amp).round() as i32;

                    // Occlude everything strictly below this ridge inside the silhouette!
                    if amp > 2.2 {
                        let y_start = (ridge_y + 1).max(0) as usize;
                        let y_end = (base_y.round() as usize + 2).min(lh - 1);
                        for py in y_start..=y_end {
                            let idx = py * lw + x;
                            surf.line_ink[idx] = 0.0;
                            surf.hit[idx] = true;
                            surf.role[idx] = PartRole::DarkSolid;
                            surf.z[idx] = 2.0 - fl;
                            surf.normal[idx] = [0.0, 0.0, 0.15];
                        }
                    }
                    if ridge_y >= 2 && (ridge_y as usize) < lh - 2 {
                        let idx = (ridge_y as usize) * lw + x;
                        surf.hit[i_clamp(idx, lw * lh)] = true;
                        surf.line_ink[idx] = (0.35 + env * 0.65).clamp(0.28, 1.0);
                        surf.z[idx] = 1.9 - fl;
                        surf.normal[idx] = norm3([0.0, 0.75, 0.66]);
                        surf.role[idx] = if env > 0.62 { PartRole::Glow } else { PartRole::Solid };
                        surf.crease[idx] = true;
                    }
                }
            }
        }

        // ====================================================================
        // 10. EVENT HORIZON (Violet Negative-Space Eclipse + Gravitational Lensing!)
        // Pure pitch-black central void disc warping concentric optical grating & photon ring!
        // ====================================================================
        ArchetypeKind::EventHorizon => {
            let r_void = 0.40 * sp;
            let theta_e2 = 0.24 * (0.75 + asym * 0.6);
            let rot_t = time_s * 0.45;
            for y in 0..lh {
                for x in 0..lw {
                    let u0 = (x as f32 - cx) / scale;
                    let v0 = (y as f32 - cy) / scale;
                    let (u, v) = warp_domain_2d(u0, v0, roll_deg, active_defs, seed);
                    let i = y * lw + x;
                    let r = u.hypot(v);

                    if r < r_void {
                        // Pure pitch-black negative-space eclipse core (nz=1 -> RimVoid fresnel=0 -> pure black!)
                        surf.hit[i] = true;
                        surf.z[i] = 1.5;
                        surf.normal[i] = [0.0, 0.0, 1.0];
                        surf.role[i] = PartRole::DarkSolid;
                        surf.inside_d[i] = (r_void - r) * scale;
                    } else if (r - r_void).abs() < 0.048 {
                        // Blazing thin Einstein photon ring hugging the black hole!
                        let a = v.atan2(u) + rot_t;
                        let crescent = 0.65 + 0.35 * (a + 0.75).cos();
                        surf.hit[i] = true;
                        surf.z[i] = 1.4;
                        surf.normal[i] = norm3([u / r, v / r, 0.18]);
                        surf.role[i] = if crescent > 0.72 { PartRole::Glow } else { PartRole::Solid };
                        surf.crease[i] = true;
                        surf.inside_d[i] = 1.0;
                    } else if r < 1.32 {
                        // Gravitational lensing: bend crisp optical grid & accretion arcs around the void disc!
                        let bend = theta_e2 / (r * r).max(0.06);
                        let lu = u * (1.0 - bend);
                        let lv = v * (1.0 - bend);
                        let freq = 7.5 + comp * 0.35;
                        let g1 = (lu * freq + rot_t * 0.6).cos().abs();
                        let g2 = (lv * freq - rot_t * 0.4).cos().abs();
                        let ring_arc = ((r * 9.0 - rot_t * 0.5).cos()).abs();
                        let env = smoothstep(1.32, r_void + 0.05, r);
                        if (g1 > 0.90 || g2 > 0.90 || (r < r_void + 0.32 && ring_arc > 0.88)) && env > 0.08 {
                            surf.line_ink[i] = (0.35 + env * 0.65).clamp(0.25, 0.95);
                        }
                    }
                }
            }
        }

        _ => {}
    }

    // Optional Crumble erosion for surface paradigms too
    if crumble_amt > 0.01 {
        for y in 0..lh {
            for x in 0..lw {
                let i = y * lw + x;
                if surf.hit[i] && surf.inside_d[i] < 6.0 {
                    if hash21_u32((x / 2) as u32, (y / 2) as u32, seed + 911) < crumble_amt * 0.85 {
                        surf.hit[i] = false;
                        surf.z[i] = 1e9;
                    }
                }
            }
        }
    }
}

#[inline]
fn i_clamp(i: usize, len: usize) -> usize {
    i.min(len.saturating_sub(1))
}

/// Finite-difference 2.5D relief normal synthesis from scalar heightfield `hbuf`.
fn synthesize_relief_normals(surf: &mut SurfaceBuf, hbuf: &[f32], steep: f32) {
    let (lw, lh) = (surf.lw, surf.lh);
    for y in 1..(lh - 1) {
        for x in 1..(lw - 1) {
            let i = y * lw + x;
            if !surf.hit[i] { continue; }
            let hl = hbuf[i - 1];
            let hr = hbuf[i + 1];
            let hu = hbuf[i - lw];
            let hd = hbuf[i + lw];
            surf.normal[i] = norm3([(hl - hr) * steep, (hd - hu) * steep, 1.0]);
        }
    }
}

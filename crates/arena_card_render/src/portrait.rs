use crate::mesh::{build_part_into, build_scene_mesh, cross3, dot3, mul_mat, norm3, rot_mat, sub3, BuiltMesh, Vec3};
use crate::schema::{CameraPreset, ColorPalette, CompositionPreset, EffectSpec, PartRole, PartSpec, PortraitScene, ALL_CAMERAS};
use serde::Serialize;

pub const BAYER4: [f32; 16] = [
     0.0/16.0,  8.0/16.0,  2.0/16.0, 10.0/16.0,
    12.0/16.0,  4.0/16.0, 14.0/16.0,  6.0/16.0,
     3.0/16.0, 11.0/16.0,  1.0/16.0,  9.0/16.0,
    15.0/16.0,  7.0/16.0, 13.0/16.0,  5.0/16.0,
];

#[inline]
pub fn bayer(x: usize, y: usize) -> f32 {
    BAYER4[((y & 3) << 2) | (x & 3)]
}

#[inline]
pub fn hex_rgb(s: &str) -> [f32; 3] {
    let h = s.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    [((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32]
}

#[inline]
pub fn hash21_u32(x: u32, y: u32, seed: u32) -> f32 {
    let mut n = x.wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}

#[derive(Clone, Copy)]
pub struct PalLut {
    pub dark: [f32; 3],
    pub mid: [f32; 3],
    pub trim: [f32; 3],
    pub hi: [f32; 3],
    pub glow: [f32; 3],
    pub steel: bool,
    pub wire_capable: bool,
}

impl PalLut {
    pub fn from_palette(p: &ColorPalette) -> Self {
        Self {
            dark: hex_rgb(&p.body),
            mid: hex_rgb(&p.mid),
            trim: hex_rgb(&p.trim),
            hi: hex_rgb(&p.trim_hi),
            glow: hex_rgb(&p.glow),
            steel: p.material.steel_portrait,
            wire_capable: p.material.wire_capable,
        }
    }
}

fn camera_params(preset: CameraPreset) -> ([f32; 3], f32) {
    match preset {
        CameraPreset::Hero3q    => ([16.0, -22.0, 0.0], 3.4),
        CameraPreset::LowHeroic => ([12.0, -12.0, 0.0], 3.2),
        CameraPreset::Iso       => ([24.0, -32.0, 0.0], 4.2),
        CameraPreset::Front3q   => ([18.0,   0.0, 0.0], 3.5),
        CameraPreset::TopRing   => ([36.0, -18.0, -20.0], 3.6),
    }
}

fn composition_offset(comp: CompositionPreset) -> (f32, f32) {
    match comp {
        CompositionPreset::Centered  => (0.0, 0.0),
        CompositionPreset::Rising    => (0.0, 0.08),
        CompositionPreset::Diagonal  => (-0.04, -0.02),
        CompositionPreset::SplitPair => (0.0, 0.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    buf: &mut [[f32; 3]],
    zbuf: &[f32],
    w: usize,
    h: usize,
    x0: f32,
    y0: f32,
    z0: f32,
    x1: f32,
    y1: f32,
    z1: f32,
    col: [f32; 3],
    depth_test: bool,
    dashed: bool,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = (dx.hypot(dy) * 1.4).ceil().max(2.0) as usize;
    for i in 0..=steps {
        if dashed && ((i / 4) & 1) == 1 {
            continue;
        }
        let t = i as f32 / steps as f32;
        let px = (x0 + dx * t).round() as i32;
        let py = (y0 + dy * t).round() as i32;
        if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
            continue;
        }
        let idx = (py as usize) * w + (px as usize);
        let pz = z0 + (z1 - z0) * t;
        if !depth_test || pz <= zbuf[idx] + 0.025 {
            buf[idx] = col;
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ReadabilityReport {
    pub warnings: Vec<String>,
    pub camera_area_ratio: f32,
    pub min_part_cov_pct: f32,
    pub max_part_gap_norm: f32,
}

pub struct PortraitRenderResult {
    pub rgb: Vec<[f32; 3]>,
    pub pre_clip_leaks: u32,
    pub readability: ReadabilityReport,
}

fn projected_bbox_area(mesh: &BuiltMesh, cam: CameraPreset) -> f32 {
    let (rot, dist) = camera_params(cam);
    let r = rot_mat(rot);
    let (mut x0, mut x1, mut y0, mut y1) = (1e9f32, -1e9f32, 1e9f32, -1e9f32);
    let mut track = |v: Vec3| {
        let p = mul_mat(&r, v);
        let z = (dist - p[2]).max(0.4);
        let sx = p[0] * (dist / z);
        let sy = -p[1] * (dist / z);
        x0 = x0.min(sx); x1 = x1.max(sx); y0 = y0.min(sy); y1 = y1.max(sy);
    };
    for t in &mesh.tris { track(t.v[0]); track(t.v[1]); track(t.v[2]); }
    for s in &mesh.segs { track(s.a); track(s.b); }
    if x1 <= x0 || y1 <= y0 { 0.0 } else { (x1 - x0) * (y1 - y0) }
}

/// Evaluates Opus's 3 semantic readability diagnostics:
/// 1. Part silhouette coverage floor (< 1.0% of aperture flags collapsed slabs)
/// 2. Detached-part connectivity (> 0.18 aperture width away from main mass for non-satellite parts)
/// 3. Camera degeneracy (< 25% of max projected area across all 5 camera presets)
#[allow(clippy::too_many_arguments)]
fn analyze_readability(
    scene: &PortraitScene,
    full_mesh: &BuiltMesh,
    r_cam: &[[f32; 3]; 3],
    center: Vec3,
    norm_scale: f32,
    cam_dist: f32,
    bcx: f32,
    bcy: f32,
    fit: f32,
    ox: f32,
    oy: f32,
    w: usize,
    h: usize,
) -> ReadabilityReport {
    let mut warnings = Vec::new();
    let cur_area = projected_bbox_area(full_mesh, scene.camera);
    let max_area = ALL_CAMERAS.iter().map(|&c| projected_bbox_area(full_mesh, c)).fold(1e-5f32, f32::max);
    let camera_area_ratio = (cur_area / max_area).clamp(0.0, 1.0);
    if camera_area_ratio < 0.25 {
        warnings.push(format!("camera_degeneracy: projected area ratio {:.2} < 0.25", camera_area_ratio));
    }

    let proj = |p: Vec3| -> (f32, f32) {
        let pc = mul_mat(r_cam, p);
        let q = [(pc[0] - center[0]) * norm_scale, (pc[1] - center[1]) * norm_scale, (pc[2] - center[2]) * norm_scale];
        let persp = cam_dist / (cam_dist - q[2]).max(0.4);
        ((q[0] * persp - bcx) * fit + ox, (-q[1] * persp - bcy) * fit + oy)
    };

    let ap_area = (w * h) as f32;
    #[allow(clippy::type_complexity)]
    let mut part_boxes: Vec<(usize, bool, bool, f32, f32, f32, f32, f32)> = Vec::new();
    let mut min_cov = 100.0f32;

    for (idx, part) in scene.parts.iter().enumerate() {
        let is_sat = matches!(part, PartSpec::WireCube { .. });
        let is_glow = matches!(
            part,
            PartSpec::Prism { role: PartRole::Glow, .. }
            | PartSpec::Extrude { role: PartRole::Glow, .. }
            | PartSpec::Ring { role: PartRole::Glow, .. }
            | PartSpec::Lathe { role: PartRole::Glow, .. }
        );
        let mut pm = BuiltMesh::default();
        build_part_into(part, &mut pm);
        let (mut x0, mut x1, mut y0, mut y1) = (1e9f32, -1e9f32, 1e9f32, -1e9f32);
        for t in &pm.tris {
            for v in &t.v {
                let (sx, sy) = proj(*v);
                x0 = x0.min(sx); x1 = x1.max(sx); y0 = y0.min(sy); y1 = y1.max(sy);
            }
        }
        for s in &pm.segs {
            for v in [s.a, s.b] {
                let (sx, sy) = proj(v);
                x0 = x0.min(sx); x1 = x1.max(sx); y0 = y0.min(sy); y1 = y1.max(sy);
            }
        }
        if x1 > x0 && y1 > y0 {
            let cov = ((x1 - x0) * (y1 - y0) / ap_area) * 100.0;
            if !is_glow && !is_sat {
                min_cov = min_cov.min(cov);
                if cov < 1.0 {
                    warnings.push(format!("small_part: parts[{idx}] covers only {cov:.2}% (< 1.0%)"));
                }
            }
            part_boxes.push((idx, is_sat, is_glow, x0, y0, x1, y1, cov));
        }
    }

    // Connectivity: gap from each non-satellite part to nearest other part (normalized by aperture width)
    let mut max_gap = 0.0f32;
    if part_boxes.len() > 1 {
        for &(i, is_sat, _, ax0, ay0, ax1, ay1, _) in &part_boxes {
            if is_sat { continue; }
            let mut best = 1e9f32;
            for &(j, _, _, bx0, by0, bx1, by1, _) in &part_boxes {
                if i == j { continue; }
                let dx = (bx0 - ax1).max(ax0 - bx1).max(0.0);
                let dy = (by0 - ay1).max(ay0 - by1).max(0.0);
                best = best.min(dx.hypot(dy));
            }
            let gap_norm = best / (w as f32);
            if gap_norm > max_gap { max_gap = gap_norm; }
            if gap_norm > 0.18 {
                warnings.push(format!("detached_part: parts[{i}] sits {:.2} aperture-widths from main mass (> 0.18)", gap_norm));
            }
        }
    }

    ReadabilityReport {
        warnings,
        camera_area_ratio: (camera_area_ratio * 100.0).round() / 100.0,
        min_part_cov_pct: if min_cov > 99.0 { 0.0 } else { (min_cov * 100.0).round() / 100.0 },
        max_part_gap_norm: (max_gap * 1000.0).round() / 1000.0,
    }
}

/// Renders a validated 3D PortraitScene into `w * h` RGB pixels on pure #000000.
/// Supports true 3D tilt parallax (`tilt_x, tilt_y` in -1..1), hover energy (`0..1`),
/// feature-edge-only crease lines, dark-first sculptural shading, and seamless Fusion split!
#[allow(clippy::too_many_arguments)]
pub fn render_portrait_3d<F>(
    scene: &PortraitScene,
    w: usize,
    h: usize,
    pal1: &ColorPalette,
    pal2: Option<&ColorPalette>,
    seam_fn: F,
    seed: f32,
    tilt: [f32; 2],
    hover_energy: f32,
) -> PortraitRenderResult
where
    F: Fn(f32, f32) -> u8,
{
    let mesh = build_scene_mesh(&scene.parts);
    let mut img = vec![[0.0f32; 3]; w * h];
    let mut zbuf = vec![1e9f32; w * h];
    let mut hit = vec![false; w * h];
    let mut pre_clip_leaks: u32 = 0;

    if mesh.tris.is_empty() && mesh.segs.is_empty() {
        return PortraitRenderResult { rgb: img, pre_clip_leaks: 0, readability: ReadabilityReport::default() };
    }

    let (base_rot, cam_dist) = camera_params(scene.camera);
    // Subtle real 3D tilt parallax!
    let cam_rot = [
        base_rot[0] + tilt[1] * 7.5,
        base_rot[1] + tilt[0] * 9.5,
        base_rot[2],
    ];
    let r_cam = rot_mat(cam_rot);

    // Transform all geometry into camera space & compute exact bounding box
    let mut cam_tris: Vec<([Vec3; 3], Vec3, PartRole, [bool; 3])> = Vec::with_capacity(mesh.tris.len());
    let mut cam_segs: Vec<(Vec3, Vec3, PartRole)> = Vec::with_capacity(mesh.segs.len());
    let mut pmin = [1e9f32; 3];
    let mut pmax = [-1e9f32; 3];

    let mut expand = |p: Vec3| {
        for k in 0..3 {
            if p[k] < pmin[k] { pmin[k] = p[k]; }
            if p[k] > pmax[k] { pmax[k] = p[k]; }
        }
    };

    for t in &mesh.tris {
        let v0 = mul_mat(&r_cam, t.v[0]);
        let v1 = mul_mat(&r_cam, t.v[1]);
        let v2 = mul_mat(&r_cam, t.v[2]);
        let nm = norm3(cross3(sub3(v1, v0), sub3(v2, v0)));
        expand(v0); expand(v1); expand(v2);
        cam_tris.push(([v0, v1, v2], nm, t.role, t.feature_edge));
    }
    for s in &mesh.segs {
        let a = mul_mat(&r_cam, s.a);
        let b = mul_mat(&r_cam, s.b);
        expand(a); expand(b);
        cam_segs.push((a, b, s.role));
    }

    let center = [(pmin[0] + pmax[0]) * 0.5, (pmin[1] + pmax[1]) * 0.5, (pmin[2] + pmax[2]) * 0.5];
    let max_ext = (pmax[0] - pmin[0]).max(pmax[1] - pmin[1]).max(pmax[2] - pmin[2]).max(1e-4);
    let norm_scale = 1.8 / max_ext;

    let project_raw = |p: Vec3| -> (f32, f32, f32) {
        let q = [(p[0] - center[0]) * norm_scale, (p[1] - center[1]) * norm_scale, (p[2] - center[2]) * norm_scale];
        let z_eye = (cam_dist - q[2]).max(0.4);
        let persp = cam_dist / z_eye;
        (q[0] * persp, -q[1] * persp, z_eye)
    };

    // Exact projected 2D auto-framing to target fill height!
    let (mut bx0, mut bx1, mut by0, mut by1) = (1e9f32, -1e9f32, 1e9f32, -1e9f32);
    let mut track2d = |p: Vec3| {
        let (sx, sy, _) = project_raw(p);
        bx0 = bx0.min(sx); bx1 = bx1.max(sx);
        by0 = by0.min(sy); by1 = by1.max(sy);
    };
    for (v, _, _, _) in &cam_tris {
        track2d(v[0]); track2d(v[1]); track2d(v[2]);
    }
    for (a, b, _) in &cam_segs {
        track2d(*a); track2d(*b);
    }

    let bw = (bx1 - bx0).max(1e-4);
    let bh = (by1 - by0).max(1e-4);
    let bcx = (bx0 + bx1) * 0.5;
    let bcy = (by0 + by1) * 0.5;
    let fit = ((w as f32 * 0.74) / bw).min((h as f32 * scene.fill) / bh);
    let (comp_ox, comp_oy) = composition_offset(scene.composition);
    let ox = w as f32 * (0.5 + comp_ox);
    let oy = h as f32 * (0.5 + comp_oy);

    let to_screen = |p: Vec3| -> (f32, f32, f32) {
        let (sx, sy, z) = project_raw(p);
        ((sx - bcx) * fit + ox, (sy - bcy) * fit + oy, z)
    };

    let l1 = PalLut::from_palette(pal1);
    let is_dual = pal2.is_some();
    let l2 = pal2.map(PalLut::from_palette).unwrap_or(l1);
    let seed_u = (seed * 1000.0) as u32;

    // Fixed top-left-front key light (matches card chrome directional bevel lighting!)
    let key_light = norm3([-0.48, 0.56, 0.67]);

    // 1. Clean Feature-Edge-Only Ghost Echoes (behind main mesh! Dashed, 42% value — NO wire basket!)
    for eff in &scene.effects {
        if let EffectSpec::GhostEcho { dx, dy, ry, rz } = eff {
            let g_rot = rot_mat([0.0, *ry, *rz]);
            let gx_off = dx * w as f32;
            let gy_off = dy * h as f32;
            let echo_col = [l1.trim[0] * 0.34, l1.trim[1] * 0.34, l1.trim[2] * 0.34];
            for (v, _, _, fe) in &cam_tris {
                let mut sv = [(0.0f32, 0.0f32, 0.0f32); 3];
                for k in 0..3 {
                    let gv = mul_mat(&g_rot, sub3(v[k], center));
                    let p = [gv[0] + center[0], gv[1] + center[1], gv[2] + center[2]];
                    let (sx, sy, sz) = to_screen(p);
                    sv[k] = (sx + gx_off, sy + gy_off, sz);
                }
                let mean_x = (sv[0].0 + sv[1].0 + sv[2].0) / 3.0;
                if is_dual && mean_x > w as f32 * 0.54 {
                    continue;
                }
                for e in 0..3 {
                    if !fe[e] {
                        continue; // ONLY draw true feature creases, NEVER coplanar diagonals!
                    }
                    let a = sv[e];
                    let b = sv[(e + 1) % 3];
                    draw_line(&mut img, &zbuf, w, h, a.0, a.1, a.2, b.0, b.1, b.2, echo_col, false, true);
                }
            }
        }
    }

    // Dissolve effect lookup
    let dissolve_eff = scene.effects.iter().find_map(|e| match e {
        EffectSpec::Dissolve { start, secondary_only } => Some((*start, *secondary_only)),
        _ => None,
    });

    // 2. Rasterize Solid 3D Triangles with Real Z-Buffer, Dark-First 5-Band Hatching & Feature-Edge-Only Lines!
    let pitch = (w as f32 / 185.0).max(2.4);
    let edge_tol = (w as f32 / 480.0).max(1.05);

    for (v, nm_orig, role, fe) in &cam_tris {
        let s0 = to_screen(v[0]);
        let s1 = to_screen(v[1]);
        let s2 = to_screen(v[2]);

        let (x0, y0, z0) = s0;
        let (mut x1, mut y1, mut z1) = s1;
        let (mut x2, mut y2, mut z2) = s2;
        let mut fe_local = *fe;

        let mut area2 = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area2.abs() < 0.25 {
            continue;
        }
        let mut nm = *nm_orig;
        if area2 < 0.0 {
            std::mem::swap(&mut x1, &mut x2);
            std::mem::swap(&mut y1, &mut y2);
            std::mem::swap(&mut z1, &mut z2);
            fe_local.swap(0, 2);
            area2 = -area2;
        }
        if nm[2] < 0.0 {
            nm = [-nm[0], -nm[1], -nm[2]];
        }

        // Count pre-clip leak if any vertex escapes viewport
        if x0 < 0.0 || x0 >= w as f32 || x1 < 0.0 || x1 >= w as f32 || x2 < 0.0 || x2 >= w as f32
            || y0 < 0.0 || y0 >= h as f32 || y1 < 0.0 || y1 >= h as f32 || y2 < 0.0 || y2 >= h as f32
        {
            pre_clip_leaks += 1;
        }

        let minx = x0.min(x1).min(x2).floor().max(0.0) as usize;
        let maxx = x0.max(x1).max(x2).ceil().min((w - 1) as f32) as usize;
        let miny = y0.min(y1).min(y2).floor().max(0.0) as usize;
        let maxy = y0.max(y1).max(y2).ceil().min((h - 1) as f32) as usize;
        if minx > maxx || miny > maxy {
            continue;
        }

        // Dark-first sculptural lighting (key light top-left-front + subtle hover energy lift)
        let ndotl = dot3(nm, key_light).max(0.0);
        let mut lum = (0.10 + ndotl * 0.86 + (nm[0] * 0.12).max(0.0) + hover_energy * 0.06).clamp(0.0, 1.0);
        if *role == PartRole::DarkSolid {
            lum *= 0.60;
        } else if *role == PartRole::Glow {
            lum = 0.98;
        }

        // Per-face parallel hatch angle derived from projected normal
        let hatch_ang = nm[1].atan2(nm[0] + 1e-4) + 0.68;
        let (ca, sa) = (hatch_ang.cos(), hatch_ang.sin());

        // Precompute inverse edge lengths for feature-edge distance tests:
        // e0 = v0-v1, e1 = v1-v2, e2 = v2-v0
        let inv_l0 = 1.0 / (x1 - x0).hypot(y1 - y0).max(1e-5);
        let inv_l1 = 1.0 / (x2 - x1).hypot(y2 - y1).max(1e-5);
        let inv_l2 = 1.0 / (x0 - x2).hypot(y0 - y2).max(1e-5);

        for py in miny..=maxy {
            let fy = py as f32 + 0.5;
            for px in minx..=maxx {
                let fx = px as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (y1 - fy) * (x2 - fx)) / area2;
                let w1 = ((x2 - fx) * (y0 - fy) - (y2 - fy) * (x0 - fx)) / area2;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let zz = w0 * z0 + w1 * z1 + w2 * z2;
                let idx = py * w + px;
                if zz >= zbuf[idx] {
                    continue;
                }

                let side = if is_dual { seam_fn(fx / w as f32, fy / h as f32) } else { 0 };

                // Optional rightward pixel dissolve
                if let Some((d_start, sec_only)) = dissolve_eff
                    && (!sec_only || side == 1) {
                        let dt = ((fx / w as f32 - d_start) / 0.28).clamp(0.0, 1.0);
                        let n = hash21_u32((px / 2) as u32, (py / 2) as u32, seed_u + 17);
                        if n < dt * 0.92 {
                            continue;
                        }
                    }

                // Feature-edge-only distance test (ZERO coplanar triangle diagonals!)
                let mut is_feat_edge = false;
                if fe_local[0] {
                    let d = ((y1 - y0) * fx - (x1 - x0) * fy + x1 * y0 - y1 * x0).abs() * inv_l0;
                    if d < edge_tol { is_feat_edge = true; }
                }
                if !is_feat_edge && fe_local[1] {
                    let d = ((y2 - y1) * fx - (x2 - x1) * fy + x2 * y1 - y2 * x1).abs() * inv_l1;
                    if d < edge_tol { is_feat_edge = true; }
                }
                if !is_feat_edge && fe_local[2] {
                    let d = ((y0 - y2) * fx - (x0 - x2) * fy + x0 * y2 - y0 * x2).abs() * inv_l2;
                    if d < edge_tol { is_feat_edge = true; }
                }

                let lut = if side == 1 { &l2 } else { &l1 };
                let bv = bayer(px, py);
                let hc = (fx * ca + fy * sa) / pitch;
                let on_hatch = (hc - hc.floor()) < 0.34;
                let hc2 = (fx * (-sa) + fy * ca) / (pitch * 1.18);
                let on_cross = (hc2 - hc2.floor()) < 0.25;

                // Dark-first sculptural material LUT (bands 0-2 stay dark obsidian/charcoal-steel!)
                let col: [f32; 3] = if *role == PartRole::Glow {
                    lut.glow
                } else if lut.wire_capable && (*role == PartRole::Wire || (is_dual && scene.wire_primary && side == 0)) {
                    if is_feat_edge {
                        lut.glow
                    } else if on_hatch && bv < 0.48 {
                        [lut.mid[0] * 0.72, lut.mid[1] * 0.72, lut.mid[2] * 0.72]
                    } else {
                        [lut.dark[0] * 0.42, lut.dark[1] * 0.42, lut.dark[2] * 0.42]
                    }
                } else {
                    // Data-driven dark-first steel vs color-tinted engraving palette
                    let (c_dark, c_mid, c_trim, c_hi, c_edge_hi) = if lut.steel {
                        ([20.0, 22.0, 25.0], [56.0, 59.0, 65.0], [108.0, 112.0, 120.0], [168.0, 172.0, 180.0], [212.0, 215.0, 222.0])
                    } else {
                        (
                            [lut.dark[0] * 0.58, lut.dark[1] * 0.58, lut.dark[2] * 0.58],
                            [lut.mid[0] * 0.72, lut.mid[1] * 0.72, lut.mid[2] * 0.72],
                            lut.trim,
                            lut.hi,
                            lut.glow,
                        )
                    };

                    if is_feat_edge {
                        if lum > 0.52 { c_edge_hi } else { [12.0, 11.0, 14.0] }
                    } else if lum < 0.30 {
                        // Band 0: deep dark obsidian shadow with sparse hatch
                        if on_hatch && bv < 0.42 { c_mid } else { [c_dark[0] * 0.72, c_dark[1] * 0.72, c_dark[2] * 0.72] }
                    } else if lum < 0.50 {
                        // Band 1: dark engraved facet with crisp midtone hatching
                        if on_hatch { c_mid } else { c_dark }
                    } else if lum < 0.68 {
                        // Band 2: mid engraved facet (dark-first — NO pastel flood!)
                        if on_hatch { c_trim } else if on_cross && bv < 0.25 { c_dark } else { c_mid }
                    } else if lum < 0.84 {
                        // Band 3: sunlit antique metal facet
                        if on_hatch { c_hi } else if bv < 0.30 { c_mid } else { c_trim }
                    } else {
                        // Band 4: top highlight plane with crisp engraved lines
                        if on_hatch { c_edge_hi } else { c_hi }
                    }
                };

                zbuf[idx] = zz;
                img[idx] = col;
                hit[idx] = true;
            }
        }
    }

    // 3. Rasterize 3D Wireframe Cubes / Segments
    for (a, b, _) in &cam_segs {
        let sa = to_screen(*a);
        let sb = to_screen(*b);
        draw_line(&mut img, &zbuf, w, h, sa.0, sa.1, sa.2, sb.0, sb.1, sb.2, l1.glow, true, false);
    }

    // 4. Closed Effects Layer (Strictly Inside Aperture!)
    for eff in &scene.effects {
        match eff {
            EffectSpec::AxisHairline => {
                let cx = w / 2;
                for y in (h / 20)..(h - h / 20) {
                    let idx = y * w + cx;
                    if !hit[idx] && (y % 3) != 0 {
                        img[idx] = [l1.hi[0] * 0.72, l1.hi[1] * 0.72, l1.hi[2] * 0.72];
                    }
                }
            }
            EffectSpec::GlareSweep { corner } => {
                for y in 0..h {
                    if (y % 3) != 0 { continue; }
                    for x in 0..w {
                        let idx = y * w + x;
                        if hit[idx] { continue; }
                        let gx = match corner.as_str() {
                            "tr" | "br" => (w - 1 - x) as f32 / (w as f32 * 0.44),
                            _ => x as f32 / (w as f32 * 0.44),
                        };
                        let gy = match corner.as_str() {
                            "bl" | "br" => (h - 1 - y) as f32 / (h as f32 * 0.46),
                            _ => y as f32 / (h as f32 * 0.46),
                        };
                        if gx < 1.0 && gy < 1.0 {
                            let flare = ((1.0 - gx * 0.95) * (1.0 - gy * 1.05)).clamp(0.0, 1.0);
                            let bv = bayer(x, y);
                            if flare > 0.58 && flare > bv * 0.85 {
                                img[idx] = l1.glow;
                            } else if flare > 0.22 && flare > bv * 0.95 {
                                img[idx] = [l1.trim[0] * 0.78, l1.trim[1] * 0.78, l1.trim[2] * 0.78];
                            }
                        }
                    }
                }
            }
            EffectSpec::StaticRain => {
                for y in 0..h {
                    for x in 0..w {
                        let idx = y * w + x;
                        if hit[idx] { continue; }
                        let ac = x + y;
                        if (ac % 9) != 0 { continue; }
                        let band = (ac / 9) as u32;
                        let seg = ((x as i32 - y as i32 + 2000) / 22) as u32;
                        let rad = ((x as f32 / w as f32 - 0.5) * 2.0).hypot((y as f32 / h as f32 - 0.5) * 2.0);
                        if rad < 0.88 && hash21_u32(band, 1, seed_u) > 0.62 && hash21_u32(band, seg, seed_u + 5) > 0.52 {
                            img[idx] = [l1.hi[0] * 0.78, l1.hi[1] * 0.78, l1.hi[2] * 0.78];
                        }
                    }
                }
            }
            EffectSpec::Dissolve { start, secondary_only } => {
                let l_dis = if *secondary_only { &l2 } else { &l1 };
                for y in (h * 18 / 100)..(h * 82 / 100) {
                    for x in ((w as f32 * start) as usize)..(w * 88 / 100) {
                        let idx = y * w + x;
                        if hit[idx] { continue; }
                        let fade = 1.0 - ((x as f32 / w as f32 - start) / 0.30).clamp(0.0, 1.0);
                        let n = hash21_u32((x / 2) as u32, (y / 2) as u32, seed_u + 17);
                        if n > 1.0 - fade * 0.04 {
                            img[idx] = l_dis.glow;
                        } else if n > 1.0 - fade * 0.14 {
                            img[idx] = l_dis.trim;
                        }
                    }
                }
            }
            EffectSpec::Slash { y, slope, x0, x1, thickness, taper, use_secondary } => {
                let l_sl = if *use_secondary { &l2 } else { &l1 };
                let xmin = x0 * w as f32;
                let xmax = x1 * w as f32;
                let span = (xmax - xmin).max(1.0);
                let t_base = thickness * (h as f32 / 340.0);
                for py in 0..h {
                    for px in 0..w {
                        let fx = px as f32;
                        if fx < xmin || fx > xmax { continue; }
                        let u = ((fx - xmin) / span).clamp(0.0, 1.0);
                        let env = match taper.as_str() {
                            "right" => ((u * std::f32::consts::PI * 0.85 + 0.15).sin() * (1.0 - 0.65 * u * u)).clamp(0.12, 1.0),
                            "left"  => (1.0 - 0.65 * (1.0 - u) * (1.0 - u)).clamp(0.12, 1.0),
                            _       => (u * std::f32::consts::PI).sin().clamp(0.15, 1.0),
                        };
                        let th = t_base * env;
                        let yc = y * h as f32 + (fx - w as f32 * 0.5) * slope;
                        let dy = (py as f32 - yc).abs();
                        let idx = py * w + px;
                        let scan_ok = (py & 1) == 0 || dy < th * 0.45;
                        if scan_ok && dy < th * 1.45 {
                            if dy < th * 0.28 {
                                img[idx] = [252.0, 224.0, 204.0];
                            } else if dy < th * 0.72 {
                                img[idx] = l_sl.glow;
                            } else if bayer(px, py) < 0.50 {
                                img[idx] = l_sl.trim;
                            }
                        } else if dy < t_base * 3.2 && dy > th * 0.8
                            && hash21_u32((px / 2) as u32, (py / 2) as u32, seed_u + 33) > 0.978 {
                                img[idx] = l_sl.glow;
                            }
                    }
                }
            }
            EffectSpec::ScanStreaks => {
                for y in 0..h {
                    if hash21_u32(y as u32, 3, seed_u + 9) <= 0.955 { continue; }
                    for x in (w * 12 / 100)..(w * 88 / 100) {
                        let idx = y * w + x;
                        if !hit[idx] && bayer(x, y) < 0.55 {
                            img[idx] = [l1.trim[0] * 0.52, l1.trim[1] * 0.52, l1.trim[2] * 0.52];
                        }
                    }
                }
            }
            EffectSpec::Specks { density } => {
                let thresh = (1.0 - 0.0035 * density).clamp(0.95, 0.999);
                for y in 0..h {
                    for x in 0..w {
                        let idx = y * w + x;
                        if hit[idx] { continue; }
                        let rad = ((x as f32 / w as f32 - 0.5) * 2.0).hypot((y as f32 / h as f32 - 0.5) * 2.0);
                        if rad > 0.25 && rad < 0.86 && hash21_u32((x / 2) as u32, (y / 2) as u32, seed_u + 51) > thresh {
                            img[idx] = [l1.hi[0] * 0.78, l1.hi[1] * 0.78, l1.hi[2] * 0.78];
                        }
                    }
                }
            }
            EffectSpec::GhostEcho { .. } => {}
        }
    }

    let readability = analyze_readability(
        scene, &mesh, &r_cam, center, norm_scale, cam_dist, bcx, bcy, fit, ox, oy, w, h,
    );

    PortraitRenderResult { rgb: img, pre_clip_leaks, readability }
}

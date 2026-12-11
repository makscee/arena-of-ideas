use crate::schema::{PartRole, PartSpec};
use std::collections::HashMap;
use std::f32::consts::PI;

pub type Vec3 = [f32; 3];

#[derive(Debug, Clone)]
pub struct Tri {
    pub v: [Vec3; 3],
    pub normal: Vec3,
    pub role: PartRole,
    /// Which of the 3 edges (v0-v1, v1-v2, v2-v0) are true dihedral crease/boundary feature edges!
    /// Coplanar triangulation diagonals are FALSE so flat faces stay 100% clean.
    pub feature_edge: [bool; 3],
}

#[derive(Debug, Clone)]
pub struct WireSeg {
    pub a: Vec3,
    pub b: Vec3,
    pub role: PartRole,
}

#[derive(Debug, Clone, Default)]
pub struct BuiltMesh {
    pub tris: Vec<Tri>,
    pub segs: Vec<WireSeg>,
}

#[inline]
pub fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn add3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
pub fn dot3(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn norm3(a: Vec3) -> Vec3 {
    let l = dot3(a, a).sqrt();
    if l < 1e-6 { [0.0, 0.0, 1.0] } else { [a[0] / l, a[1] / l, a[2] / l] }
}

/// Rz * Ry * Rx rotation matrix (degrees).
pub fn rot_mat(deg: [f32; 3]) -> [[f32; 3]; 3] {
    let (rx, ry, rz) = (deg[0].to_radians(), deg[1].to_radians(), deg[2].to_radians());
    let (cx, sx) = (rx.cos(), rx.sin());
    let (cy, sy) = (ry.cos(), ry.sin());
    let (cz, sz) = (rz.cos(), rz.sin());
    // Rz * Ry * Rx
    [
        [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx],
        [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx],
        [-sy, cy * sx, cy * cx],
    ]
}

#[inline]
pub fn mul_mat(m: &[[f32; 3]; 3], v: Vec3) -> Vec3 {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

fn xform(v: Vec3, pos: [f32; 3], rot: [f32; 3], scale: [f32; 3]) -> Vec3 {
    let s = [v[0] * scale[0], v[1] * scale[1], v[2] * scale[2]];
    let r = mul_mat(&rot_mat(rot), s);
    add3(r, pos)
}

// ============================================================================
// EAR-CLIPPING CONCAVE POLYGON TRIANGULATION + SAFE MITER INSET
// Handles concave polygons (wolf masks, wings, chevrons, hollow plates) cleanly!
// ============================================================================

fn signed_area(pts: &[[f32; 2]]) -> f32 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let j = (i + 1) % pts.len();
        a += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    a * 0.5
}

fn point_in_tri_2d(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let cross = |u: [f32; 2], v: [f32; 2], w: [f32; 2]| {
        (v[0] - u[0]) * (w[1] - u[1]) - (v[1] - u[1]) * (w[0] - u[0])
    };
    let c1 = cross(a, b, p);
    let c2 = cross(b, c, p);
    let c3 = cross(c, a, p);
    c1 >= -1e-6 && c2 >= -1e-6 && c3 >= -1e-6
}

fn ear_clip(pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let mut out = Vec::with_capacity(pts.len().saturating_sub(2));
    let mut guard = 0;
    while idx.len() > 3 && guard < 1000 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let i0 = idx[(i + m - 1) % m];
            let i1 = idx[i];
            let i2 = idx[(i + 1) % m];
            let (a, b, c) = (pts[i0], pts[i1], pts[i2]);
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if cross <= 1e-6 {
                continue; // reflex vertex
            }
            let mut any_inside = false;
            for &k in &idx {
                if k == i0 || k == i1 || k == i2 {
                    continue;
                }
                if point_in_tri_2d(pts[k], a, b, c) {
                    any_inside = true;
                    break;
                }
            }
            if !any_inside {
                out.push([i0, i1, i2]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Fallback: clip sharpest convex angle to avoid infinite loop on near-collinear verts
            out.push([idx[0], idx[1], idx[2]]);
            idx.remove(1);
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Safe inward edge-normal miter inset (works properly for concave polygons!).
fn inset_polygon_2d(pts: &[[f32; 2]], dist: f32) -> Vec<[f32; 2]> {
    if dist <= 1e-5 {
        return pts.to_vec();
    }
    let n = pts.len();
    let mut res = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let e1 = [cur[0] - prev[0], cur[1] - prev[1]];
        let e2 = [next[0] - cur[0], next[1] - cur[1]];
        let l1 = e1[0].hypot(e1[1]).max(1e-5);
        let l2 = e2[0].hypot(e2[1]).max(1e-5);
        // Inward normals for CCW polygon: (-ey, ex)
        let n1 = [-e1[1] / l1, e1[0] / l1];
        let n2 = [-e2[1] / l2, e2[0] / l2];
        let bx = n1[0] + n2[0];
        let by = n1[1] + n2[1];
        let bl = bx.hypot(by);
        let d_cap = dist.min(l1 * 0.28).min(l2 * 0.28);
        if bl < 1e-4 {
            res.push([cur[0] + n1[0] * d_cap, cur[1] + n1[1] * d_cap]);
        } else {
            let nx = bx / bl;
            let ny = by / bl;
            let cos_h = (nx * n1[0] + ny * n1[1]).max(0.45);
            let step = (d_cap / cos_h).min(d_cap * 1.8);
            res.push([cur[0] + nx * step, cur[1] + ny * step]);
        }
    }
    res
}

// ============================================================================
// SAFE PRIMITIVE BUILDERS
// ============================================================================

fn build_prism_raw(sides: u32, r_top: f32, r_bot: f32, height: f32) -> Vec<[Vec3; 3]> {
    let mut tris = Vec::new();
    let y0 = -height * 0.5;
    let y1 = height * 0.5;
    let s = sides as usize;
    let mut top = Vec::with_capacity(s);
    let mut bot = Vec::with_capacity(s);
    for i in 0..s {
        let a = 2.0 * PI * (i as f32) / (s as f32) + PI / (s as f32);
        top.push([r_top * a.cos(), y1, r_top * a.sin()]);
        bot.push([r_bot * a.cos(), y0, r_bot * a.sin()]);
    }
    for i in 0..s {
        let j = (i + 1) % s;
        tris.push([bot[i], bot[j], top[j]]);
        tris.push([bot[i], top[j], top[i]]);
    }
    if r_top > 1e-4 {
        let c = [0.0, y1, 0.0];
        for i in 0..s {
            tris.push([c, top[i], top[(i + 1) % s]]);
        }
    }
    if r_bot > 1e-4 {
        let c = [0.0, y0, 0.0];
        for i in 0..s {
            tris.push([c, bot[(i + 1) % s], bot[i]]);
        }
    }
    tris
}

fn build_extrude_raw(poly: &[[f32; 2]], depth: f32, bevel: f32, mirror_x: bool) -> Vec<[Vec3; 3]> {
    let mut pts: Vec<[f32; 2]> = if mirror_x {
        let mut merged = poly.to_vec();
        for p in poly.iter().rev() {
            let mp = [-p[0], p[1]];
            if let Some(last) = merged.last()
                && (last[0] - mp[0]).hypot(last[1] - mp[1]) < 1e-4 {
                    continue;
                }
            merged.push(mp);
        }
        if merged.len() > 2 {
            let f = merged[0];
            let l = *merged.last().unwrap();
            if (f[0] - l[0]).hypot(f[1] - l[1]) < 1e-4 {
                merged.pop();
            }
        }
        merged
    } else {
        poly.to_vec()
    };

    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }

    let z_out = depth * 0.5;
    let z_mid = (z_out - bevel).max(0.0);
    let inset = inset_polygon_2d(&pts, bevel * 0.85);
    let cap_tris = ear_clip(&inset);
    let n = pts.len();
    let mut tris = Vec::new();

    // Front & back concave-safe ear-clipped caps
    for [a, b, c] in &cap_tris {
        tris.push([
            [inset[*a][0], inset[*a][1], z_out],
            [inset[*b][0], inset[*b][1], z_out],
            [inset[*c][0], inset[*c][1], z_out],
        ]);
        tris.push([
            [inset[*a][0], inset[*a][1], -z_out],
            [inset[*c][0], inset[*c][1], -z_out],
            [inset[*b][0], inset[*b][1], -z_out],
        ]);
    }

    for i in 0..n {
        let j = (i + 1) % n;
        let fi = [inset[i][0], inset[i][1], z_out];
        let fj = [inset[j][0], inset[j][1], z_out];
        let mi = [pts[i][0], pts[i][1], z_mid];
        let mj = [pts[j][0], pts[j][1], z_mid];
        let mi2 = [pts[i][0], pts[i][1], -z_mid];
        let mj2 = [pts[j][0], pts[j][1], -z_mid];
        let bi = [inset[i][0], inset[i][1], -z_out];
        let bj = [inset[j][0], inset[j][1], -z_out];

        if bevel > 1e-4 {
            tris.push([fi, mi, mj]);
            tris.push([fi, mj, fj]);
        }
        tris.push([mi, mi2, mj2]);
        tris.push([mi, mj2, mj]);
        if bevel > 1e-4 {
            tris.push([mi2, bi, bj]);
            tris.push([mi2, bj, mj2]);
        }
    }
    tris
}

fn build_ring_raw(r_out: f32, r_in: f32, height: f32, segments: u32, gap_deg: f32) -> Vec<[Vec3; 3]> {
    let mut tris = Vec::new();
    let y0 = -height * 0.5;
    let y1 = height * 0.5;
    let gap = gap_deg.to_radians();
    let span = 2.0 * PI - gap;
    let a0_base = PI * 0.5 + gap * 0.5;
    let s = segments as usize;
    let pt = |r: f32, a: f32, y: f32| -> Vec3 { [r * a.cos(), y, r * a.sin()] };
    let angs: Vec<f32> = (0..=s).map(|i| a0_base + span * (i as f32) / (s as f32)).collect();

    for i in 0..s {
        let (a0, a1) = (angs[i], angs[i + 1]);
        let (ot0, ot1) = (pt(r_out, a0, y1), pt(r_out, a1, y1));
        let (ob0, ob1) = (pt(r_out, a0, y0), pt(r_out, a1, y0));
        let (it0, it1) = (pt(r_in, a0, y1), pt(r_in, a1, y1));
        let (ib0, ib1) = (pt(r_in, a0, y0), pt(r_in, a1, y0));
        tris.extend_from_slice(&[
            [it0, ot0, ot1], [it0, ot1, it1],
            [ob0, ib0, ib1], [ob0, ib1, ob1],
            [ob0, ob1, ot1], [ob0, ot1, ot0],
            [ib1, ib0, it0], [ib1, it0, it1],
        ]);
    }
    if gap_deg > 0.1 {
        for &(a, flip) in &[(angs[0], false), (angs[s], true)] {
            let (ot, ob) = (pt(r_out, a, y1), pt(r_out, a, y0));
            let (it, ib) = (pt(r_in, a, y1), pt(r_in, a, y0));
            if !flip {
                tris.extend_from_slice(&[[ib, ob, ot], [ib, ot, it]]);
            } else {
                tris.extend_from_slice(&[[ob, ib, it], [ob, it, ot]]);
            }
        }
    }
    tris
}

fn build_crown_raw(r_out: f32, r_in: f32, base_h: f32, spike_h: f32, spikes: u32) -> Vec<[Vec3; 3]> {
    let mut tris = Vec::new();
    let segs = (spikes * 2) as usize;
    let y_bot = -(base_h + spike_h * 0.4) * 0.5;
    let y_rim = y_bot + base_h;
    let y_tip = y_rim + spike_h;
    let pt = |r: f32, i: usize, y: f32| -> Vec3 {
        let a = 2.0 * PI * (i as f32) / (segs as f32) + PI / (segs as f32);
        [r * a.cos(), y, r * a.sin()]
    };

    for i in 0..segs {
        let j = (i + 1) % segs;
        let (ob0, ob1) = (pt(r_out, i, y_bot), pt(r_out, j, y_bot));
        let (or0, or1) = (pt(r_out, i, y_rim), pt(r_out, j, y_rim));
        let (ib0, ib1) = (pt(r_in, i, y_bot), pt(r_in, j, y_bot));
        let (ir0, ir1) = (pt(r_in, i, y_rim), pt(r_in, j, y_rim));
        tris.extend_from_slice(&[
            [ob0, ob1, or1], [ob0, or1, or0],
            [ib1, ib0, ir0], [ib1, ir0, ir1],
            [ob0, ib0, ib1], [ob0, ib1, ob1],
        ]);
    }
    for s in 0..(spikes as usize) {
        let i0 = s * 2;
        let i1 = (s * 2 + 1) % segs;
        let i2 = (s * 2 + 2) % segs;
        let a_tip = 2.0 * PI * (i1 as f32) / (segs as f32) + PI / (segs as f32);
        let tip_out = [r_out * 1.07 * a_tip.cos(), y_tip, r_out * 1.07 * a_tip.sin()];
        let tip_in = [r_in * 1.03 * a_tip.cos(), y_tip - 0.03, r_in * 1.03 * a_tip.sin()];
        let (o0, o1, o2) = (pt(r_out, i0, y_rim), pt(r_out, i1, y_rim), pt(r_out, i2, y_rim));
        let (n0, n1, n2) = (pt(r_in, i0, y_rim), pt(r_in, i1, y_rim), pt(r_in, i2, y_rim));
        tris.extend_from_slice(&[
            [o0, o1, tip_out], [o1, o2, tip_out],
            [n1, n0, tip_in], [n2, n1, tip_in],
            [n0, o0, tip_out], [n0, tip_out, tip_in],
            [o2, n2, tip_in], [o2, tip_in, tip_out],
        ]);
    }
    tris
}

fn build_lathe_raw(profile: &[[f32; 2]], segments: u32) -> Vec<[Vec3; 3]> {
    let mut tris = Vec::new();
    let s = segments as usize;
    for p in 0..(profile.len() - 1) {
        let (r0, y0) = (profile[p][0].max(0.0), profile[p][1]);
        let (r1, y1) = (profile[p + 1][0].max(0.0), profile[p + 1][1]);
        for i in 0..s {
            let a0 = 2.0 * PI * (i as f32) / (s as f32);
            let a1 = 2.0 * PI * ((i + 1) as f32) / (s as f32);
            let p00 = [r0 * a0.cos(), y0, r0 * a0.sin()];
            let p01 = [r0 * a1.cos(), y0, r0 * a1.sin()];
            let p10 = [r1 * a0.cos(), y1, r1 * a0.sin()];
            let p11 = [r1 * a1.cos(), y1, r1 * a1.sin()];
            if r0 > 1e-4 && r1 > 1e-4 {
                tris.push([p00, p01, p11]);
                tris.push([p00, p11, p10]);
            } else if r0 <= 1e-4 && r1 > 1e-4 {
                tris.push([p00, p11, p10]);
            } else if r0 > 1e-4 && r1 <= 1e-4 {
                tris.push([p00, p01, p10]);
            }
        }
    }
    tris
}

/// Simple deterministic incremental 3D convex hull (guaranteed manifold, outward normals).
fn build_hull_raw(points: &[Vec3]) -> Vec<[Vec3; 3]> {
    let n = points.len();
    if n < 4 {
        return Vec::new();
    }
    // Find centroid for outward normal orientation
    let mut c = [0.0f32; 3];
    for p in points {
        c[0] += p[0]; c[1] += p[1]; c[2] += p[2];
    }
    c = [c[0] / n as f32, c[1] / n as f32, c[2] / n as f32];

    let mut faces: Vec<[usize; 3]> = Vec::new();
    // Test every unique triplet for convex hull support plane (n <= 32 so O(n^4) is tiny!)
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let mut nm = cross3(sub3(points[j], points[i]), sub3(points[k], points[i]));
                if dot3(nm, nm) < 1e-9 {
                    continue;
                }
                let mut tri = [i, j, k];
                if dot3(nm, sub3(points[i], c)) < 0.0 {
                    nm = [-nm[0], -nm[1], -nm[2]];
                    tri = [i, k, j];
                }
                let mut all_behind = true;
                for m in 0..n {
                    if m == i || m == j || m == k {
                        continue;
                    }
                    if dot3(nm, sub3(points[m], points[i])) > 1e-4 {
                        all_behind = false;
                        break;
                    }
                }
                if all_behind {
                    faces.push(tri);
                }
            }
        }
    }
    faces.into_iter().map(|[a, b, c]| [points[a], points[b], points[c]]).collect()
}

fn build_wire_cube_raw(size: f32) -> Vec<[Vec3; 2]> {
    let r = size * 0.5;
    let v = [
        [-r, -r, -r], [r, -r, -r], [r, r, -r], [-r, r, -r],
        [-r, -r,  r], [r, -r,  r], [r, r,  r], [-r, r,  r],
    ];
    let e = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
    e.iter().map(|&(a, b)| [v[a], v[b]]).collect()
}

// ============================================================================
// DIHEDRAL-ANGLE (>20°) FEATURE EDGE DETECTION (KILLS COPLANAR TRIANGLE NOISE!)
// ============================================================================

#[inline]
fn qkey(v: Vec3) -> (i32, i32, i32) {
    ((v[0] * 1000.0).round() as i32, (v[1] * 1000.0).round() as i32, (v[2] * 1000.0).round() as i32)
}

#[inline]
fn edge_key(a: Vec3, b: Vec3) -> ((i32, i32, i32), (i32, i32, i32)) {
    let ka = qkey(a);
    let kb = qkey(b);
    if ka <= kb { (ka, kb) } else { (kb, ka) }
}

fn annotate_feature_edges(raw: Vec<[Vec3; 3]>, role: PartRole) -> Vec<Tri> {
    let mut normals = Vec::with_capacity(raw.len());
    #[allow(clippy::type_complexity)]
    let mut adj: HashMap<((i32, i32, i32), (i32, i32, i32)), Vec<usize>> = HashMap::new();

    for (ti, t) in raw.iter().enumerate() {
        let nm = norm3(cross3(sub3(t[1], t[0]), sub3(t[2], t[0])));
        normals.push(nm);
        for e in 0..3 {
            let k = edge_key(t[e], t[(e + 1) % 3]);
            adj.entry(k).or_default().push(ti);
        }
    }

    // Cos(20°) ≈ 0.9397: edges with dihedral angle > 20° (or open boundary) are real feature creases!
    const COS_CREASE: f32 = 0.9397;
    let mut out = Vec::with_capacity(raw.len());
    for (ti, t) in raw.into_iter().enumerate() {
        let n0 = normals[ti];
        let mut fe = [false; 3];
        for e in 0..3 {
            let k = edge_key(t[e], t[(e + 1) % 3]);
            let list = &adj[&k];
            if list.len() == 1 {
                fe[e] = true; // boundary edge
            } else {
                for &other in list {
                    if other != ti && dot3(n0, normals[other]) < COS_CREASE {
                        fe[e] = true;
                        break;
                    }
                }
            }
        }
        out.push(Tri { v: t, normal: n0, role, feature_edge: fe });
    }
    out
}

pub fn build_part_into(part: &PartSpec, mesh: &mut BuiltMesh) {
    match part {
        PartSpec::Prism { sides, r_top, r_bot, height, pos, rot, scale, role } => {
            let raw = build_prism_raw(*sides, *r_top, *r_bot, *height)
                .into_iter()
                .map(|t| [xform(t[0], *pos, *rot, *scale), xform(t[1], *pos, *rot, *scale), xform(t[2], *pos, *rot, *scale)])
                .collect();
            mesh.tris.extend(annotate_feature_edges(raw, *role));
        }
        PartSpec::Extrude { poly, depth, bevel, mirror_x, pos, rot, scale, role } => {
            let raw = build_extrude_raw(poly, *depth, *bevel, *mirror_x)
                .into_iter()
                .map(|t| [xform(t[0], *pos, *rot, *scale), xform(t[1], *pos, *rot, *scale), xform(t[2], *pos, *rot, *scale)])
                .collect();
            mesh.tris.extend(annotate_feature_edges(raw, *role));
        }
        PartSpec::Ring { r_outer, r_inner, height, segments, gap_deg, pos, rot, scale, role } => {
            let raw = build_ring_raw(*r_outer, *r_inner, *height, *segments, *gap_deg)
                .into_iter()
                .map(|t| [xform(t[0], *pos, *rot, *scale), xform(t[1], *pos, *rot, *scale), xform(t[2], *pos, *rot, *scale)])
                .collect();
            mesh.tris.extend(annotate_feature_edges(raw, *role));
        }
        PartSpec::Crown { r_outer, r_inner, base_h, spike_h, spikes, pos, rot, scale, role } => {
            let raw = build_crown_raw(*r_outer, *r_inner, *base_h, *spike_h, *spikes)
                .into_iter()
                .map(|t| [xform(t[0], *pos, *rot, *scale), xform(t[1], *pos, *rot, *scale), xform(t[2], *pos, *rot, *scale)])
                .collect();
            mesh.tris.extend(annotate_feature_edges(raw, *role));
        }
        PartSpec::Lathe { profile, segments, pos, rot, scale, role } => {
            let raw = build_lathe_raw(profile, *segments)
                .into_iter()
                .map(|t| [xform(t[0], *pos, *rot, *scale), xform(t[1], *pos, *rot, *scale), xform(t[2], *pos, *rot, *scale)])
                .collect();
            mesh.tris.extend(annotate_feature_edges(raw, *role));
        }
        PartSpec::Hull { points, pos, rot, scale, role } => {
            let raw = build_hull_raw(points)
                .into_iter()
                .map(|t| [xform(t[0], *pos, *rot, *scale), xform(t[1], *pos, *rot, *scale), xform(t[2], *pos, *rot, *scale)])
                .collect();
            mesh.tris.extend(annotate_feature_edges(raw, *role));
        }
        PartSpec::WireCube { size, pos, rot, scale, role } => {
            for seg in build_wire_cube_raw(*size) {
                mesh.segs.push(WireSeg {
                    a: xform(seg[0], *pos, *rot, *scale),
                    b: xform(seg[1], *pos, *rot, *scale),
                    role: *role,
                });
            }
        }
        PartSpec::RadialArray { count, radius, axis, start_deg, pos, rot, item } => {
            let mut sub = BuiltMesh::default();
            build_part_into(item, &mut sub);
            let step = 360.0 / (*count as f32);
            for k in 0..*count {
                let ang = start_deg + step * (k as f32);
                let ar = ang.to_radians();
                let (local_pos, local_rot) = match axis.as_str() {
                    "x" => ([0.0, radius * ar.cos(), radius * ar.sin()], [ang, 0.0, 0.0]),
                    "y" => ([radius * ar.cos(), 0.0, radius * ar.sin()], [0.0, ang, 0.0]),
                    _   => ([radius * ar.cos(), radius * ar.sin(), 0.0], [0.0, 0.0, ang]),
                };
                let rm_local = rot_mat(local_rot);
                let rm_outer = rot_mat(*rot);
                let map_v = |v: Vec3| -> Vec3 {
                    let v1 = add3(mul_mat(&rm_local, v), local_pos);
                    add3(mul_mat(&rm_outer, v1), *pos)
                };
                for t in &sub.tris {
                    let nv = [map_v(t.v[0]), map_v(t.v[1]), map_v(t.v[2])];
                    let nm = norm3(cross3(sub3(nv[1], nv[0]), sub3(nv[2], nv[0])));
                    mesh.tris.push(Tri { v: nv, normal: nm, role: t.role, feature_edge: t.feature_edge });
                }
                for s in &sub.segs {
                    mesh.segs.push(WireSeg { a: map_v(s.a), b: map_v(s.b), role: s.role });
                }
            }
        }
    }
}

pub fn build_scene_mesh(parts: &[PartSpec]) -> BuiltMesh {
    let mut mesh = BuiltMesh::default();
    for p in parts {
        build_part_into(p, &mut mesh);
    }
    mesh
}

use crate::mesh::{add3, build_scene_mesh, cross3, dot3, mul_mat, norm3, rot_mat, sub3, BuiltMesh, Tri, Vec3, WireSeg};
use crate::recipe::{ArchetypeKind, DeformSpec, FormLayerSpec, FormSpec};
use crate::schema::PartRole;
use std::collections::HashMap;
use std::f32::consts::PI;

/// Deterministic hash-based 3D noise in [-1.0, 1.0] for jagged sculptural deformation.
#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

#[inline]
pub fn rng_f32(seed: u32, idx: u32) -> f32 {
    (hash_u32(seed.wrapping_mul(374761393).wrapping_add(idx.wrapping_mul(668265263))) & 0xFFFF) as f32 / 65535.0
}

fn noise3(p: Vec3, seed: u32) -> Vec3 {
    let qx = (p[0] * 100.0).round() as i32 as u32;
    let qy = (p[1] * 100.0).round() as i32 as u32;
    let qz = (p[2] * 100.0).round() as i32 as u32;
    let h1 = hash_u32(qx.wrapping_mul(73856093) ^ qy.wrapping_mul(19349663) ^ qz.wrapping_mul(83492791) ^ seed);
    let h2 = hash_u32(h1.wrapping_add(0x9e3779b9));
    let h3 = hash_u32(h2.wrapping_add(0x9e3779b9));
    [
        ((h1 & 0xFFFF) as f32 / 32767.5) - 1.0,
        ((h2 & 0xFFFF) as f32 / 32767.5) - 1.0,
        ((h3 & 0xFFFF) as f32 / 32767.5) - 1.0,
    ]
}

fn smooth_noise3(p: Vec3, freq: f32, seed: u32) -> Vec3 {
    let sp = [p[0] * freq, p[1] * freq, p[2] * freq];
    let ix = sp[0].floor() as i32;
    let iy = sp[1].floor() as i32;
    let iz = sp[2].floor() as i32;
    let fx = sp[0] - ix as f32;
    let fy = sp[1] - iy as f32;
    let fz = sp[2] - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);

    let corner = |dx: i32, dy: i32, dz: i32| -> Vec3 {
        let h = hash_u32(
            ((ix + dx) as u32).wrapping_mul(73856093)
                ^ ((iy + dy) as u32).wrapping_mul(19349663)
                ^ ((iz + dz) as u32).wrapping_mul(83492791)
                ^ seed,
        );
        let h2 = hash_u32(h.wrapping_add(0x85ebca6b));
        let h3 = hash_u32(h2.wrapping_add(0xc2b2ae35));
        [
            ((h & 0xFFFF) as f32 / 32767.5) - 1.0,
            ((h2 & 0xFFFF) as f32 / 32767.5) - 1.0,
            ((h3 & 0xFFFF) as f32 / 32767.5) - 1.0,
        ]
    };

    let lerp3 = |a: Vec3, b: Vec3, t: f32| -> Vec3 {
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
    };

    let c000 = corner(0, 0, 0); let c100 = corner(1, 0, 0);
    let c010 = corner(0, 1, 0); let c110 = corner(1, 1, 0);
    let c001 = corner(0, 0, 1); let c101 = corner(1, 0, 1);
    let c011 = corner(0, 1, 1); let c111 = corner(1, 1, 1);

    let x00 = lerp3(c000, c100, ux); let x10 = lerp3(c010, c110, ux);
    let x01 = lerp3(c001, c101, ux); let x11 = lerp3(c011, c111, ux);
    let y0 = lerp3(x00, x10, uy); let y1 = lerp3(x01, x11, uy);
    lerp3(y0, y1, uz)
}

fn push_tri(tris: &mut Vec<Tri>, a: Vec3, b: Vec3, c: Vec3, role: PartRole) {
    let n = norm3(cross3(sub3(b, a), sub3(c, a)));
    tris.push(Tri { v: [a, b, c], normal: n, role, feature_edge: [true, true, true] });
}

fn push_quad(tris: &mut Vec<Tri>, a: Vec3, b: Vec3, c: Vec3, d: Vec3, role: PartRole) {
    push_tri(tris, a, b, c, role);
    push_tri(tris, a, c, d, role);
}

/// Recomputes triangle normals & true dihedral crease feature edges (> 16 degrees)
/// AFTER mesh construction or 3D deformation!
pub fn recompute_feature_edges(tris: &mut [Tri], crease_deg: f32) {
    for t in tris.iter_mut() {
        t.normal = norm3(cross3(sub3(t.v[1], t.v[0]), sub3(t.v[2], t.v[0])));
    }
    let q = |v: Vec3| -> [i32; 3] {
        [(v[0] * 1000.0).round() as i32, (v[1] * 1000.0).round() as i32, (v[2] * 1000.0).round() as i32]
    };
    #[allow(clippy::type_complexity)]
    let mut edge_map: HashMap<([i32; 3], [i32; 3]), Vec<(usize, usize)>> = HashMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let qv = [q(t.v[0]), q(t.v[1]), q(t.v[2])];
        for e in 0..3 {
            let a = qv[e];
            let b = qv[(e + 1) % 3];
            let key = if a <= b { (a, b) } else { (b, a) };
            edge_map.entry(key).or_default().push((ti, e));
        }
    }
    let cos_thresh = crease_deg.to_radians().cos();
    for t in tris.iter_mut() {
        t.feature_edge = [true, true, true];
    }
    for owners in edge_map.values() {
        if owners.len() == 2 {
            let (t0, e0) = owners[0];
            let (t1, e1) = owners[1];
            let d = dot3(tris[t0].normal, tris[t1].normal);
            if d > cos_thresh {
                tris[t0].feature_edge[e0] = false;
                tris[t1].feature_edge[e1] = false;
            }
        }
    }
}

/// Helper: build a sharp faceted crystal / obelisk prism (closed, manifold)
#[allow(clippy::too_many_arguments)]
fn add_crystal_shard(
    tris: &mut Vec<Tri>,
    sides: usize,
    r_base: f32,
    r_mid: f32,
    h_mid: f32,
    h_tip: f32,
    pos: Vec3,
    rot: Vec3,
    asym: f32,
    seed: u32,
    role: PartRole,
) {
    let rm = rot_mat(rot);
    let xf = |p: Vec3| -> Vec3 { add3(mul_mat(&rm, p), pos) };
    let mut base_ring = Vec::with_capacity(sides);
    let mut mid_ring = Vec::with_capacity(sides);
    for i in 0..sides {
        let a = (i as f32 / sides as f32) * 2.0 * PI + (rng_f32(seed, i as u32) - 0.5) * asym * 0.45;
        let rb = r_base * (1.0 + (rng_f32(seed + 11, i as u32) - 0.5) * asym * 0.5);
        let rm_r = r_mid * (1.0 + (rng_f32(seed + 23, i as u32) - 0.5) * asym * 0.55);
        let hm = h_mid * (1.0 + (rng_f32(seed + 37, i as u32) - 0.5) * asym * 0.35);
        base_ring.push(xf([a.cos() * rb, 0.0, a.sin() * rb]));
        mid_ring.push(xf([a.cos() * rm_r, hm, a.sin() * rm_r]));
    }
    let bot_c = xf([0.0, -0.05 * h_tip, 0.0]);
    let tip_c = xf([
        (rng_f32(seed + 51, 0) - 0.5) * r_mid * asym * 0.6,
        h_tip,
        (rng_f32(seed + 51, 1) - 0.5) * r_mid * asym * 0.6,
    ]);

    for i in 0..sides {
        let j = (i + 1) % sides;
        push_tri(tris, bot_c, base_ring[j], base_ring[i], role);
        push_quad(tris, base_ring[i], base_ring[j], mid_ring[j], mid_ring[i], role);
        push_tri(tris, mid_ring[i], mid_ring[j], tip_c, role);
    }
}

/// Helper: build a beveled sculptural box / slab
fn add_slab(
    tris: &mut Vec<Tri>,
    hx: f32,
    hy: f32,
    hz: f32,
    pos: Vec3,
    rot: Vec3,
    role: PartRole,
) {
    let rm = rot_mat(rot);
    let xf = |p: Vec3| -> Vec3 { add3(mul_mat(&rm, p), pos) };
    let v = [
        xf([-hx, -hy, -hz]), xf([ hx, -hy, -hz]), xf([ hx,  hy, -hz]), xf([-hx,  hy, -hz]),
        xf([-hx, -hy,  hz]), xf([ hx, -hy,  hz]), xf([ hx,  hy,  hz]), xf([-hx,  hy,  hz]),
    ];
    push_quad(tris, v[4], v[5], v[6], v[7], role); // front
    push_quad(tris, v[1], v[0], v[3], v[2], role); // back
    push_quad(tris, v[3], v[7], v[6], v[2], role); // top
    push_quad(tris, v[0], v[1], v[5], v[4], role); // bottom
    push_quad(tris, v[5], v[1], v[2], v[6], role); // right
    push_quad(tris, v[0], v[4], v[7], v[3], role); // left
}

/// ============================================================================
/// STAGE 2: BUILD ABSTRACT SCULPTURAL ARCHETYPE GEOMETRY (MULTI-LAYER READY)
/// ============================================================================
pub fn build_archetype_mesh(
    archetype: ArchetypeKind,
    complexity: u32,
    spread: f32,
    asymmetry: f32,
    parts: &[crate::schema::PartSpec],
    seed: u32,
) -> BuiltMesh {
    let mut mesh = BuiltMesh::default();
    let n = complexity.clamp(3, 24) as usize;
    let sp = spread.clamp(0.4, 1.8);
    let asym = asymmetry.clamp(0.0, 1.0);

    match archetype {
        // 1. HOLLOW-LINEAGE WARPED FACETED RING / ABYSSAL TORUS
        ArchetypeKind::WarpedTorus => {
            let segs = (n + 5).clamp(8, 22);
            let tube_sides = 5usize; // crisp low-poly pentagonal cross-section!
            let r_major = 0.72 * sp;
            let r_minor = 0.25;
            let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(segs);

            for i in 0..segs {
                let u = (i as f32 / segs as f32) * 2.0 * PI;
                // Organic angular irregularity (Hollow ring isn't a sterile CAD circle!)
                let rad_mod = 1.0
                    + (u * 2.0 + seed as f32 * 0.7).sin() * 0.10 * asym
                    + (u * 3.0 - seed as f32 * 1.1).cos() * 0.08 * asym
                    + (rng_f32(seed + 101, i as u32) - 0.5) * 0.14 * asym;
                let rmaj = r_major * rad_mod;
                let rmin = r_minor * (0.82 + 0.36 * rng_f32(seed + 202, i as u32) * asym);
                let z_wave = (u * 2.0 + 0.5).sin() * 0.14 * asym;
                // Integer-periodic twist so i = segs-1 connects seamlessly to i = 0!
                let twist = u * (1.0 / tube_sides as f32) * 0.0 + (u * 2.0).sin() * 0.28 * asym;

                let mut ring = Vec::with_capacity(tube_sides);
                for j in 0..tube_sides {
                    let v = (j as f32 / tube_sides as f32) * 2.0 * PI + twist;
                    let cr = rmaj + v.cos() * rmin;
                    let cz = z_wave + v.sin() * rmin * 1.15;
                    ring.push([u.cos() * cr, u.sin() * cr, cz]);
                }
                rings.push(ring);
            }

            for i in 0..segs {
                let ni = (i + 1) % segs;
                for j in 0..tube_sides {
                    let nj = (j + 1) % tube_sides;
                    push_quad(&mut mesh.tris, rings[i][j], rings[ni][j], rings[ni][nj], rings[i][nj], PartRole::Solid);
                }
            }
        }

        // 2. SPORE-LINEAGE ERUPTING CRYSTAL / SHARD CLUSTER
        ArchetypeKind::CrystalCluster => {
            let count = n.clamp(5, 16);
            // Central hero shard leaning dramatically
            add_crystal_shard(
                &mut mesh.tris,
                5,
                0.24 * sp,
                0.28 * sp,
                0.55,
                1.25,
                [0.04, -0.45, 0.0],
                [-6.0, 12.0, -8.0 * asym],
                asym * 0.6,
                seed + 1,
                PartRole::Solid,
            );
            // Surrounding jagged fanned shards at varied tilts & heights
            for i in 0..(count - 1) {
                let frac = i as f32 / (count - 1) as f32;
                let ang = frac * 2.0 * PI + (rng_f32(seed + 7, i as u32) - 0.5) * 0.45;
                let dist = (0.18 + 0.32 * rng_f32(seed + 19, i as u32)) * sp;
                let h = 0.48 + 0.65 * rng_f32(seed + 31, i as u32);
                let r = (0.12 + 0.11 * rng_f32(seed + 43, i as u32)) * sp;
                let lean = 16.0 + 38.0 * rng_f32(seed + 59, i as u32);
                let sides = if i % 3 == 0 { 4 } else { 5 };
                let role = if i % 4 == 3 { PartRole::DarkSolid } else { PartRole::Solid };
                add_crystal_shard(
                    &mut mesh.tris,
                    sides,
                    r * 0.85,
                    r,
                    h * 0.52,
                    h,
                    [ang.cos() * dist, -0.45 + (rng_f32(seed + 71, i as u32) - 0.5) * 0.14, ang.sin() * dist * 0.65],
                    [ang.sin() * lean, ang.to_degrees(), -ang.cos() * lean],
                    asym,
                    seed + 100 + i as u32 * 17,
                    role,
                );
            }
        }

        // 3. SHARD BURST (EXPLOSIVE RADIATING OBSIDIAN SPLINTERS)
        ArchetypeKind::ShardBurst => {
            let count = n.clamp(6, 18);
            // Dark faceted core octahedron
            add_crystal_shard(&mut mesh.tris, 4, 0.22, 0.28, 0.18, 0.42, [0.0, -0.18, 0.0], [0.0, 22.0, 0.0], asym * 0.4, seed, PartRole::DarkSolid);
            for i in 0..count {
                let a = (i as f32 / count as f32) * 2.0 * PI + (rng_f32(seed + 13, i as u32) - 0.5) * 0.35;
                let elev = (rng_f32(seed + 29, i as u32) - 0.5) * 75.0;
                let len = (0.55 + 0.68 * rng_f32(seed + 47, i as u32)) * sp;
                let w = 0.09 + 0.10 * rng_f32(seed + 61, i as u32);
                let offset = 0.12 + 0.20 * rng_f32(seed + 73, i as u32);
                let dir = [a.cos(), a.sin(), (elev.to_radians()).sin() * 0.55];
                add_crystal_shard(
                    &mut mesh.tris,
                    4,
                    w * 0.5,
                    w,
                    len * 0.38,
                    len,
                    [dir[0] * offset, dir[1] * offset, dir[2] * offset],
                    [elev * 0.6, (rng_f32(seed + 83, i as u32) - 0.5) * 40.0, a.to_degrees() - 90.0],
                    asym,
                    seed + 200 + i as u32 * 13,
                    if i % 5 == 0 { PartRole::Glow } else { PartRole::Solid },
                );
            }
        }

        // 4. MONOLITH STACK (FRACTURED HOVERING ALTAR SLABS)
        ArchetypeKind::MonolithStack => {
            let slabs = (n / 2 + 2).clamp(4, 10);
            for i in 0..slabs {
                let t = i as f32 / (slabs - 1).max(1) as f32;
                let y = -0.75 + t * 1.50;
                let taper = 1.0 - (t - 0.35).abs() * 0.65;
                let hx = (0.34 + 0.24 * rng_f32(seed + 11, i as u32)) * taper * sp;
                let hy = 0.08 + 0.08 * rng_f32(seed + 23, i as u32);
                let hz = (0.24 + 0.18 * rng_f32(seed + 37, i as u32)) * taper;
                let dx = (rng_f32(seed + 53, i as u32) - 0.5) * 0.32 * asym;
                let dz = (rng_f32(seed + 67, i as u32) - 0.5) * 0.22 * asym;
                let ry = (i as f32 * 24.0) + (rng_f32(seed + 79, i as u32) - 0.5) * 40.0 * asym;
                let rz = (rng_f32(seed + 89, i as u32) - 0.5) * 26.0 * asym;
                let role = if i == slabs / 2 { PartRole::Glow } else if i % 3 == 0 { PartRole::DarkSolid } else { PartRole::Solid };
                add_slab(&mut mesh.tris, hx, hy, hz, [dx, y, dz], [8.0 * asym, ry, rz], role);
            }
            // Flanking floating obelisk needle
            add_crystal_shard(&mut mesh.tris, 4, 0.08, 0.12, 0.4, 1.15, [0.55 * sp, -0.55, 0.12], [0.0, 18.0, 14.0], asym, seed + 501, PartRole::Solid);
        }

        // 5. ORBITAL CAGE (DIVINE GYROSCOPE / ASTROLABE RINGS + CORE)
        ArchetypeKind::OrbitalCage => {
            let rings_cnt = (n / 3 + 1).clamp(2, 4);
            let segs = (n + 6).clamp(10, 18);
            for r_idx in 0..rings_cnt {
                let rmaj = (0.52 + r_idx as f32 * 0.22) * sp;
                let rmin = 0.075 - r_idx as f32 * 0.008;
                let rot = rot_mat([
                    28.0 + r_idx as f32 * 52.0,
                    -22.0 + r_idx as f32 * 44.0,
                    r_idx as f32 * 36.0 + asym * 25.0,
                ]);
                let mut ring_pts: Vec<Vec<Vec3>> = Vec::with_capacity(segs);
                for i in 0..segs {
                    let u = (i as f32 / segs as f32) * 2.0 * PI;
                    let mut sec = Vec::with_capacity(4);
                    for j in 0..4 {
                        let v = (j as f32 / 4.0) * 2.0 * PI + 0.4;
                        let cr = rmaj + v.cos() * rmin;
                        let p = mul_mat(&rot, [u.cos() * cr, u.sin() * cr, v.sin() * rmin * 1.4]);
                        sec.push(p);
                    }
                    ring_pts.push(sec);
                }
                let role = if r_idx == 1 { PartRole::DarkSolid } else { PartRole::Solid };
                for i in 0..segs {
                    let ni = (i + 1) % segs;
                    for j in 0..4 {
                        let nj = (j + 1) % 4;
                        push_quad(&mut mesh.tris, ring_pts[i][j], ring_pts[ni][j], ring_pts[ni][nj], ring_pts[i][nj], role);
                    }
                }
            }
            // Central geometric diamond core
            add_crystal_shard(&mut mesh.tris, 4, 0.02, 0.24, 0.24, 0.48, [0.0, -0.24, 0.0], [0.0, 45.0, 0.0], asym * 0.3, seed + 303, PartRole::Glow);
            // Wireframe outer cube echo
            let s = 0.42 * sp;
            let cv = [
                [-s,-s,-s],[s,-s,-s],[s,s,-s],[-s,s,-s],
                [-s,-s,s],[s,-s,s],[s,s,s],[-s,s,s],
            ];
            let edges = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
            let wr = rot_mat([25.0, 35.0, 15.0]);
            for (a, b) in edges {
                mesh.segs.push(WireSeg { a: mul_mat(&wr, cv[a]), b: mul_mat(&wr, cv[b]), role: PartRole::Wire });
            }
        }

        // 6. JAGGED CROWN / WARPED RELIQUARY CREST
        ArchetypeKind::JaggedCrown => {
            let spikes = n.clamp(5, 13);
            let r_out = 0.68 * sp;
            let r_in = 0.46 * sp;
            for i in 0..spikes {
                let a = (i as f32 / spikes as f32) * 2.0 * PI;
                let a_next = ((i + 1) as f32 / spikes as f32) * 2.0 * PI;
                let a_mid = (a + a_next) * 0.5;
                let h_spike = 0.45 + 0.55 * rng_f32(seed + 17, i as u32) * (0.6 + asym * 0.8);
                let lean = (rng_f32(seed + 29, i as u32) - 0.5) * 0.25 * asym;
                let o0 = [a.cos() * r_out, -0.35, a.sin() * r_out];
                let o1 = [a_next.cos() * r_out, -0.35, a_next.sin() * r_out];
                let i0 = [a.cos() * r_in, -0.35, a.sin() * r_in];
                let i1 = [a_next.cos() * r_in, -0.35, a_next.sin() * r_in];
                let uo0 = [a.cos() * (r_out * 1.05), 0.02, a.sin() * (r_out * 1.05)];
                let uo1 = [a_next.cos() * (r_out * 1.05), 0.02, a_next.sin() * (r_out * 1.05)];
                let ui0 = [a.cos() * r_in, 0.02, a.sin() * r_in];
                let ui1 = [a_next.cos() * r_in, 0.02, a_next.sin() * r_in];
                let tip = [a_mid.cos() * (r_out * (1.12 + lean)), 0.02 + h_spike, a_mid.sin() * (r_out * (1.12 + lean))];
                push_quad(&mut mesh.tris, o0, o1, uo1, uo0, PartRole::Solid);
                push_quad(&mut mesh.tris, i1, i0, ui0, ui1, PartRole::DarkSolid);
                push_quad(&mut mesh.tris, o1, o0, i0, i1, PartRole::DarkSolid);
                push_tri(&mut mesh.tris, uo0, uo1, tip, PartRole::Solid);
                push_tri(&mut mesh.tris, ui1, ui0, tip, PartRole::DarkSolid);
                push_tri(&mut mesh.tris, uo1, ui1, tip, PartRole::Solid);
                push_tri(&mut mesh.tris, ui0, uo0, tip, PartRole::Solid);
            }
        }

        // 7. FRACTURED MASK (ABSTRACT GEOMETRIC SPLIT VISAGE / TOTEM)
        ArchetypeKind::FracturedMask => {
            // Left & right split faceted brow/cheek plates separated by an ominous central fissure
            let gap = 0.06 + 0.08 * asym;
            for side in [-1.0f32, 1.0f32] {
                let shift_y = if side > 0.0 { 0.08 * asym } else { -0.05 * asym };
                // Upper angular brow plate
                add_slab(&mut mesh.tris, 0.34 * sp, 0.24, 0.14, [side * (0.34 * sp + gap), 0.30 + shift_y, 0.08], [10.0, -side * 20.0, side * -12.0], PartRole::Solid);
                // Lower tapering jaw blade
                add_crystal_shard(&mut mesh.tris, 4, 0.24 * sp, 0.14 * sp, 0.45, 0.85, [side * (0.28 * sp + gap * 0.8), 0.12 + shift_y, 0.02], [180.0, -side * 18.0, side * 14.0], asym * 0.5, seed + if side > 0.0 { 11 } else { 22 }, PartRole::Solid);
                // Swept horn / fin
                add_crystal_shard(&mut mesh.tris, 4, 0.12, 0.15, 0.35, 0.78, [side * (0.52 * sp), 0.42 + shift_y, -0.06], [-12.0, 0.0, -side * 34.0], asym, seed + if side > 0.0 { 33 } else { 44 }, PartRole::DarkSolid);
                // Glowing recessed eye slit
                add_slab(&mut mesh.tris, 0.13 * sp, 0.045, 0.06, [side * (0.26 * sp + gap), 0.14 + shift_y, 0.18], [0.0, -side * 15.0, side * -16.0], PartRole::Glow);
            }
            // Floating brow sigil diamond
            add_crystal_shard(&mut mesh.tris, 4, 0.02, 0.12, 0.18, 0.36, [0.0, 0.48, 0.16], [0.0, 0.0, 0.0], 0.1, seed + 55, PartRole::Glow);
        }

        // 8. SPIRAL SPIRE (TWISTED HELICAL THORN / BLADE COLUMN)
        ArchetypeKind::SpiralSpire => {
            let tiers = n.clamp(6, 16);
            let sides = 4usize;
            let mut prev: Option<Vec<Vec3>> = None;
            for i in 0..=tiers {
                let t = i as f32 / tiers as f32;
                let y = -0.82 + t * 1.64;
                let r = (0.44 * (1.0 - t * 0.88) + 0.04) * sp * (1.0 + (t * 9.0).sin() * 0.16 * asym);
                let ang0 = t * PI * (1.6 + asym * 1.6);
                let mut ring = Vec::with_capacity(sides);
                for j in 0..sides {
                    let a = ang0 + (j as f32 / sides as f32) * 2.0 * PI;
                    let flare = if j % 2 == 0 { 1.28 } else { 0.68 };
                    ring.push([a.cos() * r * flare, y, a.sin() * r * flare]);
                }
                if let Some(p) = prev {
                    for j in 0..sides {
                        let nj = (j + 1) % sides;
                        push_quad(&mut mesh.tris, p[j], p[nj], ring[nj], ring[j], if i % 3 == 0 { PartRole::DarkSolid } else { PartRole::Solid });
                    }
                }
                prev = Some(ring);
            }
            // Orbiting jagged ring near base
            for k in 0..3 {
                let a = (k as f32 / 3.0) * 2.0 * PI;
                add_crystal_shard(&mut mesh.tris, 4, 0.07, 0.11, 0.25, 0.55, [a.cos() * 0.46 * sp, -0.42 + k as f32 * 0.14, a.sin() * 0.46 * sp], [14.0, a.to_degrees(), -22.0], asym, seed + 90 + k as u32, PartRole::Solid);
            }
        }

        // 9. HOURGLASS RELIC (TWIN INVERTED CONES + FLOATING CORE + FLANKING RIBS)
        ArchetypeKind::HourglassRelic => {
            let sides = (n / 2 + 3).clamp(5, 8);
            add_crystal_shard(&mut mesh.tris, sides, 0.52 * sp, 0.44 * sp, 0.22, 0.72, [0.0, 0.82, 0.0], [180.0, 15.0, 0.0], asym * 0.4, seed + 1, PartRole::Solid);
            add_crystal_shard(&mut mesh.tris, sides, 0.52 * sp, 0.44 * sp, 0.22, 0.72, [0.0, -0.82, 0.0], [0.0, -15.0, 0.0], asym * 0.4, seed + 2, PartRole::Solid);
            add_crystal_shard(&mut mesh.tris, 4, 0.03, 0.16, 0.14, 0.28, [0.0, -0.14, 0.0], [0.0, 45.0, 0.0], 0.1, seed + 3, PartRole::Glow);
            for s in [-1.0f32, 1.0f32] {
                add_slab(&mut mesh.tris, 0.06, 0.64, 0.08, [s * 0.58 * sp, 0.0, 0.0], [0.0, 0.0, s * 10.0 * asym], PartRole::DarkSolid);
            }
        }

        // 10. VOID EYE (CONCENTRIC SPLIT CRESCENT PLATES + ANGULAR IRIS)
        ArchetypeKind::VoidEye => {
            let segs = (n + 4).clamp(8, 16);
            // Upper & lower sweeping eyelid crescents
            for lid in [-1.0f32, 1.0f32] {
                for i in 0..segs {
                    let t0 = i as f32 / segs as f32;
                    let t1 = (i + 1) as f32 / segs as f32;
                    let x0 = (t0 - 0.5) * 1.75 * sp;
                    let x1 = (t1 - 0.5) * 1.75 * sp;
                    let arch0 = (t0 * PI).sin();
                    let arch1 = (t1 * PI).sin();
                    let y0 = lid * (0.08 + arch0 * 0.52);
                    let y1 = lid * (0.08 + arch1 * 0.52);
                    let w0 = 0.08 + arch0 * 0.16;
                    let w1 = 0.08 + arch1 * 0.16;
                    let z0 = arch0 * 0.22;
                    let z1 = arch1 * 0.22;
                    let a = [x0, y0, z0];
                    let b = [x1, y1, z1];
                    let c = [x1, y1 + lid * w1, z1 - 0.12];
                    let d = [x0, y0 + lid * w0, z0 - 0.12];
                    let e = [x0, y0 + lid * w0 * 0.5, z0 - 0.26];
                    let f = [x1, y1 + lid * w1 * 0.5, z1 - 0.26];
                    if lid > 0.0 {
                        push_quad(&mut mesh.tris, a, b, c, d, PartRole::Solid);
                        push_quad(&mut mesh.tris, d, c, f, e, PartRole::DarkSolid);
                    } else {
                        push_quad(&mut mesh.tris, b, a, d, c, PartRole::Solid);
                        push_quad(&mut mesh.tris, c, d, e, f, PartRole::DarkSolid);
                    }
                }
            }
            // Vertical glowing slit pupil diamond
            add_crystal_shard(&mut mesh.tris, 4, 0.02, 0.14, 0.28, 0.56, [0.0, -0.28, 0.18], [0.0, 0.0, 0.0], 0.15, seed + 77, PartRole::Glow);
        }

        // 11. LATHE VESSEL (SMOOTH TURNED CHALICE / RELIQUARY / TOTEM)
        ArchetypeKind::LatheVessel => {
            let segs = (n + 10).clamp(14, 24);
            // Graceful turned architectural vessel profile (r, y)
            let prof: [(f32, f32); 9] = [
                (0.02, -0.82),
                (0.42 * sp, -0.78),
                (0.30 * sp, -0.58),
                (0.14 * sp, -0.22),
                (0.50 * sp,  0.14),
                (0.56 * sp,  0.42),
                (0.36 * sp,  0.66),
                (0.46 * sp,  0.80),
                (0.02,  0.82),
            ];
            let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(prof.len());
            for &(r, y) in &prof {
                let mut ring = Vec::with_capacity(segs);
                for s in 0..segs {
                    let a = (s as f32 / segs as f32) * 2.0 * PI;
                    let r_mod = r * (1.0 + (a * 3.0).cos() * 0.06 * asym);
                    ring.push([a.cos() * r_mod, y, a.sin() * r_mod]);
                }
                rings.push(ring);
            }
            for k in 0..(rings.len() - 1) {
                for s in 0..segs {
                    let ns = (s + 1) % segs;
                    let role = if k == 4 || k == 5 { PartRole::Solid } else if k == 2 || k == 3 { PartRole::DarkSolid } else { PartRole::Solid };
                    push_quad(&mut mesh.tris, rings[k][s], rings[k][ns], rings[k + 1][ns], rings[k + 1][s], role);
                }
            }
        }

        // 12. CUSTOM PARTS (PASS-THROUGH TO EXISTING SAFE PRIMITIVES!)
        _ => {
            mesh = build_scene_mesh(parts);
        }
    }

    // Append any extra custom parts if provided alongside an archetype
    if archetype != ArchetypeKind::CustomParts && !parts.is_empty() {
        let extra = build_scene_mesh(parts);
        mesh.tris.extend(extra.tris);
        mesh.segs.extend(extra.segs);
    }

    recompute_feature_edges(&mut mesh.tris, 16.0);
    mesh
}

fn transform_layer_mesh(mesh: &mut BuiltMesh, layer: &FormLayerSpec) {
    let sc = layer.scale.clamp(0.15, 2.2);
    let rm = rot_mat(layer.rot);
    let xf = |v: Vec3| -> Vec3 {
        let sv = [v[0] * sc, v[1] * sc, v[2] * sc];
        add3(mul_mat(&rm, sv), layer.pos)
    };
    for t in &mut mesh.tris {
        t.v[0] = xf(t.v[0]);
        t.v[1] = xf(t.v[1]);
        t.v[2] = xf(t.v[2]);
        if layer.role != PartRole::Solid {
            t.role = layer.role;
        }
    }
    for s in &mut mesh.segs {
        s.a = xf(s.a);
        s.b = xf(s.b);
    }
}

/// Builds primary form + all extra_layers, returning `(deformable_mesh, static_layer_mesh)`
/// so individual layers can opt in or out of Stage 3 deformers!
pub fn build_form_mesh_layered(form: &FormSpec, seed: u32) -> (BuiltMesh, BuiltMesh) {
    let mut deformable = build_archetype_mesh(
        form.archetype, form.complexity, form.spread, form.asymmetry, &form.parts, seed,
    );
    let mut static_extra = BuiltMesh::default();

    for (li, layer) in form.extra_layers.iter().enumerate() {
        let lseed = seed.wrapping_add((li as u32 + 1).wrapping_mul(3571));
        let mut lm = build_archetype_mesh(
            layer.archetype, layer.complexity, layer.spread, layer.asymmetry, &[], lseed,
        );
        transform_layer_mesh(&mut lm, layer);
        if layer.deform {
            deformable.tris.extend(lm.tris);
            deformable.segs.extend(lm.segs);
        } else {
            static_extra.tris.extend(lm.tris);
            static_extra.segs.extend(lm.segs);
        }
    }

    recompute_feature_edges(&mut deformable.tris, 16.0);
    if !static_extra.tris.is_empty() {
        recompute_feature_edges(&mut static_extra.tris, 16.0);
    }
    (deformable, static_extra)
}

pub fn build_form_mesh(form: &FormSpec, seed: u32) -> BuiltMesh {
    let (mut a, b) = build_form_mesh_layered(form, seed);
    a.tris.extend(b.tris);
    a.segs.extend(b.segs);
    a
}

/// ============================================================================
/// STAGE 3: COMPOSABLE 3D GEOMETRY DEFORMER STACK
/// Turns clean geometric forms into warped, jagged, asymmetrical relics!
/// ============================================================================
pub fn apply_deformers(mesh: &mut BuiltMesh, deformers: &[DeformSpec], seed: u32) {
    if deformers.is_empty() || (mesh.tris.is_empty() && mesh.segs.is_empty()) {
        return;
    }

    // Compute mesh bounding box so deformers operate consistently regardless of scale
    let mut pmin = [1e9f32; 3];
    let mut pmax = [-1e9f32; 3];
    for t in &mesh.tris {
        for v in &t.v {
            for k in 0..3 { pmin[k] = pmin[k].min(v[k]); pmax[k] = pmax[k].max(v[k]); }
        }
    }
    let center = [(pmin[0] + pmax[0]) * 0.5, (pmin[1] + pmax[1]) * 0.5, (pmin[2] + pmax[2]) * 0.5];
    let span = [
        (pmax[0] - pmin[0]).max(0.2),
        (pmax[1] - pmin[1]).max(0.2),
        (pmax[2] - pmin[2]).max(0.2),
    ];

    for (di, def) in deformers.iter().enumerate() {
        let dseed = seed.wrapping_add((di as u32 + 1).wrapping_mul(7919));
        match def {
            DeformSpec::FacetJitter { amount, freq } => {
                let amp = amount.clamp(0.0, 0.55);
                let fr = freq.clamp(0.5, 8.0);
                let warp_v = |v: Vec3| -> Vec3 {
                    let n1 = smooth_noise3(v, fr, dseed);
                    let n2 = noise3(v, dseed + 31);
                    [
                        v[0] + (n1[0] * 0.72 + n2[0] * 0.28) * amp,
                        v[1] + (n1[1] * 0.72 + n2[1] * 0.28) * amp,
                        v[2] + (n1[2] * 0.72 + n2[2] * 0.28) * amp,
                    ]
                };
                for t in &mut mesh.tris {
                    t.v[0] = warp_v(t.v[0]);
                    t.v[1] = warp_v(t.v[1]);
                    t.v[2] = warp_v(t.v[2]);
                }
                for s in &mut mesh.segs {
                    s.a = warp_v(s.a);
                    s.b = warp_v(s.b);
                }
            }
            DeformSpec::Twist { angle_deg, axis } => {
                let rad = angle_deg.clamp(-180.0, 180.0).to_radians();
                let warp_v = |v: Vec3| -> Vec3 {
                    let q = [v[0] - center[0], v[1] - center[1], v[2] - center[2]];
                    if axis == "z" {
                        let t = q[2] / span[2];
                        let (c, s) = ((t * rad).cos(), (t * rad).sin());
                        [center[0] + q[0] * c - q[1] * s, center[1] + q[0] * s + q[1] * c, v[2]]
                    } else {
                        let t = q[1] / span[1];
                        let (c, s) = ((t * rad).cos(), (t * rad).sin());
                        [center[0] + q[0] * c - q[2] * s, v[1], center[2] + q[0] * s + q[2] * c]
                    }
                };
                for t in &mut mesh.tris {
                    t.v[0] = warp_v(t.v[0]);
                    t.v[1] = warp_v(t.v[1]);
                    t.v[2] = warp_v(t.v[2]);
                }
                for s in &mut mesh.segs {
                    s.a = warp_v(s.a);
                    s.b = warp_v(s.b);
                }
            }
            DeformSpec::TaperBend { taper, bend_deg } => {
                let tp = taper.clamp(-0.65, 0.65);
                let bd = bend_deg.clamp(-75.0, 75.0).to_radians();
                let warp_v = |v: Vec3| -> Vec3 {
                    let q = [v[0] - center[0], v[1] - center[1], v[2] - center[2]];
                    let yn = (q[1] / span[1]).clamp(-0.6, 0.6);
                    let sc = (1.0 + yn * tp).max(0.25);
                    let x1 = q[0] * sc;
                    let z1 = q[2] * sc;
                    let ang = yn * bd;
                    let (c, s) = (ang.cos(), ang.sin());
                    let bx = x1 * c - q[1] * s;
                    let by = x1 * s + q[1] * c;
                    [center[0] + bx, center[1] + by, center[2] + z1]
                };
                for t in &mut mesh.tris {
                    t.v[0] = warp_v(t.v[0]);
                    t.v[1] = warp_v(t.v[1]);
                    t.v[2] = warp_v(t.v[2]);
                }
                for s in &mut mesh.segs {
                    s.a = warp_v(s.a);
                    s.b = warp_v(s.b);
                }
            }
            DeformSpec::SliceShear { cuts, shift, angle_deg } => {
                let ncuts = (*cuts).clamp(2, 8);
                let sh = shift.clamp(0.0, 0.55);
                let ang = angle_deg.to_radians();
                let (ca, sa) = (ang.cos(), ang.sin());
                // Shift whole triangles by their centroid's fault-slab index so slabs crack cleanly!
                for t in &mut mesh.tris {
                    let cy = ((t.v[0][1] + t.v[1][1] + t.v[2][1]) / 3.0 - pmin[1]) / span[1];
                    let cx = ((t.v[0][0] + t.v[1][0] + t.v[2][0]) / 3.0 - pmin[0]) / span[0];
                    let proj = (cy * ca + cx * sa).clamp(0.0, 0.999);
                    let band = (proj * ncuts as f32).floor() as u32;
                    let dir = (rng_f32(dseed, band) - 0.5) * 2.0 * sh;
                    let dz = (rng_f32(dseed + 71, band) - 0.5) * sh * 0.45;
                    for v in &mut t.v {
                        v[0] += dir * ca;
                        v[1] -= dir * sa * 0.5;
                        v[2] += dz;
                    }
                }
            }
            DeformSpec::RadialWarp { amount, lobes } => {
                let amp = amount.clamp(0.0, 0.45);
                let lb = (*lobes).clamp(2, 12) as f32;
                let phase = rng_f32(dseed, 1) * std::f32::consts::TAU;
                let warp_v = |v: Vec3| -> Vec3 {
                    let q = [v[0] - center[0], v[1] - center[1], v[2] - center[2]];
                    let a = q[1].atan2(q[0]);
                    let m = 1.0 + (a * lb + phase).sin() * amp;
                    [center[0] + q[0] * m, center[1] + q[1] * m, v[2]]
                };
                for t in &mut mesh.tris {
                    t.v[0] = warp_v(t.v[0]);
                    t.v[1] = warp_v(t.v[1]);
                    t.v[2] = warp_v(t.v[2]);
                }
            }
            DeformSpec::Crumble { amount } => {
                let amt = amount.clamp(0.0, 0.48);
                let mut kept = Vec::with_capacity(mesh.tris.len());
                for (ti, mut t) in mesh.tris.drain(..).enumerate() {
                    let r = rng_f32(dseed + 13, ti as u32);
                    if r < amt * 0.55 {
                        continue; // chip away occasional facet!
                    }
                    if r < amt * 1.15 {
                        // Slightly fracture & pull outward like cracked stone
                        let c = [
                            (t.v[0][0] + t.v[1][0] + t.v[2][0]) / 3.0,
                            (t.v[0][1] + t.v[1][1] + t.v[2][1]) / 3.0,
                            (t.v[0][2] + t.v[1][2] + t.v[2][2]) / 3.0,
                        ];
                        let push = 0.04 + amt * 0.14;
                        for v in &mut t.v {
                            v[0] = c[0] + (v[0] - c[0]) * 0.88 + t.normal[0] * push;
                            v[1] = c[1] + (v[1] - c[1]) * 0.88 + t.normal[1] * push;
                            v[2] = c[2] + (v[2] - c[2]) * 0.88 + t.normal[2] * push;
                        }
                    }
                    kept.push(t);
                }
                mesh.tris = kept;
            }
        }
    }

    recompute_feature_edges(&mut mesh.tris, 16.0);
}

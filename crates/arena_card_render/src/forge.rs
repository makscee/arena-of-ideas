//! Portrait Forge v2 — modular DAW-style 5-Core + Stackable-Distort portrait engine.
//!
//! Signal chain:
//! `Subject (3D Mesh)` ──▶ `▌ 3D SurfaceBuf cache` ──▶ `World (cached backdrop)`
//!   ──▶ `Light (Chiaroscuro / Black Crush / Rim / Emitter)`
//!   ──▶ `Distort[0..N] (FieldWarp | ScanTear | EchoCascade | Scatter)`
//!   ──▶ `Print (Stipple | Halftone | TopoContour | Mezzotint | Filaments)`
//!   ──▶ `Grade (Risograph false-color LUT + ChromaSplit + Bloom + Dust)`
//!
//! Pure deterministic Rust compiling identically for Native Bevy and Browser WASM.

use serde::{Deserialize, Serialize};

use crate::seam::{FusionSeam, FusionSplitSpec};
use crate::theme::{UiTokens, build_ramp_lut};

pub const FORGE_W: usize = 516;
pub const FORGE_H: usize = 332;
const NPIX: usize = FORGE_W * FORGE_H;

pub const ROLE_HOOD: u8 = 1;
pub const ROLE_BONE: u8 = 2;
pub const ROLE_BLADE: u8 = 3;
pub const ROLE_HAFT: u8 = 4;
pub const ROLE_EYE: u8 = 5;
pub const ROLE_THORN: u8 = 6;
/// Full-scene 2.5D plate pixel (`R=scene_lum, G=nx, B=ny, A=depth`).
pub const ROLE_SCENE: u8 = 7;

const BAYER4: [u8; 16] = [
    0, 8, 2, 10,
    12, 4, 14, 6,
    3, 11, 1, 9,
    15, 7, 13, 5,
];

// ============================================================================
// Declarative Node Chain Schema (JSON-native, extensible)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgeChain {
    pub subject: SubjectNode,
    pub world: WorldNode,
    pub light: LightNode,
    #[serde(default)]
    pub distort: Vec<DistortNode>,
    pub print: PrintNode,
    pub grade: GradeNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectNode {
    /// Optional path to a `.glb` mesh asset (relative to assets/, e.g. `"models/reaper.glb"`).
    /// When `None`, uses `plate_path` (if set) or the built-in procedural Reaper sculpt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh_path: Option<String>,
    /// Optional path to a 2.5D relief plate PNG (relative to assets/, e.g. `"plates/knight.png"`).
    /// Cutout mode (`scene_plate: false`): R=normal.x, G=normal.y, B=depth (0..1), A=mask & cavity AO.
    /// Full-scene mode (`scene_plate: true`): R=scene_lum, G=normal.x, B=normal.y, A=2.5D parallax depth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate_path: Option<String>,
    /// When `true`, `plate_path` is sampled as a full-bleed 2.5D atmospheric scene plate
    /// (R=luminance, G=nx, B=ny, A=depth) with cliff-aware POM parallax and Lamp Orb relief modulation.
    #[serde(default)]
    pub scene_plate: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub scale: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub twist: f32,
    pub thorns: f32,
    pub decay: f32,
    #[serde(default)]
    pub bypass: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldMode {
    EclipseSea,
    PhosphorDrift,
    Cathedral,
    Vortex,
    Void,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldNode {
    pub mode: WorldMode,
    pub horizon: f32,
    pub density: f32,
    pub backlight: f32,
    #[serde(default)]
    pub bypass: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmitterMode {
    Eyes,
    Godray,
    Blade,
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightNode {
    pub lx: f32,
    pub ly: f32,
    pub crush: f32,
    pub rim: f32,
    pub emitter: EmitterMode,
    pub emit_int: f32,
    #[serde(default)]
    pub bypass: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarpMode {
    Curl,
    Swirl,
    Ripple,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DistortNode {
    ScanTear {
        bands: f32,
        shear: f32,
        jagged: f32,
        #[serde(default)]
        bypass: bool,
    },
    EchoCascade {
        count: f32,
        drift: f32,
        angle: f32,
        scale_step: f32,
        heat: f32,
        #[serde(default)]
        bypass: bool,
    },
    FieldWarp {
        mode: WarpMode,
        amount: f32,
        scale: f32,
        #[serde(default)]
        bypass: bool,
    },
    Scatter {
        spread: f32,
        edge_bias: f32,
        burn: f32,
        #[serde(default)]
        bypass: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrintMode {
    Stipple,
    Dither,
    Halftone,
    Contour,
    Mezzotint,
    Filaments,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrintNode {
    pub mode: PrintMode,
    pub pitch: f32,
    pub cut: f32,
    pub weight: f32,
    #[serde(default)]
    pub bypass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeNode {
    pub ramp: String,
    /// Optional second risograph ramp for dual-color fusion cards (split by `FusionSeam`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_ramp: Option<String>,
    /// Fusion seam angle in degrees (matches card chrome `seam_angle_deg`, default 0.0° vertical).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam_angle_deg: Option<f32>,
    pub split: f32,
    pub bloom: f32,
    pub dust: f32,
    #[serde(default)]
    pub bypass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgePatch {
    pub id: String,
    pub name: String,
    pub chain: ForgeChain,
}

// ============================================================================
// Deterministic Hash & Value Noise
// ============================================================================

#[inline]
fn hash2(x: i32, y: i32) -> f32 {
    let mut n = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / 4_294_967_296.0
}

#[inline]
fn vnoise(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2(ix, iy);
    let b = hash2(ix + 1, iy);
    let c = hash2(ix, iy + 1);
    let d = hash2(ix + 1, iy + 1);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

#[inline]
fn fbm(x: f32, y: f32, oct: usize) -> f32 {
    let mut v = 0.0f32;
    let mut a = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..oct {
        v += a * vnoise(x * f, y * f);
        f *= 2.03;
        a *= 0.5;
    }
    v
}

#[inline]
fn stipple_noise(x: usize, y: usize) -> f32 {
    let h = hash2((x as i32) * 3 + 17, (y as i32) * 5 + 31);
    let b = (BAYER4[(y & 3) * 4 + (x & 3)] as f32 + 0.5) / 16.0;
    h * 0.68 + b * 0.32
}

// ============================================================================
// 2.5D Relief Plate Subject (from 2D concept art via `scripts/img_to_plate.py`)
// ============================================================================

/// Precomputed 2.5D surface plate (normal + depth + mask/AO) feeding Forge's
/// `SurfaceBuf` directly — supports Lamp Orb relighting, Black Crush, Distort,
/// Print, Grade, and subtle 2.5D tilt parallax with zero 3D mesh cleanup.
#[derive(Debug, Clone)]
pub struct ForgeReliefPlate {
    pub width: usize,
    pub height: usize,
    pub nx: Vec<f32>,
    pub ny: Vec<f32>,
    pub nz: Vec<f32>,
    pub depth: Vec<f32>,
    pub ao: Vec<f32>,
    pub mask: Vec<u8>,
    /// Raw RGBA8 bytes retained so full-scene 2.5D plates (`scene_plate: true`)
    /// can decode `R=scene_lum, G=nx, B=ny, A=depth` with zero extra allocations.
    pub raw_rgba: Vec<u8>,
}

impl ForgeReliefPlate {
    /// Decode an RGBA8 (or RGB8) PNG plate where:
    /// - R = normal X (`0..255` → `-1..+1`)
    /// - G = normal Y (`0..255` → `-1..+1`)
    /// - B = relief depth (`0..255` → `0..1`)
    /// - A = silhouette mask + cavity AO (`< 12` = background, `>= 12` = solid subject)
    pub fn from_png_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder
            .read_info()
            .map_err(|e| format!("decode plate PNG header: {e}"))?;
        let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
        let info = reader
            .next_frame(&mut buf)
            .map_err(|e| format!("decode plate PNG frame: {e}"))?;
        let raw = &buf[..info.buffer_size()];
        let w = info.width as usize;
        let h = info.height as usize;
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity(w * h * 4);
                for px in raw.chunks_exact(3) {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity(w * h * 4);
                for px in raw.chunks_exact(2) {
                    out.extend_from_slice(&[128, 128, px[0], px[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity(w * h * 4);
                for &v in raw {
                    out.extend_from_slice(&[128, 128, v, if v > 12 { 255 } else { 0 }]);
                }
                out
            }
            other => return Err(format!("unsupported plate PNG color type: {other:?}")),
        };
        Self::from_rgba(w, h, &rgba)
    }

    pub fn from_rgba(width: usize, height: usize, rgba: &[u8]) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("plate dimensions must be non-zero".into());
        }
        let n = width * height;
        if rgba.len() < n * 4 {
            return Err("plate RGBA buffer truncated".into());
        }
        let mut nx = vec![0.0f32; n];
        let mut ny = vec![0.0f32; n];
        let mut nz = vec![1.0f32; n];
        let mut depth = vec![0.0f32; n];
        let mut ao = vec![1.0f32; n];
        let mut mask = vec![0u8; n];
        for i in 0..n {
            let o = i * 4;
            let a = rgba[o + 3];
            if a < 12 {
                continue;
            }
            let x = (rgba[o] as f32 / 127.5 - 1.0).clamp(-1.0, 1.0);
            let y = (rgba[o + 1] as f32 / 127.5 - 1.0).clamp(-1.0, 1.0);
            let z = (1.0 - x * x - y * y).max(0.06).sqrt();
            let inv = 1.0 / (x * x + y * y + z * z).sqrt().max(1e-6);
            nx[i] = x * inv;
            ny[i] = y * inv;
            nz[i] = z * inv;
            depth[i] = rgba[o + 2] as f32 / 255.0;
            ao[i] = 0.22 + 0.78 * (a as f32 / 255.0);
            mask[i] = 1;
        }
        Ok(Self { width, height, nx, ny, nz, depth, ao, mask, raw_rgba: rgba[..n * 4].to_vec() })
    }
}

// ============================================================================
// Reusable High-Detail Smooth-Normal 3D Mesh (procedural OR imported .glb)
// ============================================================================

#[derive(Debug, Clone)]
pub struct ForgeMesh {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub ao: Vec<f32>,
    pub role: Vec<u8>,
    pub idx: Vec<[u32; 3]>,
}

impl ForgeMesh {
    pub fn tri_count(&self) -> usize {
        self.idx.len()
    }

    /// Minimal zero-dependency glTF 2.0 binary (`.glb`) mesh loader.
    /// Reads all triangle primitives (`POSITION`, optional `NORMAL`, optional `COLOR_0` as AO,
    /// `indices` u8/u16/u32), auto-computes smooth vertex normals when missing, and normalizes
    /// the mesh bounds to fit cleanly inside the Portrait Forge camera.
    pub fn from_glb_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || &bytes[0..4] != b"glTF" {
            return Err("not a valid GLB file (bad magic)".into());
        }
        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if version != 2 {
            return Err(format!("unsupported GLB version {version} (expected 2)"));
        }

        let mut off = 12usize;
        let mut json_chunk: Option<&[u8]> = None;
        let mut bin_chunk: Option<&[u8]> = None;
        while off + 8 <= bytes.len() {
            let chunk_len = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
            let chunk_type = &bytes[off + 4..off + 8];
            off += 8;
            if off + chunk_len > bytes.len() {
                return Err("truncated GLB chunk".into());
            }
            let data = &bytes[off..off + chunk_len];
            if chunk_type == b"JSON" {
                json_chunk = Some(data);
            } else if chunk_type == b"BIN\0" {
                bin_chunk = Some(data);
            }
            off += chunk_len;
        }

        let json_bytes = json_chunk.ok_or("GLB missing JSON chunk")?;
        let bin = bin_chunk.ok_or("GLB missing BIN chunk")?;
        let root: serde_json::Value = serde_json::from_slice(json_bytes)
            .map_err(|e| format!("invalid GLB JSON: {e}"))?;

        let accessors = root.get("accessors").and_then(|v| v.as_array()).ok_or("GLB missing accessors")?;
        let views = root.get("bufferViews").and_then(|v| v.as_array()).ok_or("GLB missing bufferViews")?;
        let meshes = root.get("meshes").and_then(|v| v.as_array()).ok_or("GLB missing meshes")?;

        let read_view = |acc_idx: usize| -> Result<(&[u8], usize, usize, u64), String> {
            let acc = accessors.get(acc_idx).ok_or("accessor out of range")?;
            let bv_idx = acc.get("bufferView").and_then(|v| v.as_u64()).ok_or("accessor missing bufferView")? as usize;
            let bv = views.get(bv_idx).ok_or("bufferView out of range")?;
            let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let bv_len = bv.get("byteLength").and_then(|v| v.as_u64()).ok_or("bufferView missing byteLength")? as usize;
            let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let count = acc.get("count").and_then(|v| v.as_u64()).ok_or("accessor missing count")? as usize;
            let comp_type = acc.get("componentType").and_then(|v| v.as_u64()).ok_or("accessor missing componentType")?;
            let stride = bv.get("byteStride").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let start = bv_off + acc_off;
            let end = (bv_off + bv_len).min(bin.len());
            if start > end {
                return Err("GLB buffer slice out of bounds".into());
            }
            Ok((&bin[start..end], count, stride, comp_type))
        };

        let mut pos: Vec<[f32; 3]> = Vec::new();
        let mut nrm: Vec<[f32; 3]> = Vec::new();
        let mut ao: Vec<f32> = Vec::new();
        let mut role: Vec<u8> = Vec::new();
        let mut idx: Vec<[u32; 3]> = Vec::new();
        let mut has_normals = true;

        for mesh in meshes {
            let Some(prims) = mesh.get("primitives").and_then(|v| v.as_array()) else { continue };
            for prim in prims {
                let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
                if mode != 4 { continue; } // TRIANGLES only
                let Some(attrs) = prim.get("attributes") else { continue };
                let Some(pos_idx) = attrs.get("POSITION").and_then(|v| v.as_u64()) else { continue };

                let base_v = pos.len() as u32;
                let (p_slice, v_count, p_stride, p_ct) = read_view(pos_idx as usize)?;
                if p_ct != 5126 {
                    return Err("POSITION must be FLOAT (5126)".into());
                }
                let step = if p_stride > 0 { p_stride } else { 12 };
                for i in 0..v_count {
                    let o = i * step;
                    if o + 12 > p_slice.len() { break; }
                    let x = f32::from_le_bytes(p_slice[o..o + 4].try_into().unwrap());
                    let y = f32::from_le_bytes(p_slice[o + 4..o + 8].try_into().unwrap());
                    let z = f32::from_le_bytes(p_slice[o + 8..o + 12].try_into().unwrap());
                    pos.push([x, y, z]);
                    ao.push(0.86);
                    role.push(ROLE_BONE);
                }

                // Optional baked vertex AO from COLOR_0 (R channel, u8/u16/f32 VEC3 or VEC4)
                if let Some(c_idx) = attrs.get("COLOR_0").and_then(|v| v.as_u64())
                    && let Ok((c_slice, c_count, c_stride, c_ct)) = read_view(c_idx as usize)
                    && c_count == v_count
                {
                    let acc_type = accessors
                        .get(c_idx as usize)
                        .and_then(|a| a.get("type"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("VEC4");
                    let comps = if acc_type == "VEC3" { 3usize } else { 4usize };
                    let elem = match c_ct {
                        5121 => 1usize,
                        5123 => 2usize,
                        5126 => 4usize,
                        _ => 0usize,
                    };
                    if elem > 0 {
                        let cstep = if c_stride > 0 { c_stride } else { comps * elem };
                        for i in 0..v_count {
                            let o = i * cstep;
                            if o + elem > c_slice.len() { break; }
                            let v_ao = match c_ct {
                                5121 => c_slice[o] as f32 / 255.0,
                                5123 => u16::from_le_bytes(c_slice[o..o + 2].try_into().unwrap()) as f32 / 65535.0,
                                5126 => f32::from_le_bytes(c_slice[o..o + 4].try_into().unwrap()),
                                _ => 0.86,
                            };
                            ao[base_v as usize + i] = v_ao.clamp(0.03, 1.0);
                        }
                    }
                }

                if let Some(n_idx) = attrs.get("NORMAL").and_then(|v| v.as_u64())
                    && let Ok((n_slice, n_count, n_stride, 5126)) = read_view(n_idx as usize)
                    && n_count == v_count
                {
                    let nstep = if n_stride > 0 { n_stride } else { 12 };
                    for i in 0..v_count {
                        let o = i * nstep;
                        if o + 12 > n_slice.len() {
                            nrm.push([0.0, 0.0, 1.0]);
                            continue;
                        }
                        let nx = f32::from_le_bytes(n_slice[o..o + 4].try_into().unwrap());
                        let ny = f32::from_le_bytes(n_slice[o + 4..o + 8].try_into().unwrap());
                        let nz = f32::from_le_bytes(n_slice[o + 8..o + 12].try_into().unwrap());
                        nrm.push([nx, ny, nz]);
                    }
                } else {
                    has_normals = false;
                    nrm.resize(pos.len(), [0.0, 0.0, 0.0]);
                }

                if let Some(i_idx) = prim.get("indices").and_then(|v| v.as_u64()) {
                    let (i_slice, i_count, i_stride, i_ct) = read_view(i_idx as usize)?;
                    let mut indices = Vec::with_capacity(i_count);
                    let elem = match i_ct {
                        5121 => 1usize,
                        5123 => 2usize,
                        5125 => 4usize,
                        _ => return Err(format!("unsupported index componentType {i_ct}")),
                    };
                    let istep = if i_stride > 0 { i_stride } else { elem };
                    for i in 0..i_count {
                        let o = i * istep;
                        if o + elem > i_slice.len() { break; }
                        let val = match i_ct {
                            5121 => i_slice[o] as u32,
                            5123 => u16::from_le_bytes(i_slice[o..o + 2].try_into().unwrap()) as u32,
                            5125 => u32::from_le_bytes(i_slice[o..o + 4].try_into().unwrap()),
                            _ => 0,
                        };
                        indices.push(base_v + val);
                    }
                    for tri in indices.chunks_exact(3) {
                        if (tri[0] as usize) < pos.len()
                            && (tri[1] as usize) < pos.len()
                            && (tri[2] as usize) < pos.len()
                        {
                            idx.push([tri[0], tri[1], tri[2]]);
                        }
                    }
                } else {
                    let mut k = 0u32;
                    while (k + 2) < v_count as u32 {
                        idx.push([base_v + k, base_v + k + 1, base_v + k + 2]);
                        k += 3;
                    }
                }
            }
        }

        if pos.is_empty() || idx.is_empty() {
            return Err("GLB contained no renderable triangles".into());
        }

        // Normalize bounding box to centered [-0.88, +0.88]
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        for p in &pos {
            for c in 0..3 {
                mn[c] = mn[c].min(p[c]);
                mx[c] = mx[c].max(p[c]);
            }
        }
        let center = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
        let half_ext = ((mx[0] - mn[0]).max(mx[1] - mn[1]).max(mx[2] - mn[2]) * 0.5).max(1e-5);
        let norm_s = 0.88 / half_ext;
        for p in &mut pos {
            p[0] = (p[0] - center[0]) * norm_s;
            p[1] = (p[1] - center[1]) * norm_s;
            p[2] = (p[2] - center[2]) * norm_s;
        }

        if !has_normals {
            nrm.fill([0.0, 0.0, 0.0]);
            for &[ia, ib, ic] in &idx {
                let (a, b, c) = (pos[ia as usize], pos[ib as usize], pos[ic as usize]);
                let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let fnrm = [
                    ab[1] * ac[2] - ab[2] * ac[1],
                    ab[2] * ac[0] - ab[0] * ac[2],
                    ab[0] * ac[1] - ab[1] * ac[0],
                ];
                for k in [ia as usize, ib as usize, ic as usize] {
                    nrm[k][0] += fnrm[0];
                    nrm[k][1] += fnrm[1];
                    nrm[k][2] += fnrm[2];
                }
            }
        }
        for n in &mut nrm {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
            n[0] /= l;
            n[1] /= l;
            n[2] /= l;
        }

        Ok(Self { pos, nrm, ao, role, idx })
    }
}

struct MeshBuilder {
    pos: Vec<[f32; 3]>,
    ao: Vec<f32>,
    role: Vec<u8>,
    idx: Vec<[u32; 3]>,
}

impl MeshBuilder {
    fn new() -> Self {
        Self {
            pos: Vec::with_capacity(8192),
            ao: Vec::with_capacity(8192),
            role: Vec::with_capacity(8192),
            idx: Vec::with_capacity(14000),
        }
    }

    fn add_vert(&mut self, p: [f32; 3], a: f32, r: u8) -> u32 {
        let id = self.pos.len() as u32;
        self.pos.push(p);
        self.ao.push(a);
        self.role.push(r);
        id
    }

    fn add_tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.push([a, b, c]);
    }

    fn add_grid<F>(&mut self, cols: usize, rows: usize, wrap_u: bool, mut f: F)
    where
        F: FnMut(f32, f32) -> ([f32; 3], f32, u8),
    {
        let base = self.pos.len() as u32;
        for j in 0..rows {
            let v = j as f32 / (rows - 1) as f32;
            for i in 0..cols {
                let u = if wrap_u {
                    i as f32 / cols as f32
                } else {
                    i as f32 / (cols - 1) as f32
                };
                let (p, a, r) = f(u, v);
                self.add_vert(p, a, r);
            }
        }
        let u_lim = if wrap_u { cols } else { cols - 1 };
        for j in 0..(rows - 1) {
            for i in 0..u_lim {
                let i1 = (i + 1) % cols;
                let a = base + (j * cols + i) as u32;
                let b = base + (j * cols + i1) as u32;
                let c = base + ((j + 1) * cols + i) as u32;
                let d = base + ((j + 1) * cols + i1) as u32;
                self.add_tri(a, b, d);
                self.add_tri(a, d, c);
            }
        }
    }

    fn add_tube(&mut self, pts: &[[f32; 3]], radii: &[f32], sides: usize, role: u8, ao_base: f32) {
        let base = self.pos.len() as u32;
        let n = pts.len();
        for k in 0..n {
            let p = pts[k];
            let prev = pts[k.saturating_sub(1)];
            let next = pts[(k + 1).min(n - 1)];
            let mut tx = next[0] - prev[0];
            let mut ty = next[1] - prev[1];
            let mut tz = next[2] - prev[2];
            let tl = (tx * tx + ty * ty + tz * tz).sqrt().max(1e-6);
            tx /= tl;
            ty /= tl;
            tz /= tl;

            let (ux, uy, uz) = if ty.abs() > 0.9 { (1.0, 0.0, 0.0) } else { (0.0, 1.0, 0.0) };
            let mut bx = ty * uz - tz * uy;
            let mut by = tz * ux - tx * uz;
            let mut bz = tx * uy - ty * ux;
            let bl = (bx * bx + by * by + bz * bz).sqrt().max(1e-6);
            bx /= bl;
            by /= bl;
            bz /= bl;
            let nx = by * tz - bz * ty;
            let ny = bz * tx - bx * tz;
            let nz = bx * ty - by * tx;
            let rad = radii[k];
            for s in 0..sides {
                let ang = (s as f32 / sides as f32) * std::f32::consts::TAU;
                let (sa, ca) = ang.sin_cos();
                self.add_vert(
                    [
                        p[0] + (bx * ca + nx * sa) * rad,
                        p[1] + (by * ca + ny * sa) * rad,
                        p[2] + (bz * ca + nz * sa) * rad,
                    ],
                    ao_base,
                    role,
                );
            }
        }
        for k in 0..(n - 1) {
            for s in 0..sides {
                let s1 = (s + 1) % sides;
                let a = base + (k * sides + s) as u32;
                let b = base + (k * sides + s1) as u32;
                let c = base + ((k + 1) * sides + s) as u32;
                let d = base + ((k + 1) * sides + s1) as u32;
                self.add_tri(a, b, d);
                self.add_tri(a, d, c);
            }
        }
        let c0 = self.add_vert(pts[0], ao_base * 0.9, role);
        let c1 = self.add_vert(pts[n - 1], ao_base * 0.9, role);
        for s in 0..sides {
            let s1 = (s + 1) % sides;
            self.add_tri(c0, base + s1 as u32, base + s as u32);
            self.add_tri(
                c1,
                base + ((n - 1) * sides + s) as u32,
                base + ((n - 1) * sides + s1) as u32,
            );
        }
    }

    fn finalize(self) -> ForgeMesh {
        let nv = self.pos.len();
        let mut nrm = vec![[0.0f32; 3]; nv];
        for &[ia, ib, ic] in &self.idx {
            let a = self.pos[ia as usize];
            let b = self.pos[ib as usize];
            let c = self.pos[ic as usize];
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let fnrm = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            for idx in [ia as usize, ib as usize, ic as usize] {
                nrm[idx][0] += fnrm[0];
                nrm[idx][1] += fnrm[1];
                nrm[idx][2] += fnrm[2];
            }
        }
        for n in &mut nrm {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
            n[0] /= l;
            n[1] /= l;
            n[2] /= l;
        }
        ForgeMesh {
            pos: self.pos,
            nrm,
            ao: self.ao,
            role: self.role,
            idx: self.idx,
        }
    }
}

/// Sculpted ~12.5k-triangle Reaper vertical-slice mesh (pointed gothic cowl, recessed skull,
/// two articulated skeletal hands, arched crescent war-scythe, optional spectral thorns).
pub fn build_reaper_mesh(thorns_amt: f32, decay_amt: f32) -> ForgeMesh {
    let mut mb = MeshBuilder::new();
    let (hx, hy, hz) = (-0.18f32, 0.22f32, 0.02f32);
    let (sy, cy) = 0.22f32.sin_cos();
    let (sp, cp) = (-0.14f32).sin_cos();
    let xform_head = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        let y1 = ly * cp - lz * sp;
        let z1 = ly * sp + lz * cp;
        let x2 = lx * cy + z1 * sy;
        let z2 = -lx * sy + z1 * cy;
        [hx + x2, hy + y1, hz + z2]
    };

    // 1. Pointed Gothic Hood / Cowl
    mb.add_grid(54, 34, false, |u, v| {
        let ang = (u - 0.5) * std::f32::consts::PI * 1.94;
        let (sa, ca) = ang.sin_cos();
        let crown_peak = ca.max(0.0).powf(3.6);
        let arch_x = sa * (0.28 + 0.055 * (-ca).max(0.0) - 0.06 * crown_peak);
        let arch_y = ca * 0.35 + crown_peak * 0.22 - 0.02;
        let (lx, ly, lz, a) = if v < 0.28 {
            let t = v / 0.28;
            let lip_s = (t * std::f32::consts::FRAC_PI_2).sin();
            let r_scale = 0.78 + 0.24 * lip_s;
            (
                arch_x * r_scale,
                arch_y * r_scale,
                -0.14 + (0.44 + crown_peak * 0.08) * lip_s,
                0.05 + 0.88 * t.powf(2.3),
            )
        } else {
            let t = (v - 0.28) / 0.72;
            let swell = 1.0 + 0.20 * (t * std::f32::consts::PI).sin() * (1.0 - 0.30 * crown_peak);
            let taper = 1.0 - 0.82 * t.powf(1.45);
            let fold = (ang * 8.0 + t * 4.8).sin() * 0.028 * (t * std::f32::consts::PI).sin()
                + (ang * 15.0 - t * 6.4).sin() * 0.012 * (0.35 + 0.65 * t);
            let decay_j = decay_amt * (fbm(ang * 3.4 + 4.0, t * 5.2 + 1.0, 3) - 0.5) * 0.085;
            (
                arch_x * swell * taper + sa * (fold + decay_j),
                arch_y * swell * taper + ca * (fold + decay_j) + t * 0.16 - t * t * 0.28,
                (0.30 + crown_peak * 0.08) - t * 0.78 + (ang * 5.0).cos() * 0.018 * t,
                (0.80 + fold * 8.5 - t * 0.24).clamp(0.16, 1.0),
            )
        };
        (xform_head(lx, ly, lz), a, ROLE_HOOD)
    });

    // 2. Mantle & Cloak Shoulders + Trailing Ribbons
    mb.add_grid(54, 26, false, |u, v| {
        let ang = (u - 0.5) * std::f32::consts::PI * 1.45;
        let (sa, ca) = ang.sin_cos();
        let y = -0.04 - v * 1.04;
        let sh_w = 0.26 + v.powf(0.62) * 0.58;
        let sh_d = 0.22 + v.powf(0.72) * 0.26;
        let pleat1 = (ang * 9.0 + v * 1.8).sin() * 0.042 * (0.25 + 0.75 * v);
        let pleat2 = (ang * 17.0 - v * 2.7).sin() * 0.016 * v;
        let wind = v.powf(1.8) * (-0.16 + 0.06 * (ang * 5.0).sin());
        let tatter = decay_amt * v.powf(1.3) * (fbm(ang * 4.5, v * 4.0, 3) - 0.5) * 0.14;
        let lx = -0.18 + sa * (sh_w + pleat1 + pleat2 + tatter) + wind;
        let lz = -0.02 + ca * (sh_d + pleat1 * 0.85 + pleat2) - 0.08 * v;
        let chest_cav = (-ang * ang * 3.5).exp() * (-v * 4.0).exp() * 0.55;
        let a = (0.76 + pleat1 * 5.5 - chest_cav).clamp(0.12, 1.0);
        ([lx, y, lz], a, ROLE_HOOD)
    });

    let ribbons = [
        (-0.62, -0.20, -0.06, -0.58, -0.45, 0.08, 0.075),
        (-0.55, -0.42, 0.04, -0.64, -0.30, 0.12, 0.062),
        (0.24, -0.26, -0.10, 0.42, -0.52, -0.05, 0.065),
        (-0.44, 0.08, -0.16, -0.52, -0.18, -0.08, 0.050),
    ];
    for (r, &(x0, y0, z0, dx, dy, dz, rw)) in ribbons.iter().enumerate() {
        let rf = r as f32;
        mb.add_grid(6, 16, false, |u, v| {
            let w = rw * (1.0 - 0.82 * v) * (1.0 + decay_amt * 0.4);
            let wave = (v * 5.2 + rf * 1.7).sin() * 0.06 * v;
            let cx = x0 + dx * v + wave;
            let cy2 = y0 + dy * v + (v * 4.0 + rf).cos() * 0.04 * v;
            let cz = z0 + dz * v + (v * 6.0 + rf).sin() * 0.05;
            let off = (u - 0.5) * 2.0 * w;
            ([cx, cy2 + off, cz + off * 0.35], 0.72 - 0.25 * v, ROLE_HOOD)
        });
    }

    // 3. Recessed Anatomical Skull + Jaw + Soul Eyes
    mb.add_grid(44, 34, true, |u, v| {
        let phi = v * std::f32::consts::PI;
        let theta = (u - 0.5) * std::f32::consts::TAU;
        let (sp2, cp2) = phi.sin_cos();
        let (st, ct) = theta.sin_cos();
        let mut rx = 0.155f32;
        let ry = 0.195f32;
        let mut rz = 0.175f32;
        if cp2 < 0.0 {
            let low = -cp2;
            rx *= 1.0 - 0.36 * low;
            rz *= 1.0 - 0.14 * low;
        }
        let mut x = rx * sp2 * st;
        let y = ry * cp2;
        let mut z = rz * sp2 * ct;
        let mut a = 0.84f32;

        if ct > 0.0 {
            let front = ct.powf(0.7);
            let brow = (-((y - 0.058) / 0.024).powi(2)).exp() * (-(x / 0.115).powi(2)).exp();
            z += brow * 0.032 * front;
            a += brow * 0.12;

            let eye_l = (-(((x + 0.058) / 0.034).powi(2) + ((y - 0.010) / 0.030).powi(2))).exp();
            let eye_r = (-(((x - 0.058) / 0.034).powi(2) + ((y - 0.010) / 0.030).powi(2))).exp();
            let eyes = (eye_l + eye_r).min(1.0);
            z -= eyes * 0.068 * front;
            a -= eyes * 0.80;

            let ch_l = (-(((x + 0.095) / 0.038).powi(2) + ((y + 0.034) / 0.024).powi(2))).exp();
            let ch_r = (-(((x - 0.095) / 0.038).powi(2) + ((y + 0.034) / 0.024).powi(2))).exp();
            let cheeks = (ch_l + ch_r).min(1.0);
            z += cheeks * 0.034 * front;
            x += x.signum() * cheeks * 0.016;
            a += cheeks * 0.18;

            let nose_bridge = (-((x / 0.014).powi(2) + ((y - 0.008) / 0.028).powi(2))).exp();
            z += nose_bridge * 0.022 * front;
            let nose_hole = (-((x / 0.020).powi(2) + ((y + 0.052) / 0.026).powi(2))).exp();
            z -= nose_hole * 0.058 * front;
            a -= nose_hole * 0.78;

            let h_l = (-(((x + 0.072) / 0.034).powi(2) + ((y + 0.088) / 0.034).powi(2))).exp();
            let h_r = (-(((x - 0.072) / 0.034).powi(2) + ((y + 0.088) / 0.034).powi(2))).exp();
            let hollows = (h_l + h_r).min(1.0);
            z -= hollows * 0.032 * front;
            a -= hollows * 0.45;

            let teeth_band = (-((y + 0.112) / 0.024).powi(2)).exp() * (-(x / 0.064).powi(2)).exp();
            let teeth_flute = (x * 135.0).cos() * 0.009 * teeth_band;
            z += teeth_band * 0.018 * front + teeth_flute;
            a += teeth_flute * 28.0;

            let cowl_shade = ((y - 0.05) * 4.5).max(0.0);
            a -= cowl_shade * 0.38;
        }
        z += (fbm(x * 22.0 + 3.0, y * 22.0 + 7.0, 2) - 0.5) * 0.006 * (1.0 + decay_amt);
        (xform_head(x, y - 0.02, z + 0.02), a.clamp(0.03, 1.0), ROLE_BONE)
    });

    let jaw_pts = [
        xform_head(-0.078, -0.10, 0.05),
        xform_head(-0.066, -0.18, 0.11),
        xform_head(-0.034, -0.215, 0.155),
        xform_head(0.0, -0.222, 0.168),
        xform_head(0.034, -0.215, 0.155),
        xform_head(0.066, -0.18, 0.11),
        xform_head(0.078, -0.10, 0.05),
    ];
    mb.add_tube(&jaw_pts, &[0.018, 0.020, 0.022, 0.025, 0.022, 0.020, 0.018], 8, ROLE_BONE, 0.72);

    for sx in [-0.056f32, 0.056] {
        let ec = xform_head(sx, -0.012, 0.118);
        mb.add_grid(12, 8, true, |u, v| {
            let phi = v * std::f32::consts::PI;
            let th = u * std::f32::consts::TAU;
            let r = 0.017;
            (
                [
                    ec[0] + r * phi.sin() * th.cos(),
                    ec[1] + r * phi.cos(),
                    ec[2] + r * phi.sin() * th.sin(),
                ],
                1.0,
                ROLE_EYE,
            )
        });
    }

    // 4. Two Articulated Skeletal Hands
    let mut add_skeletal_hand = |wrist: [f32; 3],
                                 dir: [f32; 3],
                                 curl: f32,
                                 splay: f32,
                                 scale: f32| {
        let fl = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
        let (fx, fy, fz) = (dir[0] / fl, dir[1] / fl, dir[2] / fl);
        let (mut rx, mut ry, mut rz) = (-fz, 0.0f32, fx);
        let rl = (rx * rx + ry * ry + rz * rz).sqrt();
        if rl < 0.05 {
            rx = 1.0;
            ry = 0.0;
            rz = 0.0;
        } else {
            rx /= rl;
            ry /= rl;
            rz /= rl;
        }
        let (ux, uy, uz) = (ry * fz - rz * fy, rz * fx - rx * fz, rx * fy - ry * fx);
        let hp = |r: f32, u: f32, f: f32| -> [f32; 3] {
            [
                wrist[0] + (rx * r + ux * u + fx * f) * scale,
                wrist[1] + (ry * r + uy * u + fy * f) * scale,
                wrist[2] + (rz * r + uz * u + fz * f) * scale,
            ]
        };

        mb.add_tube(&[hp(-0.028, 0.0, -0.32), hp(-0.024, 0.0, -0.02)], &[0.022 * scale, 0.018 * scale], 7, ROLE_BONE, 0.76);
        mb.add_tube(&[hp(0.028, 0.0, -0.32), hp(0.024, 0.0, -0.02)], &[0.020 * scale, 0.017 * scale], 7, ROLE_BONE, 0.76);
        mb.add_grid(10, 8, false, |u, v| {
            let r = (u - 0.5) * 0.115 * (0.72 + 0.35 * v);
            let f = v * 0.135;
            let arch = (u * std::f32::consts::PI).sin() * 0.016 + (u * std::f32::consts::PI * 4.0).sin() * 0.004;
            (hp(r, arch, f), 0.78 + 0.18 * (u * std::f32::consts::PI).sin(), ROLE_BONE)
        });

        let specs = [
            (-0.052f32, -0.58f32, 0.155f32, true),
            (-0.036, -0.20, 0.235, false),
            (-0.010, -0.02, 0.268, false),
            (0.016, 0.14, 0.242, false),
            (0.040, 0.30, 0.195, false),
        ];
        for (r0, ang, len, thumb) in specs {
            let (sr, cf) = (ang * splay).sin_cos();
            let meta_len = if thumb { 0.088 } else { 0.142 };
            let p0 = hp(r0 * 0.55, 0.008, 0.0);
            let k1 = hp(r0 + sr * meta_len, 0.020, cf * meta_len);
            let c1 = curl * if thumb { 0.52 } else { 0.65 };
            let c2 = curl * if thumb { 1.08 } else { 1.38 };
            let c3 = curl * if thumb { 1.55 } else { 2.02 };
            let (l1, l2, l3) = (len * 0.44, len * 0.32, len * 0.24);
            let r1 = r0 + sr * (meta_len + l1 * c1.cos());
            let u1 = 0.020 - l1 * c1.sin();
            let f1 = cf * (meta_len + l1 * c1.cos());
            let r2 = r1 + sr * (l2 * c2.cos());
            let u2 = u1 - l2 * c2.sin();
            let f2 = f1 + cf * (l2 * c2.cos());
            let r3 = r2 + sr * (l3 * c3.cos());
            let u3 = u2 - l3 * c3.sin();
            let f3 = f2 + cf * (l3 * c3.cos());
            let base_r = (if thumb { 0.020 } else { 0.0175 }) * scale;
            mb.add_tube(
                &[p0, k1, hp(r1, u1, f1), hp(r2, u2, f2), hp(r3, u3, f3)],
                &[base_r * 0.95, base_r * 1.24, base_r * 1.05, base_r * 0.84, base_r * 0.36],
                7,
                ROLE_BONE,
                0.96,
            );
        }
    };
    add_skeletal_hand([-0.72, -0.54, 0.44], [0.22, 0.88, 0.42], 0.48, 0.92, 1.32);
    add_skeletal_hand([0.14, -0.44, 0.46], [0.58, 0.46, 0.34], 1.05, 0.78, 1.24);

    // 5. Monumental War-Scythe (Gnarled Haft + Spur + Razor Crescent Blade)
    let mut haft_pts = Vec::with_capacity(27);
    let mut haft_rads = Vec::with_capacity(27);
    for i in 0..=26 {
        let t = i as f32 / 26.0;
        haft_pts.push([
            -0.32 + t * 1.08 + (t * 9.5).sin() * 0.014,
            -1.10 + t * 1.72 + (t * 7.2).cos() * 0.011,
            0.28 + (t * std::f32::consts::PI).sin() * 0.15 - t * 0.04,
        ]);
        let mut r = 0.029 - t * 0.004;
        if (t - 0.92).abs() < 0.038 || (t - 0.84).abs() < 0.028 {
            r += 0.014;
        }
        if (t - 0.42).abs() < 0.10 {
            r += 0.005 * (t * 95.0).sin();
        }
        if t > 0.94 {
            r *= ((1.0 - t) / 0.06).max(0.12);
        }
        haft_rads.push(r);
    }
    mb.add_tube(&haft_pts, &haft_rads, 10, ROLE_HAFT, 0.84);

    let blade_spine = |t: f32| -> [f32; 3] {
        let p0 = [0.69f32, 0.52, 0.24];
        let p1 = [0.46, 0.94, 0.28];
        let p2 = [-0.42, 0.96, 0.34];
        let p3 = [-0.98, 0.22, 0.40];
        let mt = 1.0 - t;
        let (b0, b1, b2, b3) = (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
        [
            b0 * p0[0] + b1 * p1[0] + b2 * p2[0] + b3 * p3[0],
            b0 * p0[1] + b1 * p1[1] + b2 * p2[1] + b3 * p3[1],
            b0 * p0[2] + b1 * p1[2] + b2 * p2[2] + b3 * p3[2],
        ]
    };
    mb.add_grid(10, 52, true, |u, t| {
        let sp = blade_spine(t);
        let sp_n = blade_spine((t + 0.015).min(1.0));
        let (mut tx, mut ty, mut tz) = (sp_n[0] - sp[0], sp_n[1] - sp[1], sp_n[2] - sp[2]);
        let tl = (tx * tx + ty * ty + tz * tz).sqrt().max(1e-6);
        tx /= tl;
        ty /= tl;
        tz /= tl;
        let (mut ix, mut iy) = (-ty, tx);
        let il = ix.hypot(iy).max(1e-6);
        ix /= il;
        iy /= il;
        if ix * (-sp[0]) + iy * (-sp[1]) < 0.0 {
            ix = -ix;
            iy = -iy;
        }
        let (mut sx, mut sy2, mut sz) = (-tz * iy, tz * ix, tx * iy - ty * ix);
        let sl = (sx * sx + sy2 * sy2 + sz * sz).sqrt().max(1e-6);
        sx /= sl;
        sy2 /= sl;
        sz /= sl;

        let width = (0.19 * (t.powf(0.65) * std::f32::consts::PI * 0.92).sin() + 0.025) * (1.0 - t.powf(3.2));
        let notch = (-((t - 0.34) / 0.016).powi(2)).exp() * 0.032
            + (-((t - 0.58) / 0.013).powi(2)).exp() * 0.026
            + (-((t - 0.77) / 0.011).powi(2)).exp() * 0.018;
        let face_side = if u <= 0.5 { 1.0 } else { -1.0 };
        let w_frac = if u <= 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };
        let actual_w = (width - notch * w_frac.powi(4)).max(0.002);
        let mut thick = 0.024 * (1.0 - 0.75 * t);
        if (0.22..0.72).contains(&w_frac) {
            thick *= 0.45 + 0.35 * ((w_frac - 0.22) * std::f32::consts::TAU).cos();
        } else if w_frac >= 0.72 {
            thick *= ((1.0 - w_frac) / 0.28 * 0.55).max(0.03);
        }
        let a = 0.72 + 0.28 * if w_frac > 0.75 { 1.0 } else { 1.0 - w_frac };
        (
            [
                sp[0] + ix * (w_frac * actual_w) + sx * (face_side * thick),
                sp[1] + iy * (w_frac * actual_w) + sy2 * (face_side * thick),
                sp[2] + sz * (face_side * thick),
            ],
            a,
            ROLE_BLADE,
        )
    });

    // 6. Radiating Spectral Thorns
    if thorns_amt > 0.02 {
        for i in 0..30i32 {
            let (base, dir) = if i < 11 {
                let a = -1.45 + (i as f32 / 10.0) * 2.9;
                (
                    xform_head(a.sin() * 0.25, a.cos() * 0.35 + 0.06, 0.02),
                    [a.sin() * 0.95, a.cos() * 0.95 + 0.14, 0.12 + (hash2(i, 9) - 0.5) * 0.22],
                )
            } else {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let k = (i - 11) as f32 / 18.0;
                (
                    [-0.18 + side * (0.26 + k * 0.28), -0.02 - k * 0.84, 0.08 + (hash2(i, 3) - 0.5) * 0.12],
                    [side * (0.98 + hash2(i, 1) * 0.28), (hash2(i, 2) - 0.48) * 0.42, 0.18 + (hash2(i, 4) - 0.5) * 0.15],
                )
            };
            let dl = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
            let len = (0.26 + hash2(i, 7) * 0.42) * thorns_amt;
            let mid = [base[0] + dir[0] / dl * len * 0.5, base[1] + dir[1] / dl * len * 0.5, base[2] + dir[2] / dl * len * 0.5];
            let tip = [base[0] + dir[0] / dl * len, base[1] + dir[1] / dl * len, base[2] + dir[2] / dl * len];
            mb.add_tube(&[base, mid, tip], &[0.025 * (0.55 + 0.45 * thorns_amt), 0.013 * thorns_amt, 0.002], 6, ROLE_THORN, 1.0);
        }
    }

    mb.finalize()
}

// ============================================================================
// Prefix-Cached Portrait Forge Session (3D SurfaceBuf + WorldBuf caches)
// ============================================================================

#[derive(Debug, Default, Clone, Copy)]
pub struct ForgeStats {
    pub rebuilt_3d: bool,
    pub rebuilt_world: bool,
    pub tri_count: usize,
}

pub struct ForgeSession {
    tokens: UiTokens,
    // Mesh cache (rebuilt only on thorns/decay change, or replaced via set_custom_mesh)
    mesh: Option<ForgeMesh>,
    mesh_key: (i32, i32),
    custom_mesh: bool,
    // Optional 2.5D relief plate subject (takes precedence over built-in procedural sculpt)
    relief_plate: Option<ForgeReliefPlate>,
    // 3D SurfaceBuf prefix cache
    surf_key: String,
    surf_flat_n: [f32; 3],
    surf_hit: Vec<u8>,
    surf_z: Vec<f32>,
    surf_nx: Vec<f32>,
    surf_ny: Vec<f32>,
    surf_nz: Vec<f32>,
    surf_ao: Vec<f32>,
    surf_role: Vec<u8>,
    // World backdrop cache
    world_key: String,
    world_lum: Vec<f32>,
    world_heat: Vec<f32>,
    // Scratch vertex projection buffers (reused across 3D orbit frames -> zero heap allocs!)
    proj_x: Vec<f32>,
    proj_y: Vec<f32>,
    proj_z: Vec<f32>,
    rot_n: Vec<[f32; 3]>,
    // Cached 256-entry risograph LUTs (primary + optional fusion secondary)
    lut_key: String,
    lut_cache: [[u8; 3]; 256],
    lut2_key: String,
    lut2_cache: [[u8; 3]; 256],
    // Working 2.5D buffers
    tone_lum: Vec<f32>,
    tone_depth: Vec<f32>,
    tone_heat: Vec<f32>,
    tone_mask: Vec<u8>,
    tmp_lum: Vec<f32>,
    tmp_depth: Vec<f32>,
    tmp_heat: Vec<f32>,
    tmp_mask: Vec<u8>,
    print_lum: Vec<f32>,
    print_heat: Vec<f32>,
    bloom_buf: Vec<f32>,
    rgba_out: Vec<u8>,
}

impl Default for ForgeSession {
    fn default() -> Self {
        Self::new(UiTokens::load_default())
    }
}

impl ForgeSession {
    pub fn new(tokens: UiTokens) -> Self {
        Self {
            tokens,
            mesh: None,
            mesh_key: (-1, -1),
            custom_mesh: false,
            relief_plate: None,
            surf_key: String::new(),
            surf_flat_n: [0.0, 0.0, 1.0],
            surf_hit: vec![0; NPIX],
            surf_z: vec![-1e9; NPIX],
            surf_nx: vec![0.0; NPIX],
            surf_ny: vec![0.0; NPIX],
            surf_nz: vec![1.0; NPIX],
            surf_ao: vec![1.0; NPIX],
            surf_role: vec![0; NPIX],
            world_key: String::new(),
            world_lum: vec![0.0; NPIX],
            world_heat: vec![0.0; NPIX],
            proj_x: Vec::new(),
            proj_y: Vec::new(),
            proj_z: Vec::new(),
            rot_n: Vec::new(),
            lut_key: String::new(),
            lut_cache: [[0; 3]; 256],
            lut2_key: String::new(),
            lut2_cache: [[0; 3]; 256],
            tone_lum: vec![0.0; NPIX],
            tone_depth: vec![0.0; NPIX],
            tone_heat: vec![0.0; NPIX],
            tone_mask: vec![0; NPIX],
            tmp_lum: vec![0.0; NPIX],
            tmp_depth: vec![0.0; NPIX],
            tmp_heat: vec![0.0; NPIX],
            tmp_mask: vec![0; NPIX],
            print_lum: vec![0.0; NPIX],
            print_heat: vec![0.0; NPIX],
            bloom_buf: vec![0.0; NPIX],
            rgba_out: vec![0; NPIX * 4],
        }
    }

    /// Swap in any externally loaded 3D mesh (e.g. sculpted/generated `.glb` asset).
    pub fn set_custom_mesh(&mut self, mesh: ForgeMesh) {
        self.mesh = Some(mesh);
        self.custom_mesh = true;
        self.relief_plate = None;
        self.surf_key.clear();
    }

    /// Swap in a 2.5D depth/normal relief plate (from 2D concept art via `img_to_plate.py`).
    pub fn set_relief_plate(&mut self, plate: ForgeReliefPlate) {
        self.relief_plate = Some(plate);
        self.custom_mesh = false;
        self.mesh = None;
        self.surf_key.clear();
    }

    /// Clear any custom mesh or relief plate and revert to the built-in procedural Reaper sculpt.
    pub fn clear_custom_mesh(&mut self) {
        if self.custom_mesh || self.relief_plate.is_some() {
            self.custom_mesh = false;
            self.mesh = None;
            self.relief_plate = None;
            self.surf_key.clear();
        }
    }

    pub fn has_relief_plate(&self) -> bool {
        self.relief_plate.is_some()
    }

    pub fn render_tilted_rgba(&mut self, base: &ForgeChain, tilt: [f32; 2], time_s: f32) -> (&[u8], ForgeStats) {
        let chain = apply_card_tilt(base, tilt);
        self.render_rgba(&chain, time_s)
    }

    pub fn render_inspect_tilted_rgba(&mut self, base: &ForgeChain, tilt: [f32; 2], time_s: f32) -> (&[u8], ForgeStats) {
        let chain = apply_card_tilt_inspect(base, tilt);
        self.render_rgba(&chain, time_s)
    }

    pub fn render_rgba(&mut self, chain: &ForgeChain, time_s: f32) -> (&[u8], ForgeStats) {
        let rebuilt_3d = self.ensure_surface(chain, time_s);
        let rebuilt_world = self.ensure_world(&chain.world, time_s);
        self.apply_world_and_light(&chain.world, &chain.light);
        for d in &chain.distort {
            self.apply_distort(d, time_s);
        }
        self.apply_print(&chain.print);
        self.apply_grade(&chain.grade);
        let tri_count = self.mesh.as_ref().map(|m| m.tri_count()).unwrap_or(0);
        (&self.rgba_out, ForgeStats { rebuilt_3d, rebuilt_world, tri_count })
    }

    pub fn render_normals_rgba(&mut self, chain: &ForgeChain, time_s: f32) -> &[u8] {
        self.ensure_surface(chain, time_s);
        for i in 0..NPIX {
            let o = i * 4;
            if self.surf_hit[i] != 0 {
                let ao = self.surf_ao[i];
                self.rgba_out[o] = ((self.surf_nx[i] * 0.5 + 0.5) * 230.0 * ao).clamp(0.0, 255.0) as u8;
                self.rgba_out[o + 1] = ((self.surf_ny[i] * 0.5 + 0.5) * 230.0 * ao).clamp(0.0, 255.0) as u8;
                self.rgba_out[o + 2] = ((self.surf_nz[i] * 0.5 + 0.5) * 255.0 * ao).clamp(0.0, 255.0) as u8;
            } else {
                self.rgba_out[o] = 6;
                self.rgba_out[o + 1] = 5;
                self.rgba_out[o + 2] = 10;
            }
            self.rgba_out[o + 3] = 255;
        }
        &self.rgba_out
    }

    fn ensure_surface(&mut self, chain: &ForgeChain, time_s: f32) -> bool {
        let s = &chain.subject;
        if let Some(plate) = self.relief_plate.as_ref() {
            let sk = format!(
                "plate_{}_{}_{:.2}_{:.2}_{:.3}_{:.3}_{:.3}_{:.3}_{:.3}",
                s.bypass, s.scene_plate, s.yaw, s.pitch, s.scale, s.pan_x, s.pan_y, s.twist, time_s
            );
            if sk == self.surf_key {
                return false;
            }
            self.surf_key = sk;
            self.surf_hit.fill(0);
            self.surf_z.fill(-1e9);
            if s.bypass {
                self.surf_flat_n = [0.0, 0.0, 1.0];
                return true;
            }
            let yaw_rad = (s.yaw + if time_s > 0.0 { (time_s * 0.7).sin() * 3.5 } else { 0.0 }).to_radians();
            let pitch_rad = s.pitch.to_radians();
            let (sy, cy) = yaw_rad.sin_cos();
            let (sp, cp) = pitch_rad.sin_cos();
            self.surf_flat_n = [sy, -cy * sp, (cy * cp).max(0.08)];
            let pw = plate.width as f32;
            let ph = plate.height as f32;
            let aspect_plate = pw / ph.max(1.0);
            let aspect_forge = FORGE_W as f32 / FORGE_H as f32;

            if s.scene_plate {
                // Full-bleed 2.5D scene plate with 24-step cliff-aware Parallax Occlusion Mapping (POM)
                // + 4-step binary refinement + depth-aware bilinear filtering so tilting a card yields
                // subtle, crisp shadow-box depth with zero silhouette rubber-stretching or rim smears.
                let inv_scale = 0.95 / s.scale.clamp(0.45, 2.0);
                let (cov_x, cov_y) = if aspect_plate > aspect_forge {
                    (aspect_forge / aspect_plate, 1.0)
                } else {
                    (1.0, aspect_plate / aspect_forge)
                };
                // Subtle recessed 3D view slant across the [0..1] depth volume (~5-6px max at full tilt)
                let vx = (yaw_rad.sin() * 0.075).clamp(-0.04, 0.04);
                let vy = (pitch_rad.sin() * 0.075).clamp(-0.04, 0.04);
                let vlen = vx.hypot(vy);
                let do_pom = vlen > 0.0005;
                let pwi = plate.width;
                let phi = plate.height;
                let raw = &plate.raw_rgba;
                let step_u = if do_pom { (vx / vlen) * (1.25 / pw) } else { 0.0 };
                let step_v = if do_pom { (vy / vlen) * (1.25 / ph) } else { 0.0 };

                #[inline]
                fn sample_depth(raw: &[u8], w: usize, h: usize, u: f32, v: f32) -> f32 {
                    let sx = ((u.clamp(0.0, 0.9999) * w as f32) as usize).min(w - 1);
                    let sy = ((v.clamp(0.0, 0.9999) * h as f32) as usize).min(h - 1);
                    raw[(sy * w + sx) * 4 + 3] as f32 * (1.0 / 255.0)
                }

                for py in 0..FORGE_H {
                    let y_off = py * FORGE_W;
                    let ny_scr = (py as f32 + 0.5) / FORGE_H as f32 - 0.5;
                    for px in 0..FORGE_W {
                        let nx_scr = (px as f32 + 0.5) / FORGE_W as f32 - 0.5;
                        let mut u = 0.5 + (nx_scr - s.pan_x * 0.25) * inv_scale * cov_x;
                        let v = 0.5 + (ny_scr - s.pan_y * 0.25) * inv_scale * cov_y;
                        if s.twist.abs() > 0.005 {
                            let a = (v - 0.5) * s.twist * 0.9;
                            u = 0.5 + (u - 0.5) * a.cos();
                        }

                        let (mut hit_u, mut hit_v) = (u, v);
                        if do_pom {
                            // Ray enters front glass (z=1.0) at (u - 0.5*vx, v - 0.5*vy) and marches
                            // to back wall (z=0.0) at (u + 0.5*vx, v + 0.5*vy).
                            const STEPS: usize = 24;
                            let u0 = u - vx * 0.5;
                            let v0 = v - vy * 0.5;
                            let du = vx / STEPS as f32;
                            let dv = vy / STEPS as f32;
                            let dz = 1.0 / STEPS as f32;

                            let mut cur_z = 1.0f32;
                            let mut cur_u = u0;
                            let mut cur_v = v0;
                            let mut prev_u = u0;
                            let mut prev_v = v0;
                            let mut prev_z = 1.0f32;
                            let mut bg_u = u0;
                            let mut bg_v = v0;
                            let mut bg_d = sample_depth(raw, pwi, phi, u0, v0);
                            let mut hit = false;

                            for step in 0..=STEPS {
                                let hd = sample_depth(raw, pwi, phi, cur_u, cur_v);
                                if hd <= bg_d + 0.02 {
                                    bg_u = cur_u;
                                    bg_v = cur_v;
                                    bg_d = hd;
                                }
                                if hd >= cur_z {
                                    // Detect disocclusion vertical wall: ray passed beneath a foreground
                                    // overhang (hd > prev_z) or landed on a soft-edge ramp leading straight
                                    // into a tall silhouette wall. Sample clean background outside the cliff
                                    // instead of smearing the foreground rim across the disocclusion gap.
                                    let ahead_d = sample_depth(
                                        raw,
                                        pwi,
                                        phi,
                                        cur_u + step_u * 1.5,
                                        cur_v + step_v * 1.5,
                                    );
                                    let is_cliff = step > 0
                                        && (hd > prev_z + 0.03
                                            || (ahead_d > prev_z + 0.10 && hd - bg_d > 0.10));
                                    if is_cliff {
                                        let (mut bu, mut bv) = (bg_u, bg_v);
                                        for k in [1.0f32, 2.0, 3.0] {
                                            let tu = bg_u - step_u * k;
                                            let tv = bg_v - step_v * k;
                                            if sample_depth(raw, pwi, phi, tu, tv) <= bg_d + 0.03 {
                                                bu = tu;
                                                bv = tv;
                                            }
                                        }
                                        hit_u = bu;
                                        hit_v = bv;
                                    } else {
                                        // 4-step binary refinement on genuine continuous surfaces
                                        let (mut lo_u, mut lo_v, mut lo_z) = (prev_u, prev_v, prev_z);
                                        let (mut hi_u, mut hi_v, mut hi_z) = (cur_u, cur_v, cur_z);
                                        for _ in 0..4 {
                                            let mu = (lo_u + hi_u) * 0.5;
                                            let mv = (lo_v + hi_v) * 0.5;
                                            let mz = (lo_z + hi_z) * 0.5;
                                            if sample_depth(raw, pwi, phi, mu, mv) >= mz {
                                                hi_u = mu;
                                                hi_v = mv;
                                                hi_z = mz;
                                            } else {
                                                lo_u = mu;
                                                lo_v = mv;
                                                lo_z = mz;
                                            }
                                        }
                                        hit_u = hi_u;
                                        hit_v = hi_v;
                                    }
                                    hit = true;
                                    break;
                                }
                                prev_u = cur_u;
                                prev_v = cur_v;
                                prev_z = cur_z;
                                cur_u += du;
                                cur_v += dv;
                                cur_z -= dz;
                            }
                            if !hit {
                                hit_u = u + vx * 0.5;
                                hit_v = v + vy * 0.5;
                            }
                        }

                        // Depth-aware bilinear sample so slow tilt is butter-smooth with zero cross-cliff bleed
                        let fx = (hit_u.clamp(0.0, 0.9999) * pw - 0.5).clamp(0.0, (pwi - 1) as f32);
                        let fy = (hit_v.clamp(0.0, 0.9999) * ph - 0.5).clamp(0.0, (phi - 1) as f32);
                        let x0 = fx.floor() as usize;
                        let y0 = fy.floor() as usize;
                        let x1 = (x0 + 1).min(pwi - 1);
                        let y1 = (y0 + 1).min(phi - 1);
                        let tx = fx - x0 as f32;
                        let ty = fy - y0 as f32;
                        let cx_i = (hit_u.clamp(0.0, 0.9999) * pw) as usize;
                        let cy_i = (hit_v.clamp(0.0, 0.9999) * ph) as usize;
                        let co = (cy_i.min(phi - 1) * pwi + cx_i.min(pwi - 1)) * 4;
                        let ref_d = raw[co + 3] as f32 * (1.0 / 255.0);

                        let taps = [
                            ((y0 * pwi + x0) * 4, (1.0 - tx) * (1.0 - ty)),
                            ((y0 * pwi + x1) * 4, tx * (1.0 - ty)),
                            ((y1 * pwi + x0) * 4, (1.0 - tx) * ty),
                            ((y1 * pwi + x1) * 4, tx * ty),
                        ];
                        let (mut wsum, mut lum_acc, mut gx_acc, mut gy_acc, mut d_acc) =
                            (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
                        for (to, bw) in taps {
                            let td = raw[to + 3] as f32 * (1.0 / 255.0);
                            if (td - ref_d).abs() < 0.14 {
                                wsum += bw;
                                lum_acc += raw[to] as f32 * bw;
                                gx_acc += raw[to + 1] as f32 * bw;
                                gy_acc += raw[to + 2] as f32 * bw;
                                d_acc += td * bw;
                            }
                        }
                        let (lum, pnx, pny, depth) = if wsum > 1e-4 {
                            let inv_w = 1.0 / wsum;
                            (
                                (lum_acc * inv_w) * (1.0 / 255.0),
                                ((gx_acc * inv_w) / 127.5 - 1.0).clamp(-1.0, 1.0),
                                ((gy_acc * inv_w) / 127.5 - 1.0).clamp(-1.0, 1.0),
                                d_acc * inv_w,
                            )
                        } else {
                            (
                                raw[co] as f32 * (1.0 / 255.0),
                                (raw[co + 1] as f32 / 127.5 - 1.0).clamp(-1.0, 1.0),
                                (raw[co + 2] as f32 / 127.5 - 1.0).clamp(-1.0, 1.0),
                                ref_d,
                            )
                        };
                        let pnz = (1.0 - pnx * pnx - pny * pny).max(0.08).sqrt();

                        let rnx = pnx * cy + pnz * sy;
                        let rnz0 = -pnx * sy + pnz * cy;
                        let rny = pny * cp - rnz0 * sp;
                        let rnz = (pny * sp + rnz0 * cp).max(0.08);
                        let inv_l = 1.0 / (rnx * rnx + rny * rny + rnz * rnz).sqrt().max(1e-6);

                        let idx = y_off + px;
                        self.surf_hit[idx] = 1;
                        self.surf_z[idx] = depth * 2.0 - 1.0;
                        self.surf_nx[idx] = rnx * inv_l;
                        self.surf_ny[idx] = rny * inv_l;
                        self.surf_nz[idx] = rnz * inv_l;
                        self.surf_ao[idx] = lum;
                        self.surf_role[idx] = ROLE_SCENE;
                    }
                }
                return true;
            }

            let inv_scale = 1.0 / s.scale.clamp(0.45, 2.0);
            let (fit_x, fit_y) = if aspect_plate > aspect_forge {
                (1.0, aspect_plate / aspect_forge)
            } else {
                (aspect_forge / aspect_plate, 1.0)
            };
            // Subtle 2.5D parallax shift driven by yaw/pitch and relief depth
            let para_x = (yaw_rad.sin() * 0.065).clamp(-0.08, 0.08);
            let para_y = (pitch_rad.sin() * 0.065).clamp(-0.08, 0.08);

            for py in 0..FORGE_H {
                let y_off = py * FORGE_W;
                let ny_scr = (py as f32 + 0.5) / FORGE_H as f32 - 0.5;
                for px in 0..FORGE_W {
                    let nx_scr = (px as f32 + 0.5) / FORGE_W as f32 - 0.5;
                    let mut u = 0.5 + (nx_scr - s.pan_x * 0.25) * inv_scale * fit_x;
                    let v = 0.5 + (ny_scr - s.pan_y * 0.25) * inv_scale * fit_y;
                    if s.twist.abs() > 0.005 {
                        let a = (v - 0.5) * s.twist * 0.9;
                        let du = u - 0.5;
                        u = 0.5 + du * a.cos();
                    }
                    // Two-step parallax refinement using local depth
                    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                        continue;
                    }
                    let sx0 = ((u * pw).floor() as usize).min(plate.width - 1);
                    let sy0 = ((v * ph).floor() as usize).min(plate.height - 1);
                    let d0 = plate.depth[sy0 * plate.width + sx0];
                    let u2 = u - para_x * (d0 - 0.5);
                    let v2 = v - para_y * (d0 - 0.5);
                    if !(0.0..1.0).contains(&u2) || !(0.0..1.0).contains(&v2) {
                        continue;
                    }
                    let sx = ((u2 * pw).floor() as usize).min(plate.width - 1);
                    let sy_idx = ((v2 * ph).floor() as usize).min(plate.height - 1);
                    let pidx = sy_idx * plate.width + sx;
                    if plate.mask[pidx] == 0 {
                        continue;
                    }
                    let idx = y_off + px;
                    let (pnx, pny, pnz) = (plate.nx[pidx], plate.ny[pidx], plate.nz[pidx]);
                    // Rotate plate normal by yaw/pitch so Lamp Orb & rim follow pose cleanly
                    let rnx = pnx * cy + pnz * sy;
                    let rnz0 = -pnx * sy + pnz * cy;
                    let rny = pny * cp - rnz0 * sp;
                    let rnz = (pny * sp + rnz0 * cp).max(0.05);
                    let inv_l = 1.0 / (rnx * rnx + rny * rny + rnz * rnz).sqrt().max(1e-6);
                    self.surf_hit[idx] = 1;
                    self.surf_z[idx] = plate.depth[pidx] * 2.2 - 1.1;
                    self.surf_nx[idx] = rnx * inv_l;
                    self.surf_ny[idx] = rny * inv_l;
                    self.surf_nz[idx] = rnz * inv_l;
                    self.surf_ao[idx] = plate.ao[pidx];
                    self.surf_role[idx] = ROLE_BONE;
                }
            }
            return true;
        }

        let mk = ((s.thorns * 20.0).round() as i32, (s.decay * 20.0).round() as i32);
        if !self.custom_mesh && (self.mesh.is_none() || self.mesh_key != mk) {
            self.mesh = Some(build_reaper_mesh(s.thorns, s.decay));
            self.mesh_key = mk;
            self.surf_key.clear();
        }
        let sk = format!(
            "{}_{:.2}_{:.2}_{:.3}_{:.3}_{:.3}_{:.3}_{}_{}_{:.3}",
            s.bypass, s.yaw, s.pitch, s.scale, s.pan_x, s.pan_y, s.twist, mk.0, mk.1, time_s
        );
        if sk == self.surf_key {
            return false;
        }
        self.surf_key = sk;
        self.surf_hit.fill(0);
        self.surf_z.fill(-1e9);
        if s.bypass {
            return true;
        }
        let mesh = self.mesh.as_ref().unwrap();
        let nv = mesh.pos.len();
        if self.proj_x.len() < nv {
            self.proj_x.resize(nv, 0.0);
            self.proj_y.resize(nv, 0.0);
            self.proj_z.resize(nv, 0.0);
            self.rot_n.resize(nv, [0.0; 3]);
        }
        let proj_x = &mut self.proj_x;
        let proj_y = &mut self.proj_y;
        let proj_z = &mut self.proj_z;
        let rot_n = &mut self.rot_n;

        let yaw = (s.yaw + if time_s > 0.0 { (time_s * 0.7).sin() * 4.5 } else { 0.0 }).to_radians();
        let pitch = s.pitch.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (cam_z, focal) = (3.85f32, 460.0 * s.scale);
        let cx = FORGE_W as f32 * 0.5 + s.pan_x * FORGE_W as f32 * 0.25;
        let cy_scr = FORGE_H as f32 * 0.52 + s.pan_y * FORGE_H as f32 * 0.25;

        for i in 0..nv {
            let [mut x, y, mut z] = mesh.pos[i];
            let [mut nx, ny, mut nz] = mesh.nrm[i];
            if s.twist.abs() > 0.005 {
                let (st, ct) = (y * s.twist * 1.35).sin_cos();
                (x, z) = (x * ct - z * st, x * st + z * ct);
                (nx, nz) = (nx * ct - nz * st, nx * st + nz * ct);
            }
            let x1 = x * cy + z * sy;
            let z1 = -x * sy + z * cy;
            let y2 = y * cp - z1 * sp;
            let z2 = y * sp + z1 * cp;

            let nx1 = nx * cy + nz * sy;
            let nz1 = -nx * sy + nz * cy;
            let ny2 = ny * cp - nz1 * sp;
            let nz2 = ny * sp + nz1 * cp;

            let inv_z = 1.0 / (cam_z - z2).max(0.4);
            proj_x[i] = cx + x1 * focal * inv_z;
            proj_y[i] = cy_scr - y2 * focal * inv_z;
            proj_z[i] = z2;
            rot_n[i] = [nx1, ny2, nz2];
        }

        for &[ia, ib, ic] in &mesh.idx {
            let (ia, ib, ic) = (ia as usize, ib as usize, ic as usize);
            let (ax, ay) = (proj_x[ia], proj_y[ia]);
            let (bx, by) = (proj_x[ib], proj_y[ib]);
            let (cx2, cy2) = (proj_x[ic], proj_y[ic]);
            let area = (bx - ax) * (cy2 - ay) - (by - ay) * (cx2 - ax);
            if area.abs() < 0.08 {
                continue;
            }
            let n_sign = if area < 0.0 { 1.0 } else { -1.0 };
            let min_x = ax.min(bx).min(cx2).floor().max(0.0) as usize;
            let max_x = ax.max(bx).max(cx2).ceil().min((FORGE_W - 1) as f32) as usize;
            let min_y = ay.min(by).min(cy2).floor().max(0.0) as usize;
            let max_y = ay.max(by).max(cy2).ceil().min((FORGE_H - 1) as f32) as usize;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            let inv_area = 1.0 / area;
            let (az, bz, cz2) = (proj_z[ia], proj_z[ib], proj_z[ic]);
            let (an, bn, cn) = (rot_n[ia], rot_n[ib], rot_n[ic]);
            let (aao, bao, cao) = (mesh.ao[ia], mesh.ao[ib], mesh.ao[ic]);
            let r_val = mesh.role[ia];

            let (e01x, e01y) = (ay - by, bx - ax);
            let (e12x, e12y) = (by - cy2, cx2 - bx);
            let (e20x, e20y) = (cy2 - ay, ax - cx2);

            for py in min_y..=max_y {
                let y_off = py * FORGE_W;
                let pcy = py as f32 + 0.5;
                let mut w0 = (min_x as f32 + 0.5 - bx) * e12x + (pcy - by) * e12y;
                let mut w1 = (min_x as f32 + 0.5 - cx2) * e20x + (pcy - cy2) * e20y;
                let mut w2 = (min_x as f32 + 0.5 - ax) * e01x + (pcy - ay) * e01y;

                for px in min_x..=max_x {
                    let inside = if area > 0.0 {
                        w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
                    } else {
                        w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
                    };
                    if inside {
                        let l0 = w0 * inv_area;
                        let l1 = w1 * inv_area;
                        let l2 = 1.0 - l0 - l1;
                        let z = l0 * az + l1 * bz + l2 * cz2;
                        let p_idx = y_off + px;
                        if z > self.surf_z[p_idx] {
                            self.surf_z[p_idx] = z;
                            self.surf_hit[p_idx] = 1;
                            let nnx = (l0 * an[0] + l1 * bn[0] + l2 * cn[0]) * n_sign;
                            let nny = (l0 * an[1] + l1 * bn[1] + l2 * cn[1]) * n_sign;
                            let nnz = (l0 * an[2] + l1 * bn[2] + l2 * cn[2]) * n_sign;
                            let nl = (nnx * nnx + nny * nny + nnz * nnz).sqrt().max(1e-6);
                            self.surf_nx[p_idx] = nnx / nl;
                            self.surf_ny[p_idx] = nny / nl;
                            self.surf_nz[p_idx] = nnz / nl;
                            self.surf_ao[p_idx] = l0 * aao + l1 * bao + l2 * cao;
                            self.surf_role[p_idx] = r_val;
                        }
                    }
                    w0 += e12x;
                    w1 += e20x;
                    w2 += e01x;
                }
            }
        }
        true
    }

    fn ensure_world(&mut self, world: &WorldNode, time_s: f32) -> bool {
        let mode = if world.bypass { WorldMode::Void } else { world.mode };
        let t_drift = time_s * 0.45;
        let wk = format!("{:?}_{:.3}_{:.3}_{:.2}", mode, world.horizon, world.density, t_drift);
        if wk == self.world_key {
            return false;
        }
        self.world_key = wk;
        let w_hor = world.horizon;
        let w_dens = world.density;
        let aspect = FORGE_W as f32 / FORGE_H as f32;
        let ec_x = 0.76f32;
        let ec_y = 0.26 + (w_hor - 0.5) * 0.22;
        let ec_r = 0.095 + w_dens * 0.036;

        for py in 0..FORGE_H {
            let ny = py as f32 / FORGE_H as f32;
            let y_off = py * FORGE_W;
            for px in 0..FORGE_W {
                let nx = px as f32 / FORGE_W as f32;
                let i = y_off + px;
                let (mut bg_l, mut bg_h) = (0.0f32, 0.0f32);
                match mode {
                    WorldMode::EclipseSea => {
                        let hor_y = 0.54 + (w_hor - 0.5) * 0.36;
                        if ny < hor_y {
                            let dx = (nx - ec_x) * aspect;
                            let dy = ny - ec_y;
                            let d = dx.hypot(dy);
                            let ang = dy.atan2(dx);
                            let flare = fbm(ang.cos() * 4.2 + t_drift, ang.sin() * 4.2 + d * 10.0, 3);
                            if d >= ec_r * 0.95 {
                                let ring_d = (d - ec_r * 0.95).max(0.001);
                                let ring = (-ring_d * (26.0 - w_dens * 7.5)).exp() * (0.65 + flare * 1.15);
                                let outer = (-ring_d * 8.5).exp() * 0.34 * (0.6 + flare * 0.8);
                                bg_l += (ring * 1.15 + outer) * (0.75 + w_dens * 0.35);
                                bg_h += ring * 0.65 + outer * 0.25;
                            }
                            let h_dist = (hor_y - ny).max(0.0);
                            let plume = fbm(nx * 5.2 + 2.1, ny * 4.8 - t_drift * 0.4, 3);
                            let h_glow = (-h_dist * (5.6 - w_dens * 1.6)).exp() * (0.30 + 0.88 * plume) * w_dens;
                            bg_l += h_glow * 0.58;
                            bg_h += h_glow * 0.36;
                        } else {
                            let wy = (ny - hor_y) / (1.0 - hor_y).max(0.05);
                            let persp = 1.0 / (0.14 + wy * 1.35);
                            let wave = fbm(
                                nx * 11.0 + (wy * 18.0 + t_drift * 2.0).sin() * 0.25,
                                wy * 24.0 * persp * 0.32 - t_drift,
                                3,
                            );
                            let refl = (-((nx - ec_x) / (0.20 + wy * 0.34)).powi(2)).exp();
                            let h_band = (-wy * 3.0).exp();
                            let crest = (wave - 0.40).max(0.0) * 1.95;
                            bg_l = crest * (0.24 + 0.68 * h_band + 0.60 * refl) * w_dens;
                            bg_h = crest * (0.15 + 0.38 * h_band);
                        }
                    }
                    WorldMode::PhosphorDrift => {
                        let diag = nx * 0.82 + (1.0 - ny) * 0.48 - (0.78 - w_hor * 0.46);
                        let n1 = fbm(nx * 3.8 + t_drift * 0.3, ny * 3.8 - t_drift * 0.2, 3);
                        let n2 = fbm(nx * 9.0 + n1 * 1.5, ny * 9.0, 2);
                        let cloud = (diag + (n1 - 0.48) * 0.56 + (n2 - 0.5) * 0.16).max(0.0);
                        bg_l = (cloud.powf(1.45) * 1.15 * w_dens).min(1.0);
                        bg_h = bg_l * 0.18;
                    }
                    WorldMode::Cathedral => {
                        if nx < 0.13 {
                            let stria = fbm(nx * 46.0, ny * 9.0, 3);
                            let edge = if (nx - 0.122).abs() < 0.012 || (nx - 0.03).abs() < 0.008 { 0.42 } else { 0.14 };
                            bg_l = (edge + stria * 0.38) * w_dens * 0.85;
                            bg_h = 0.06;
                        } else {
                            let stair = ny - (0.22 + (nx - 0.20) * 0.82);
                            let sc = 0.60 + (w_hor - 0.5) * 0.42 + (ny - 0.15) * 0.16;
                            let shaft = (-((nx - sc) / (0.095 + 0.08 * ny)).powi(2)).exp() * (1.0 - ny * 0.38);
                            if stair > 0.0 && stair < 0.26 {
                                let step = if (ny * 88.0 + nx * 10.0).sin() > 0.0 { 0.78 } else { 0.05 };
                                bg_l = step * (0.12 + shaft * 0.92) * w_dens * (1.0 - stair * 2.5);
                                bg_h = shaft * 0.22;
                            } else {
                                bg_l = shaft * 0.42 * w_dens;
                                bg_h = shaft * 0.18;
                            }
                        }
                    }
                    WorldMode::Vortex => {
                        let vx = (nx - 0.66) * aspect;
                        let vy = ny - (0.44 + (w_hor - 0.5) * 0.35);
                        let r = vx.hypot(vy);
                        let ang = vy.atan2(vx);
                        let arm = (ang * 4.0 + (r + 0.03).ln() * 9.5 - t_drift * 2.2).sin();
                        let n = fbm(nx * 8.0 + arm * 0.5, ny * 8.0, 3);
                        let core = (-r * 7.2).exp() * 1.15;
                        let bands = (arm * 0.5 + 0.5).max(0.0).powf(2.1) * (-r * 1.45).exp() * (0.42 + n * 0.75);
                        bg_l = (core + bands * 0.78) * w_dens;
                        bg_h = core * 0.55 + bands * 0.22;
                    }
                    WorldMode::Void => {
                        if hash2(px as i32 + 13, py as i32 + 71) > 0.9980 {
                            bg_l = 0.42 * w_dens;
                        }
                    }
                }
                self.world_lum[i] = bg_l;
                self.world_heat[i] = bg_h;
            }
        }
        true
    }

    fn apply_world_and_light(&mut self, world: &WorldNode, light: &LightNode) {
        let (lx, ly) = if light.bypass { (0.35, 0.55) } else { (light.lx, light.ly) };
        let r2 = lx * lx + ly * ly;
        // C0-continuous Z crossing at r^2 = 0.85 so dragging or tilting across the orb never pops.
        let lz = if r2 <= 0.85 {
            (0.85 - r2).sqrt()
        } else {
            -(r2 - 0.85).sqrt() * 1.15
        };
        let ll = (lx * lx + ly * ly + lz * lz).sqrt().max(1e-6);
        let (ldx, ldy, ldz) = (lx / ll, ly / ll, lz / ll);

        // Smooth front-hemisphere light + flat-card reference for 2.5D scene plates (ROLE_SCENE):
        // never flips behind the canvas and never shifts global sky/background brightness on tilt.
        let slz = (1.0 - r2 * 0.45).clamp(0.28, 1.0).sqrt();
        let sll = (lx * lx + ly * ly + slz * slz).sqrt().max(1e-6);
        let (sldx, sldy, sldz) = (lx / sll, ly / sll, slz / sll);
        let [fnx0, fny0, fnz0] = self.surf_flat_n;
        let flat_ndl = fnx0 * sldx + fny0 * sldy + fnz0 * sldz;
        let shl = (sldx * sldx + sldy * sldy + (sldz + 1.0) * (sldz + 1.0)).sqrt().max(1e-6);
        let (shx, shy, shz) = (sldx / shl, sldy / shl, (sldz + 1.0) / shl);
        let flat_ndh = (fnx0 * shx + fny0 * shy + fnz0 * shz).max(0.0);

        let crush = if light.bypass { 0.30 } else { light.crush };
        let rim_amt = if light.bypass { 0.65 } else { light.rim };
        let emit_mode = if light.bypass { EmitterMode::Eyes } else { light.emitter };
        let emit_int = if light.bypass { 0.85 } else { light.emit_int };
        let w_back = if world.bypass { 0.0 } else { world.backlight };
        let aspect = FORGE_W as f32 / FORGE_H as f32;

        for py in 0..FORGE_H {
            let ny = py as f32 / FORGE_H as f32;
            let y_off = py * FORGE_W;
            for px in 0..FORGE_W {
                let nx = px as f32 / FORGE_W as f32;
                let i = y_off + px;
                let mut bg_l = self.world_lum[i];
                let mut bg_h = self.world_heat[i];

                let mut god_ray = 0.0f32;
                if emit_mode == EmitterMode::Godray && emit_int > 0.01 {
                    let beam_x = 0.52 + lx * 0.24 + (ny - 0.3) * (-lx * 0.48);
                    let width = 0.075 + ny * 0.12;
                    god_ray = (-((nx - beam_x) / width).powi(2)).exp() * (1.0 - ny * 0.32) * emit_int;
                    bg_l += god_ray * 0.42;
                    bg_h += god_ray * 0.16;
                }

                let bg_floor = crush * 0.20;
                let c_bg = ((bg_l - bg_floor) / (1.0 - bg_floor).max(0.3)).clamp(0.0, 1.15);
                let c_bg_h = bg_h.min(1.0);

                if self.surf_hit[i] != 0 {
                    let r_val = self.surf_role[i];
                    let (fnx, fny, fnz) = (self.surf_nx[i], self.surf_ny[i], self.surf_nz[i]);
                    let ao = self.surf_ao[i];

                    if r_val == ROLE_SCENE {
                        let sndl = fnx * sldx + fny * sldy + fnz * sldz;
                        let relief = (sndl - flat_ndl) * 0.34 * rim_amt;
                        let depth01 = ((self.surf_z[i] + 1.0) * 0.5).clamp(0.0, 1.0);
                        let ndh = (fnx * shx + fny * shy + fnz * shz).max(0.0);
                        let bevel_spec = (ndh.powi(18) - flat_ndh.powi(18)).max(0.0)
                            * 0.28
                            * rim_amt
                            * depth01
                            * (0.25 + 0.75 * ao);
                        let mut fg_l = (ao + relief * (0.22 + 0.78 * ao) + bevel_spec).max(0.0);
                        if emit_mode == EmitterMode::Godray && emit_int > 0.01 {
                            fg_l += god_ray * 0.42;
                        }
                        if w_back > 0.01 && bg_l > 0.01 {
                            fg_l += bg_l * w_back * 0.22;
                        }
                        let floor = crush * 0.22;
                        fg_l = ((fg_l - floor) / (1.0 - floor - 0.03).max(0.20)).clamp(0.0, 1.25);
                        fg_l = fg_l.powf(0.80 + crush * 0.55).min(1.20);
                        let fg_h = ((fg_l - 0.32).max(0.0) * 1.15).clamp(0.0, 1.0);
                        self.tone_lum[i] = fg_l;
                        self.tone_depth[i] = depth01;
                        self.tone_heat[i] = fg_h;
                        self.tone_mask[i] = ROLE_SCENE;
                        continue;
                    }

                    let ndl = fnx * ldx + fny * ldy + fnz * ldz;
                    let fresnel = (1.0 - fnz.abs().clamp(0.0, 1.0)).powf(2.25);
                    let diff = ndl.max(0.0);
                    let rim = fresnel * (rim_amt * (0.45 + 0.55 * (ndl * 0.65 + 0.35).max(0.0)) + w_back * (0.50 + bg_l * 0.78));

                    let (mat_gain, spec) = match r_val {
                        ROLE_BONE => {
                            let hdot = (fnx * ldx * 0.5 + fny * ldy * 0.5 + fnz * (ldz + 1.0) * 0.5).max(0.0);
                            (1.32, hdot.powi(12) * 0.36)
                        }
                        ROLE_BLADE => {
                            let hl = (ldx * ldx + ldy * ldy + (ldz + 1.0) * (ldz + 1.0)).sqrt().max(1e-6);
                            let ndh = ((fnx * ldx + fny * ldy + fnz * (ldz + 1.0)) / hl).max(0.0);
                            (1.28, ndh.powi(22) * 0.76)
                        }
                        ROLE_HOOD => (0.78, 0.0),
                        ROLE_THORN => (1.48, 0.24),
                        _ => (1.0, 0.0),
                    };
                    let mut fg_l = (diff * mat_gain + spec) * (0.24 + 0.76 * ao) + rim * (0.38 + 0.62 * ao);
                    let mut fg_h = spec * 0.35 + rim * 0.15;

                    match emit_mode {
                        EmitterMode::Eyes if emit_int > 0.01 => {
                            if r_val == ROLE_EYE {
                                fg_l = 1.40 * emit_int;
                                fg_h = 0.90 * emit_int;
                            } else {
                                let ed = ((nx - 0.44) * aspect).hypot(ny - 0.39);
                                let spill = (-ed * 9.5).exp() * emit_int * 0.62;
                                fg_l += spill * if r_val == ROLE_BONE { 1.15 } else { 0.60 };
                                fg_h += spill * 0.52;
                            }
                        }
                        EmitterMode::Blade if emit_int > 0.01 => {
                            if r_val == ROLE_BLADE {
                                fg_l += (0.44 + fresnel * 0.78) * emit_int;
                                fg_h += 0.55 * emit_int;
                            } else if r_val == ROLE_BONE || r_val == ROLE_HOOD || r_val == ROLE_THORN {
                                let b_spill = (1.0 - ny * 1.45).max(0.0) * (fny * 0.7 + 0.3).max(0.0) * emit_int * 0.38;
                                fg_l += b_spill;
                                fg_h += b_spill * 0.4;
                            }
                        }
                        EmitterMode::Godray => {
                            fg_l += god_ray * (0.58 * mat_gain + fresnel * 0.38) * ao;
                            fg_h += god_ray * 0.25;
                        }
                        _ => {}
                    }
                    if r_val == ROLE_EYE && emit_mode != EmitterMode::Eyes {
                        fg_l = 0.0;
                    }

                    let floor = crush * 0.55;
                    fg_l = ((fg_l - floor) / (1.0 - floor * 0.82).max(0.18)).max(0.0);
                    fg_l = fg_l.min(1.5).powf(1.0 + crush * 0.65);

                    self.tone_lum[i] = (fg_l + w_back * 0.14 * bg_l * fresnel).min(1.25);
                    self.tone_depth[i] = (self.surf_z[i] + 1.2) * 0.42;
                    self.tone_heat[i] = fg_h.min(1.0);
                    self.tone_mask[i] = r_val;
                } else {
                    self.tone_lum[i] = c_bg;
                    self.tone_depth[i] = 0.0;
                    self.tone_heat[i] = c_bg_h;
                    self.tone_mask[i] = 0;
                }
            }
        }
    }

    fn copy_tone_to_tmp(&mut self) {
        self.tmp_lum.copy_from_slice(&self.tone_lum);
        self.tmp_depth.copy_from_slice(&self.tone_depth);
        self.tmp_heat.copy_from_slice(&self.tone_heat);
        self.tmp_mask.copy_from_slice(&self.tone_mask);
    }

    fn apply_distort(&mut self, node: &DistortNode, time_s: f32) {
        match *node {
            DistortNode::FieldWarp { mode, amount, scale, bypass } => {
                if bypass || amount * 34.0 < 0.2 { return; }
                self.copy_tone_to_tmp();
                let amt = amount * 34.0;
                let t = time_s * 0.9;
                let aspect = FORGE_W as f32 / FORGE_H as f32;
                for py in 0..FORGE_H {
                    let ny = py as f32 / FORGE_H as f32;
                    let y_off = py * FORGE_W;
                    for px in 0..FORGE_W {
                        let nx = px as f32 / FORGE_W as f32;
                        let (dx, dy) = match mode {
                            WarpMode::Curl => (
                                (fbm(nx * scale * 5.0 + t * 0.4, ny * scale * 5.0, 3) - 0.5) * amt * 2.2,
                                (fbm(nx * scale * 5.0 + 7.3, ny * scale * 5.0 + 3.1 - t * 0.4, 3) - 0.5) * amt * 2.2,
                            ),
                            WarpMode::Swirl => {
                                let rx = (nx - 0.46) * aspect;
                                let ry = ny - 0.44;
                                let r = rx.hypot(ry);
                                let (sa, ca) = ((-r * (1.2 + scale * 1.4)).exp() * amount * 3.4).sin_cos();
                                ((rx * ca - ry * sa - rx) * FORGE_H as f32, (rx * sa + ry * ca - ry) * FORGE_H as f32)
                            }
                            WarpMode::Ripple => (
                                (ny * 22.0 * scale + t * 2.5).sin() * amt * 0.85,
                                (nx * 14.0 * scale - t * 1.8).cos() * amt * 0.42,
                            ),
                        };
                        let sx = (px as f32 + dx).round().clamp(0.0, (FORGE_W - 1) as f32) as usize;
                        let sy = (py as f32 + dy).round().clamp(0.0, (FORGE_H - 1) as f32) as usize;
                        let si = sy * FORGE_W + sx;
                        let i = y_off + px;
                        self.tone_lum[i] = self.tmp_lum[si];
                        self.tone_depth[i] = self.tmp_depth[si];
                        self.tone_heat[i] = self.tmp_heat[si];
                        self.tone_mask[i] = self.tmp_mask[si];
                    }
                }
            }
            DistortNode::ScanTear { bands, shear, jagged, bypass } => {
                let shear_px = shear * 74.0;
                if bypass || shear_px < 0.5 { return; }
                self.copy_tone_to_tmp();
                let nb = bands.round().max(2.0) as i32;
                let t_seed = (time_s * 5.0).floor() as i32;
                let seams: Vec<(f32, f32, f32)> = (0..nb)
                    .map(|b| {
                        let sy = ((b as f32 + 0.3 + hash2(b * 7, 19 + t_seed) * 0.45) / nb as f32) * FORGE_H as f32;
                        let thick = 5.0 + hash2(b * 13, 31) * (18.0 + jagged * 16.0);
                        let dir = if (b & 1) != 0 { 1.0 } else { -1.0 };
                        let amp = (0.45 + hash2(b * 11, 53) * 0.65) * shear_px * dir;
                        (sy, thick, amp)
                    })
                    .collect();
                for py in 0..FORGE_H {
                    let mut shift = 0.0f32;
                    for (s_idx, &(sy, thick, amp)) in seams.iter().enumerate() {
                        let d = (py as f32 - sy).abs();
                        if d < thick {
                            let u = 1.0 - d / thick;
                            let jitter = 1.0 + (hash2(py as i32 * 3, s_idx as i32 * 17 + t_seed) - 0.5) * 1.4 * jagged;
                            shift += amp * u.powf(1.45) * jitter;
                        }
                    }
                    let i_shift = shift.round() as i32;
                    if i_shift == 0 { continue; }
                    let y_off = py * FORGE_W;
                    for px in 0..FORGE_W {
                        let sx = px as i32 + i_shift;
                        let i = y_off + px;
                        if sx >= 0 && (sx as usize) < FORGE_W {
                            let si = y_off + sx as usize;
                            self.tone_lum[i] = self.tmp_lum[si];
                            self.tone_depth[i] = self.tmp_depth[si];
                            self.tone_heat[i] = self.tmp_heat[si];
                            self.tone_mask[i] = self.tmp_mask[si];
                        } else {
                            self.tone_lum[i] = 0.0;
                            self.tone_depth[i] = 0.0;
                            self.tone_heat[i] = 0.0;
                            self.tone_mask[i] = 0;
                        }
                    }
                }
            }
            DistortNode::EchoCascade { count, drift, angle, scale_step, heat, bypass } => {
                if bypass { return; }
                self.copy_tone_to_tmp();
                let n = count.round().max(1.0) as usize;
                let (sa, ca) = angle.to_radians().sin_cos();
                let (dx_step, dy_step) = (ca * drift * 36.0, sa * drift * 36.0);
                let s_step = 1.0 + scale_step * 0.11;
                for k in 1..=n {
                    let fade = 0.76f32.powi(k as i32);
                    let inv_s = 1.0 / s_step.powi(k as i32);
                    let (ox, oy) = (dx_step * k as f32, dy_step * k as f32);
                    let h_add = (k as f32 / n as f32) * heat * 0.75;
                    for py in 0..FORGE_H {
                        let sy = ((py as f32 - FORGE_H as f32 * 0.5 - oy) * inv_s + FORGE_H as f32 * 0.5).round() as i32;
                        if sy < 0 || sy as usize >= FORGE_H { continue; }
                        let sy_off = sy as usize * FORGE_W;
                        let y_off = py * FORGE_W;
                        for px in 0..FORGE_W {
                            let sx = ((px as f32 - FORGE_W as f32 * 0.5 - ox) * inv_s + FORGE_W as f32 * 0.5).round() as i32;
                            if sx < 0 || sx as usize >= FORGE_W { continue; }
                            let si = sy_off + sx as usize;
                            let src_l = if self.tmp_mask[si] != 0 {
                                self.tmp_lum[si]
                            } else {
                                (self.tmp_lum[si] - 0.38).max(0.0) * 1.4
                            };
                            if src_l <= 0.04 { continue; }
                            let ghost = src_l * fade;
                            let i = y_off + px;
                            if ghost > self.tone_lum[i] * 0.85 {
                                self.tone_lum[i] = (self.tone_lum[i].max(ghost) + ghost * 0.22).min(1.2);
                                self.tone_heat[i] = self.tone_heat[i].max(self.tmp_heat[si] + h_add).min(1.0);
                                if self.tmp_depth[si] > self.tone_depth[i] {
                                    self.tone_depth[i] = self.tmp_depth[si] * 0.92;
                                }
                            }
                        }
                    }
                }
            }
            DistortNode::Scatter { spread, edge_bias, burn, bypass } => {
                let sp_px = spread * 16.0;
                if bypass || sp_px < 0.4 { return; }
                self.copy_tone_to_tmp();
                let t_seed = (time_s * 12.0).floor() as i32;
                for py in 1..(FORGE_H - 1) {
                    let y_off = py * FORGE_W;
                    for px in 1..(FORGE_W - 1) {
                        let i = y_off + px;
                        let rad = if edge_bias > 0.05 {
                            let g = (self.tmp_lum[i + 1] - self.tmp_lum[i - 1]).abs()
                                + (self.tmp_lum[i + FORGE_W] - self.tmp_lum[i - FORGE_W]).abs();
                            let w = (g * 2.8 + self.tmp_lum[i] * 0.45).min(1.0);
                            sp_px * ((1.0 - edge_bias) + edge_bias * w * 1.65)
                        } else {
                            sp_px
                        };
                        if rad < 0.5 { continue; }
                        let a = hash2(px as i32 * 3 + t_seed, py as i32 * 5 + 11) * std::f32::consts::TAU;
                        let r = hash2(px as i32 * 7 + 3, py as i32 * 11 + t_seed).powf(0.7) * rad;
                        let sx = (px as f32 + a.cos() * r).round().clamp(0.0, (FORGE_W - 1) as f32) as usize;
                        let sy = (py as f32 + a.sin() * r).round().clamp(0.0, (FORGE_H - 1) as f32) as usize;
                        let si = sy * FORGE_W + sx;
                        let sl = self.tmp_lum[si];
                        self.tone_lum[i] = (sl * (1.0 + burn * 0.35)).min(1.2);
                        self.tone_depth[i] = self.tmp_depth[si];
                        self.tone_heat[i] = (self.tmp_heat[si] + burn * sl * 0.25).min(1.0);
                        self.tone_mask[i] = self.tmp_mask[si];
                    }
                }
            }
        }
    }

    fn apply_print(&mut self, print: &PrintNode) {
        if print.bypass {
            self.print_lum.copy_from_slice(&self.tone_lum);
            self.print_heat.copy_from_slice(&self.tone_heat);
            return;
        }
        match print.mode {
            PrintMode::Stipple => {
                let cell = (print.pitch * 0.55).round().max(1.0) as usize;
                let w_exp = 1.05 / print.weight.max(0.45);
                for py in 0..FORGE_H {
                    let y_off = py * FORGE_W;
                    let cy = py / cell;
                    for px in 0..FORGE_W {
                        let i = y_off + px;
                        let lum = (self.tone_lum[i] + print.cut * 0.42).clamp(0.0, 1.15);
                        if lum <= 0.018 {
                            self.print_lum[i] = 0.0;
                            self.print_heat[i] = 0.0;
                            continue;
                        }
                        if lum.min(1.0).powf(w_exp) > stipple_noise(px / cell, cy) {
                            self.print_lum[i] = (0.34 + lum * 0.68).min(1.0);
                            self.print_heat[i] = self.tone_heat[i];
                        } else {
                            self.print_lum[i] = 0.0;
                            self.print_heat[i] = 0.0;
                        }
                    }
                }
            }
            PrintMode::Dither => {
                // Chunky grainy pixelated 4x4 Bayer dither (4-tier zine ink + organic grain
                // mixed into the dither threshold, matching Arena of Ideas' locked Gold aesthetic).
                let cell = (print.pitch * 0.72).round().max(1.0) as usize;
                let w_exp = 1.0 / print.weight.max(0.45);
                let grain_amp = 0.085 + 0.035 * (print.weight - 0.75).clamp(0.0, 0.8);
                let cols = FORGE_W.div_ceil(cell);
                let rows = FORGE_H.div_ceil(cell);
                for cy in 0..rows {
                    let y0 = cy * cell;
                    let y1 = (y0 + cell).min(FORGE_H);
                    let by = (cy & 3) * 4;
                    for cx in 0..cols {
                        let x0 = cx * cell;
                        let x1 = (x0 + cell).min(FORGE_W);
                        // Cell-averaged luminance so chunky 2x2 pixels stay crisp and cohesive
                        let mut acc_l = 0.0f32;
                        let mut acc_h = 0.0f32;
                        let mut cnt = 0.0f32;
                        for py in y0..y1 {
                            let row = py * FORGE_W;
                            for px in x0..x1 {
                                let i = row + px;
                                acc_l += self.tone_lum[i];
                                acc_h += self.tone_heat[i];
                                cnt += 1.0;
                            }
                        }
                        let raw_l = acc_l / cnt.max(1.0);
                        let raw_h = acc_h / cnt.max(1.0);
                        let lum = (raw_l + print.cut * 0.42).clamp(0.0, 1.15);
                        if lum <= 0.022 {
                            for py in y0..y1 {
                                let row = py * FORGE_W;
                                for px in x0..x1 {
                                    self.print_lum[row + px] = 0.0;
                                    self.print_heat[row + px] = 0.0;
                                }
                            }
                            continue;
                        }
                        let lit = lum.min(1.0).powf(w_exp);
                        // Approximate Gaussian grain from 3 deterministic hashes per cell
                        let icx = cx as i32;
                        let icy = cy as i32;
                        let g = (hash2(icx * 3 + 11, icy * 5 + 29)
                            + hash2(icx * 7 + 53, icy * 11 + 71)
                            + hash2(icx * 13 + 97, icy * 17 + 131)
                            - 1.5)
                            * (grain_amp * 1.35);
                        let b = BAYER4[by + (cx & 3)] as f32 / 16.0;
                        let levels = 4.0f32;
                        let v = (lit + g + (b - 0.5) * (1.0 / levels)).clamp(0.0, 0.999);
                        let q = (v * levels).floor() / (levels - 1.0);
                        let h_out = if q >= 0.95 { raw_h.max(0.85) } else { raw_h };
                        for py in y0..y1 {
                            let row = py * FORGE_W;
                            let scan = if cell >= 2 && (py & 1) == 1 { 0.94 } else { 1.0 };
                            let pl = q * scan;
                            for px in x0..x1 {
                                let i = row + px;
                                self.print_lum[i] = pl;
                                self.print_heat[i] = h_out;
                            }
                        }
                    }
                }
            }
            PrintMode::Halftone => {
                let step = (print.pitch * 1.45).max(2.6);
                let inv_step = 1.0 / step;
                let c45 = std::f32::consts::FRAC_1_SQRT_2;
                for py in 0..FORGE_H {
                    let y_off = py * FORGE_W;
                    for px in 0..FORGE_W {
                        let i = y_off + px;
                        let lum = (self.tone_lum[i] + print.cut * 0.45).clamp(0.0, 1.0);
                        if lum <= 0.025 {
                            self.print_lum[i] = 0.0;
                            self.print_heat[i] = 0.0;
                            continue;
                        }
                        let u = (px as f32 * c45 - py as f32 * c45) * inv_step;
                        let v = (px as f32 * c45 + py as f32 * c45) * inv_step;
                        let dist = (u - u.floor() - 0.5).hypot(v - v.floor() - 0.5);
                        let radius = lum.sqrt() * 0.56 * print.weight;
                        let edge = ((radius - dist) * step * 0.95 + 0.5).clamp(0.0, 1.0);
                        self.print_lum[i] = edge * (0.45 + 0.55 * lum);
                        self.print_heat[i] = if edge > 0.1 { self.tone_heat[i] } else { 0.0 };
                    }
                }
            }
            PrintMode::Contour => {
                self.print_lum.fill(0.0);
                self.print_heat.fill(0.0);
                let freq = 4.5 + (6.5 - print.pitch) * 2.2;
                let line_w = (0.14 + print.weight * 0.16) * 1.4;
                for py in 1..(FORGE_H - 1) {
                    let y_off = py * FORGE_W;
                    for px in 1..(FORGE_W - 1) {
                        let i = y_off + px;
                        let raw_l = self.tone_lum[i];
                        if raw_l <= 0.025 && self.tone_mask[i] == 0 { continue; }
                        let f = (self.tone_depth[i] * 0.62 + raw_l * 0.52) * freq + print.cut * 2.0;
                        let fx = ((self.tone_depth[i + 1] * 0.62 + self.tone_lum[i + 1] * 0.52)
                            - (self.tone_depth[i - 1] * 0.62 + self.tone_lum[i - 1] * 0.52)) * freq * 0.5;
                        let fy = ((self.tone_depth[i + FORGE_W] * 0.62 + self.tone_lum[i + FORGE_W] * 0.52)
                            - (self.tone_depth[i - FORGE_W] * 0.62 + self.tone_lum[i - FORGE_W] * 0.52)) * freq * 0.5;
                        let grad = fx.hypot(fy).clamp(0.06, 1.6);
                        let d_line = ((f - f.floor()) - 0.5).abs() / grad;
                        let sil = self.tone_mask[i] > 0
                            && (self.tone_mask[i - 1] == 0 || self.tone_mask[i + 1] == 0
                                || self.tone_mask[i - FORGE_W] == 0 || self.tone_mask[i + FORGE_W] == 0);
                        let line = if sil { 0.92 } else { (1.0 - d_line / line_w.max(0.12)).clamp(0.0, 1.0) };
                        let vis = if self.tone_mask[i] > 0 {
                            0.38 + 0.62 * (raw_l * 1.45).min(1.0)
                        } else {
                            (raw_l * 1.2).min(1.0)
                        };
                        self.print_lum[i] = line * vis;
                        self.print_heat[i] = if line > 0.15 { self.tone_heat[i].max(line * 0.45) } else { 0.0 };
                    }
                }
            }
            PrintMode::Mezzotint => {
                let grain_amp = 0.07 + (print.pitch / 6.0) * 0.24;
                let w_exp = 1.15 / print.weight.max(0.5);
                for py in 0..FORGE_H {
                    let y_off = py * FORGE_W;
                    for px in 0..FORGE_W {
                        let i = y_off + px;
                        let lum = (self.tone_lum[i] + print.cut * 0.35).clamp(0.0, 1.15);
                        if lum <= 0.006 {
                            self.print_lum[i] = 0.0;
                            self.print_heat[i] = 0.0;
                            continue;
                        }
                        let g = (hash2(px as i32 * 3 + 19, py as i32 * 3 + 53) - 0.5) * 2.0 * grain_amp;
                        self.print_lum[i] = (lum.powf(w_exp) + g * (0.25 + 0.75 * lum)).clamp(0.0, 1.0);
                        self.print_heat[i] = self.tone_heat[i];
                    }
                }
            }
            PrintMode::Filaments => {
                self.print_lum.fill(0.0);
                self.print_heat.fill(0.0);
                let mut lit_seeds = Vec::with_capacity(24000);
                for i in 0..NPIX {
                    if self.tone_mask[i] > 0 {
                        if self.tone_lum[i] + print.cut * 0.35 > 0.06 {
                            lit_seeds.push(i);
                        }
                    } else if self.tone_lum[i] > 0.14 && self.tone_lum[i] * 0.38 > stipple_noise(i % FORGE_W, i / FORGE_W) {
                        self.print_lum[i] = self.tone_lum[i] * 0.42;
                        self.print_heat[i] = self.tone_heat[i];
                    }
                }
                if !lit_seeds.is_empty() {
                    let strands = (1800.0 + (6.2 - print.pitch) * 650.0).round().max(100.0) as i32;
                    let steps = (20.0 + print.weight * 16.0).round().max(6.0) as usize;
                    for s in 0..strands {
                        let pick = lit_seeds[(hash2(s * 13 + 7, 101) * lit_seeds.len() as f32) as usize % lit_seeds.len()];
                        let l0 = self.tone_lum[pick] + print.cut * 0.32;
                        if hash2(s * 19, 277) > (l0 * 1.45 + 0.12).min(1.0) { continue; }
                        let mut sx = (pick % FORGE_W) as f32;
                        let mut sy = (pick / FORGE_W) as f32;
                        let dir_sign = if (s & 1) != 0 { 1.0 } else { -1.0 };
                        let phase = hash2(s, 307) * std::f32::consts::TAU;
                        for st in 0..steps {
                            let (ix, iy) = (sx as i32, sy as i32);
                            if ix < 1 || ix >= (FORGE_W - 1) as i32 || iy < 1 || iy >= (FORGE_H - 1) as i32 { break; }
                            let idx2 = iy as usize * FORGE_W + ix as usize;
                            let lum = self.tone_lum[idx2] + print.cut * 0.30;
                            if (self.tone_mask[idx2] == 0 && st > 4) || (lum < 0.03 && st > 3) { break; }
                            let curl_a = (fbm(sx * 0.042 + phase, sy * 0.042, 2) - 0.5) * std::f32::consts::TAU;
                            let mut vx = -self.surf_ny[idx2] * dir_sign * 0.62 + curl_a.cos() * 0.66;
                            let mut vy = self.surf_nx[idx2] * dir_sign * 0.62 + curl_a.sin() * 0.66;
                            let vl = vx.hypot(vy).max(1e-6);
                            vx /= vl;
                            vy /= vl;
                            let taper = (((st as f32 + 0.5) / steps as f32) * std::f32::consts::PI).sin();
                            let ink = ((0.34 + lum * 0.85) * (0.42 + 0.58 * taper)).min(1.0);
                            self.print_lum[idx2] = (self.print_lum[idx2] + ink * 0.62).min(1.0);
                            self.print_heat[idx2] = self.print_heat[idx2].max(self.tone_heat[idx2] + ink * 0.30).min(1.0);
                            sx += vx * 1.55;
                            sy += vy * 1.55;
                        }
                    }
                }
            }
        }
    }

    fn apply_grade(&mut self, grade: &GradeNode) {
        if self.lut_key != grade.ramp {
            let ramp_spec = self.tokens.ramp(&grade.ramp)
                .or_else(|| self.tokens.ramps.first())
                .expect("UiTokens must contain at least one ramp");
            self.lut_cache = build_ramp_lut(ramp_spec);
            self.lut_key = grade.ramp.clone();
        }
        let dual_seam = if let Some(sec_id) = grade.secondary_ramp.as_deref().filter(|s| !s.is_empty() && *s != grade.ramp) {
            if self.lut2_key != sec_id {
                let ramp2 = self.tokens.ramp(sec_id)
                    .or_else(|| self.tokens.ramps.first())
                    .expect("UiTokens must contain at least one ramp");
                self.lut2_cache = build_ramp_lut(ramp2);
                self.lut2_key = sec_id.to_string();
            }
            Some(FusionSeam::new(FusionSplitSpec {
                angle_deg: grade.seam_angle_deg.unwrap_or(0.0),
                jag_amp: 12.0,
                step_px: 16.0,
                seed: 404,
            }))
        } else {
            None
        };
        let lut1 = &self.lut_cache;
        let lut2 = &self.lut2_cache;
        let split_px = if grade.bypass { 0 } else { (grade.split * 7.0).round() as i32 };
        let bloom_amt = if grade.bypass { 0.0 } else { grade.bloom };
        let dust_amt = if grade.bypass { 0.0 } else { grade.dust };

        if bloom_amt > 0.02 {
            for i in 0..NPIX {
                let b = self.print_lum[i] - 0.55;
                self.bloom_buf[i] = if b > 0.0 { b * 2.1 } else { 0.0 };
            }
            let rad = 5usize;
            let inv_k = 1.0 / (rad * 2 + 1) as f32;
            for py in 0..FORGE_H {
                let y_off = py * FORGE_W;
                let mut acc = 0.0f32;
                for px in 0..rad { acc += self.bloom_buf[y_off + px]; }
                for px in 0..FORGE_W {
                    if px + rad < FORGE_W { acc += self.bloom_buf[y_off + px + rad]; }
                    if px > rad { acc -= self.bloom_buf[y_off + px - rad - 1]; }
                    self.tmp_lum[y_off + px] = acc * inv_k;
                }
            }
            for px in 0..FORGE_W {
                let mut acc = 0.0f32;
                for py in 0..rad { acc += self.tmp_lum[py * FORGE_W + px]; }
                for py in 0..FORGE_H {
                    if py + rad < FORGE_H { acc += self.tmp_lum[(py + rad) * FORGE_W + px]; }
                    if py > rad { acc -= self.tmp_lum[(py - rad - 1) * FORGE_W + px]; }
                    self.bloom_buf[py * FORGE_W + px] = acc * inv_k;
                }
            }
        }

        for py in 0..FORGE_H {
            let y_off = py * FORGE_W;
            let vy = (py as f32 / FORGE_H as f32 - 0.5) * 2.0;
            let card_y = 136.0 + (py as f32 + 0.5);
            for px in 0..FORGE_W {
                let i = y_off + px;
                let vx = (px as f32 / FORGE_W as f32 - 0.5) * 2.0;
                let lut = if let Some(ref seam) = dual_seam {
                    let card_x = 62.0 + (px as f32 + 0.5);
                    if seam.side_at_card(card_x, card_y) == 1 { lut2 } else { lut1 }
                } else {
                    lut1
                };
                let vig = if dust_amt > 0.0 {
                    (1.0 - (vx * vx + vy * vy) * 0.18 * dust_amt).max(0.42)
                } else {
                    1.0
                };
                let mut l_c = self.print_lum[i];
                let mut h_c = self.print_heat[i];
                if bloom_amt > 0.02 {
                    let bl = self.bloom_buf[i] * bloom_amt * 0.78;
                    l_c = (l_c + bl).min(1.0);
                    h_c = (h_c + bl * 0.45).min(1.0);
                }
                if dust_amt > 0.05 && hash2(px as i32 + 313, py as i32 + 701) > 1.0 - dust_amt * 0.0022 {
                    l_c = l_c.max(0.72);
                }
                let idx_c = (((l_c * 0.82 + h_c * 0.24) * vig * 255.0).round().clamp(0.0, 255.0)) as usize;
                let [mut r, g, mut b] = lut[idx_c];

                if split_px > 0 {
                    let rx = (px as i32 - split_px).clamp(0, (FORGE_W - 1) as i32) as usize;
                    let bx = (px as i32 + split_px).clamp(0, (FORGE_W - 1) as i32) as usize;
                    let ri = y_off + rx;
                    let bi = y_off + bx;
                    let idx_r = (((self.print_lum[ri] * 0.85 + self.print_heat[ri] * 0.28) * vig * 255.0).round().clamp(0.0, 255.0)) as usize;
                    let idx_b = (((self.print_lum[bi] * 0.82 + self.print_heat[bi] * 0.14) * vig * 255.0).round().clamp(0.0, 255.0)) as usize;
                    r = (r as f32 * 0.35 + lut[idx_r][0] as f32 * 0.78).round().min(255.0) as u8;
                    b = (b as f32 * 0.35 + lut[idx_b][2] as f32 * 0.78).round().min(255.0) as u8;
                }
                let o = i * 4;
                self.rgba_out[o] = r;
                self.rgba_out[o + 1] = g;
                self.rgba_out[o + 2] = b;
                self.rgba_out[o + 3] = 255;
            }
        }
    }
}

/// Canonical risograph ramp id for each Arena of Ideas color.
pub fn color_default_ramp(color_id: &str) -> &'static str {
    match color_id {
        "solar" | "gold" => "gilded_ash",
        "crimson" => "blood_wire",
        "cobalt" => "cobalt_optic",
        "emerald" => "phosphor",
        "violet" => "abyssal_zine",
        _ => "bone_mono",
    }
}

/// Fast deterministic SplitMix64 helper for per-instance `print_seed` craft variance.
#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[inline]
fn seed_f32(seed: u64, salt: u64) -> f32 {
    let h = splitmix64(seed ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03));
    ((h >> 40) as f32) / ((1u64 << 24) as f32)
}

/// Modulates a `ForgeChain` subtly for the 4-tier Portrait Forge craft ladder and
/// deterministic per-instance `print_seed` variance while keeping the portrait faithful.
pub fn apply_rarity_to_forge_chain(
    base: &ForgeChain,
    rarity: crate::schema::CardRarity,
    print_seed: u64,
) -> ForgeChain {
    use crate::schema::CardRarity;
    let mut c = base.clone();
    match rarity {
        CardRarity::Common => {
            c.print.pitch = (c.print.pitch * 1.18).clamp(0.8, 6.0);
            c.grade.dust = (c.grade.dust + 0.16).clamp(0.0, 1.0);
            c.grade.bloom = (c.grade.bloom * 0.50).clamp(0.0, 1.0);
        }
        CardRarity::Rare => {
            c.print.pitch = (c.print.pitch * 0.94).clamp(0.8, 6.0);
            c.light.rim = (c.light.rim + 0.14).clamp(0.0, 1.6);
            c.grade.dust = (c.grade.dust * 0.72).clamp(0.0, 1.0);
        }
        CardRarity::Epic => {
            c.print.pitch = (c.print.pitch * 0.85).clamp(0.8, 6.0);
            c.grade.bloom = (c.grade.bloom + 0.08).clamp(0.0, 1.0);
            c.grade.dust = (c.grade.dust * 0.55).clamp(0.0, 1.0);
        }
        CardRarity::Legendary => {
            c.print.pitch = (c.print.pitch * 0.80).clamp(0.8, 6.0);
            c.grade.bloom = (c.grade.bloom + 0.15).clamp(0.0, 1.0);
            c.grade.dust = (c.grade.dust * 0.40).clamp(0.0, 1.0);
        }
    }
    // Subtle deterministic per-instance light azimuth drift so copies feel like unique prints
    if print_seed != 0 {
        let dlx = (seed_f32(print_seed, 11) - 0.5) * 0.12;
        let dly = (seed_f32(print_seed, 23) - 0.5) * 0.10;
        c.light.lx = (c.light.lx + dlx).clamp(-1.0, 1.0);
        c.light.ly = (c.light.ly + dly).clamp(-1.0, 1.0);
    }
    c
}

#[inline]
fn screen_blend(base: f32, add: f32) -> f32 {
    let b = (base / 255.0).clamp(0.0, 1.0);
    let a = (add / 255.0).clamp(0.0, 1.0);
    (1.0 - (1.0 - b) * (1.0 - a)) * 255.0
}

#[inline]
fn adjust_sat_contrast(rgb: [f32; 3], sat: f32, contrast: f32, bright: f32) -> [f32; 3] {
    let lum = rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114;
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let s = lum + (rgb[i] - lum) * sat;
        let c = (s - 127.5) * contrast + 127.5;
        out[i] = (c * bright).clamp(0.0, 255.0);
    }
    out
}

/// Applies the 4-tier Portrait Forge craft ladder directly to a `w × h` portrait RGBA buffer
/// (516×332) BEFORE aperture SDF clipping, guaranteeing 100% strict confinement inside the
/// portrait aperture with zero bleed onto the card frame, title, or rules box.
pub fn apply_rarity_portrait_finish(
    rgba: &mut [u8],
    w: usize,
    h: usize,
    rarity: crate::schema::CardRarity,
    print_seed: u64,
    is_fusion: bool,
) {
    use crate::schema::CardRarity;
    if rgba.len() < w * h * 4 || w == 0 || h == 0 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let seed_ox = ((splitmix64(print_seed ^ 0x517C_C1B7) % 19) as usize) + 1;
    let seed_oy = ((splitmix64(print_seed ^ 0xA2F1_3947) % 19) as usize) + 1;
    let phase_x = (seed_f32(print_seed, 31) - 0.5) * 0.10;
    let phase_y = (seed_f32(print_seed, 47) - 0.5) * 0.08;

    match rarity {
        CardRarity::Common => {
            // Weathered matte border & dusty coarser dither
            for py in 0..h {
                let fy = py as f32;
                let ey = fy.min(hf - 1.0 - fy);
                for px in 0..w {
                    let fx = px as f32;
                    let ex = fx.min(wf - 1.0 - fx);
                    let edge_d = ex.min(ey);
                    let o = (py * w + px) * 4;
                    let base = [rgba[o] as f32, rgba[o + 1] as f32, rgba[o + 2] as f32];
                    let mut c = adjust_sat_contrast(base, 0.70, 0.90, 0.90);

                    // Coarser 3x3 dusty paper/ink dither grain
                    let cx = (px + seed_ox) / 3;
                    let cy = (py + seed_oy) / 3;
                    let n = hash2(cx as i32 * 5 + 17, cy as i32 * 7 + 41);
                    let b = BAYER4[((cy & 3) * 4) + (cx & 3)] as f32 / 16.0;
                    let dust_delta = ((n - 0.5) * 18.0) + ((b - 0.5) * 14.0);
                    for ch in &mut c {
                        *ch = (*ch + dust_delta).clamp(0.0, 255.0);
                    }
                    // Occasional pale archival dust speck
                    if n > 0.945 {
                        c[0] = (c[0] * 0.78 + 206.0 * 0.22).min(255.0);
                        c[1] = (c[1] * 0.78 + 196.0 * 0.22).min(255.0);
                        c[2] = (c[2] * 0.78 + 178.0 * 0.22).min(255.0);
                    }
                    // Weathered dark matte inner border
                    if edge_d < 22.0 {
                        let vt = (1.0 - edge_d / 22.0).powi(2) * 0.34;
                        for ch in &mut c {
                            *ch *= 1.0 - vt;
                        }
                    }
                    rgba[o] = c[0].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        CardRarity::Rare => {
            // Crisp dither & clean silver-ice rim light
            for py in 0..h {
                let fy = py as f32;
                let v = fy / hf;
                let ey = fy.min(hf - 1.0 - fy);
                for px in 0..w {
                    let fx = px as f32;
                    let u = fx / wf;
                    let ex = fx.min(wf - 1.0 - fx);
                    let edge_d = ex.min(ey);
                    let o = (py * w + px) * 4;
                    let base = [rgba[o] as f32, rgba[o + 1] as f32, rgba[o + 2] as f32];
                    let mut c = adjust_sat_contrast(base, 1.07, 1.13, 1.02);

                    // Crisp 1x1 Bayer micro-dither snap
                    let b = BAYER4[(((py + seed_oy) & 3) * 4) + ((px + seed_ox) & 3)] as f32 / 16.0;
                    let crisp = (b - 0.5) * 6.5;
                    for ch in &mut c {
                        *ch = (*ch + crisp).clamp(0.0, 255.0);
                    }

                    // Clean silver-ice upper rim sheen (subtle directional bias from print_seed)
                    let top_band = (1.0 - (v / 0.46)).clamp(0.0, 1.0).powf(1.75);
                    let horiz_sheen = 0.72 + 0.28 * (1.0 - ((u - (0.5 + phase_x)).abs() * 1.4).min(1.0));
                    let sheen = top_band * horiz_sheen * 0.38;
                    if sheen > 0.002 {
                        c[0] = screen_blend(c[0], 210.0 * sheen);
                        c[1] = screen_blend(c[1], 238.0 * sheen);
                        c[2] = screen_blend(c[2], 255.0 * sheen);
                    }

                    // Crisp inset silver-blue rim light hugging the aperture interior
                    if edge_d < 18.0 {
                        let rim_t = (1.0 - edge_d / 18.0).powf(1.85);
                        let top_boost = if fy < 18.0 { 1.40 } else { 0.78 };
                        let ra = (rim_t * 0.58 * top_boost).clamp(0.0, 0.84);
                        c[0] = screen_blend(c[0], (168.0 + 48.0 * (1.0 - v)) * ra);
                        c[1] = screen_blend(c[1], (220.0 + 26.0 * (1.0 - v)) * ra);
                        c[2] = screen_blend(c[2], 255.0 * ra);
                    }
                    rgba[o] = c[0].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        CardRarity::Epic => {
            // Fine stipple & subtle velvety violet rim bloom
            for py in 0..h {
                let fy = py as f32;
                let ny = (fy / hf - 0.5) * 2.0;
                let ey = fy.min(hf - 1.0 - fy);
                for px in 0..w {
                    let fx = px as f32;
                    let nx = (fx / wf - 0.5) * 2.0;
                    let ex = fx.min(wf - 1.0 - fx);
                    let edge_d = ex.min(ey);
                    let o = (py * w + px) * 4;
                    let base = [rgba[o] as f32, rgba[o + 1] as f32, rgba[o + 2] as f32];
                    let mut c = adjust_sat_contrast(base, 1.18, 1.09, 1.02);

                    // Fine stipple micro-grid matching View 4 `.fin-epic` radial dots
                    let gx = (px + seed_ox) % 5;
                    let gy = (py + seed_oy) % 5;
                    if gx == 2 && gy == 2 {
                        let dot_a = 0.24;
                        c[0] = screen_blend(c[0], 242.0 * dot_a);
                        c[1] = screen_blend(c[1], 216.0 * dot_a);
                        c[2] = screen_blend(c[2], 255.0 * dot_a);
                    }

                    // Velvety violet elliptical perimeter wash
                    let ell = ((nx - phase_x * 0.5) / 0.86).hypot((ny - phase_y * 0.5) / 0.80);
                    if ell > 0.62 {
                        let vt = ((ell - 0.62) / 0.58).clamp(0.0, 1.0).powf(1.55) * 0.34;
                        c[0] = c[0] * (1.0 - vt * 0.32) + 158.0 * vt;
                        c[1] = c[1] * (1.0 - vt * 0.42) + 68.0 * vt;
                        c[2] = c[2] * (1.0 - vt * 0.22) + 236.0 * vt;
                    }

                    // Luminous violet-lavender inset rim bloom
                    if edge_d < 24.0 {
                        let bt = (1.0 - edge_d / 24.0).powf(1.85);
                        let ba = bt * 0.54;
                        c[0] = screen_blend(c[0], 200.0 * ba);
                        c[1] = screen_blend(c[1], 122.0 * ba);
                        c[2] = screen_blend(c[2], 255.0 * ba);
                        if edge_d < 4.0 {
                            let ha = (1.0 - edge_d / 4.0) * 0.38;
                            c[0] = screen_blend(c[0], 244.0 * ha);
                            c[1] = screen_blend(c[1], 218.0 * ha);
                            c[2] = screen_blend(c[2], 255.0 * ha);
                        }
                    }
                    rgba[o] = c[0].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        CardRarity::Legendary => {
            // Clipped cathedral god-rays, radiant bloom, gold-leaf speckles/sheen
            let fx_scale = if is_fusion { 0.74f32 } else { 1.0f32 };
            let bloom_cx = wf * (0.76 + phase_x * 0.7);
            let bloom_cy = hf * (0.14 + phase_y * 0.6);
            let bloom_r = wf.max(hf) * 0.64;

            // 3 diagonal cathedral light shafts from upper-right to lower-left (matching View 4 SVG)
            let ray_shift = (seed_f32(print_seed, 61) - 0.5) * 28.0;
            let slope = -0.52 + (seed_f32(print_seed, 73) - 0.5) * 0.08;
            let rays: [(f32, f32, f32); 3] = [
                (320.0 + ray_shift, 44.0, 0.70),
                (424.0 + ray_shift * 0.8, 38.0, 0.68),
                (508.0 + ray_shift * 0.5, 32.0, 0.54),
            ];

            // Precompute deterministic gold-leaf motes & 4-point star glints
            let mut motes = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 14];
            for (mi, slot) in motes.iter_mut().enumerate() {
                let s0 = seed_f32(print_seed, 100 + mi as u64 * 3);
                let s1 = seed_f32(print_seed, 101 + mi as u64 * 3);
                let s2 = seed_f32(print_seed, 102 + mi as u64 * 3);
                // Bias motes into the illuminated upper-right -> lower-left cathedral corridor
                let my = 24.0 + s1 * (hf - 56.0);
                let corridor_cx = (wf * 0.80) + (my * slope) + (s0 - 0.5) * 240.0;
                let mx = corridor_cx.clamp(24.0, wf - 24.0);
                let mr = 1.9 + s2 * 1.9;
                let ma = (0.48 + (1.0 - my / hf) * 0.46) * fx_scale;
                *slot = (mx, my, mr, ma);
            }
            let stars: [(f32, f32, f32, f32); 3] = [
                (
                    (412.0 + ray_shift * 0.7).clamp(40.0, wf - 30.0),
                    48.0 + seed_f32(print_seed, 201) * 24.0,
                    11.5,
                    0.92 * fx_scale,
                ),
                (
                    (312.0 + ray_shift).clamp(40.0, wf - 30.0),
                    92.0 + seed_f32(print_seed, 202) * 32.0,
                    9.0,
                    0.82 * fx_scale,
                ),
                (
                    (458.0 + ray_shift * 0.4).clamp(40.0, wf - 30.0),
                    132.0 + seed_f32(print_seed, 203) * 36.0,
                    8.0,
                    0.76 * fx_scale,
                ),
            ];

            for py in 0..h {
                let fy = py as f32;
                let v = fy / hf;
                let ey = fy.min(hf - 1.0 - fy);
                for px in 0..w {
                    let fx = px as f32;
                    let ex = fx.min(wf - 1.0 - fx);
                    let edge_d = ex.min(ey);
                    let o = (py * w + px) * 4;
                    let base = [rgba[o] as f32, rgba[o + 1] as f32, rgba[o + 2] as f32];
                    let mut c = adjust_sat_contrast(base, 1.20, 1.11, 1.04);

                    // 1. Radiant upper-right golden bloom
                    let bd = (fx - bloom_cx).hypot(fy - bloom_cy) / bloom_r;
                    if bd < 1.0 {
                        let bt = (1.0 - bd).powf(1.75) * 0.64 * fx_scale;
                        c[0] = screen_blend(c[0], 255.0 * bt);
                        c[1] = screen_blend(c[1], (204.0 + 44.0 * (1.0 - bd)) * bt);
                        c[2] = screen_blend(c[2], (76.0 + 136.0 * (1.0 - bd)) * bt);
                    }

                    // 2. Clipped cathedral god-rays (smooth feathered diagonal shafts)
                    let mut ray_acc = 0.0f32;
                    let vert_fade = (1.0 - v * 0.88).clamp(0.0, 1.0).powf(1.18);
                    for &(x_top, half_w, strength) in &rays {
                        let center_x = x_top + fy * slope;
                        let width_at_y = half_w * (1.0 + v * 0.35);
                        let dist = (fx - center_x).abs() / width_at_y;
                        if dist < 1.35 {
                            let profile = (1.0 - (dist / 1.35)).powf(1.55);
                            ray_acc += profile * strength * vert_fade;
                        }
                    }
                    let ray_a = (ray_acc * 0.72 * fx_scale).clamp(0.0, 0.84);
                    if ray_a > 0.002 {
                        let r_g = 248.0 * (1.0 - v * 0.24) + 190.0 * (v * 0.24);
                        let r_b = 220.0 * (1.0 - v * 0.72) + 74.0 * (v * 0.72);
                        c[0] = screen_blend(c[0], 255.0 * ray_a);
                        c[1] = screen_blend(c[1], r_g * ray_a);
                        c[2] = screen_blend(c[2], r_b * ray_a);
                    }

                    // 3. Gold-leaf dust speckles
                    let mut glint = 0.0f32;
                    for &(mx, my, mr, ma) in &motes {
                        if (fx - mx).abs() <= mr + 1.5 && (fy - my).abs() <= mr + 1.5 {
                            let d = (fx - mx).hypot(fy - my);
                            if d < mr + 1.0 {
                                let g = (1.0 - d / (mr + 1.0)).powf(1.4) * ma;
                                glint = glint.max(g);
                            }
                        }
                    }
                    // 4. Crisp 4-point gold-leaf star glints
                    for &(sx, sy, sr, sa) in &stars {
                        let adx = (fx - sx).abs();
                        let ady = (fy - sy).abs();
                        if adx <= sr && ady <= sr {
                            // Astroid / 4-point diamond star profile
                            let arm_h = (1.0 - adx / sr).clamp(0.0, 1.0)
                                * (1.0 - ady / (sr * 0.24)).clamp(0.0, 1.0);
                            let arm_v = (1.0 - ady / sr).clamp(0.0, 1.0)
                                * (1.0 - adx / (sr * 0.24)).clamp(0.0, 1.0);
                            let core = (1.0 - (adx.hypot(ady)) / (sr * 0.34)).clamp(0.0, 1.0);
                            glint = glint.max(arm_h.max(arm_v).max(core) * sa);
                        }
                    }
                    if glint > 0.004 {
                        c[0] = screen_blend(c[0], 255.0 * glint);
                        c[1] = screen_blend(c[1], 243.0 * glint);
                        c[2] = screen_blend(c[2], 196.0 * glint);
                    }

                    // 5. Radiant gilded inset aperture rim (strictly inside portrait aperture!)
                    if edge_d < 28.0 {
                        let rt = (1.0 - edge_d / 28.0).powf(1.8);
                        let ra = rt * 0.72;
                        c[0] = screen_blend(c[0], 255.0 * ra);
                        c[1] = screen_blend(c[1], 172.0 * ra);
                        c[2] = screen_blend(c[2], 44.0 * ra);
                        if edge_d < 5.0 {
                            let hi_a = (1.0 - edge_d / 5.0) * 0.62;
                            c[0] = screen_blend(c[0], 255.0 * hi_a);
                            c[1] = screen_blend(c[1], 244.0 * hi_a);
                            c[2] = screen_blend(c[2], 200.0 * hi_a);
                        }
                    }

                    rgba[o] = c[0].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = c[2].round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Mood-board calibrated starter chain for any mono-color or dual-color fusion card
/// (aligned with `art/ART_DIRECTION.md`).
pub fn color_starter_chain(
    primary: &str,
    secondary: Option<&str>,
    seam_angle_deg: Option<f32>,
) -> ForgeChain {
    let mut chain = match primary {
        "solar" | "gold" => ForgeChain {
            subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 0.0, pitch: 0.0, scale: 1.0, pan_x: 0.0, pan_y: 0.0, twist: 0.0, thorns: 0.0, decay: 0.06, bypass: false },
            world: WorldNode { mode: WorldMode::Cathedral, horizon: 0.54, density: 0.82, backlight: 0.0, bypass: true },
            light: LightNode { lx: 0.50, ly: 0.68, crush: 0.22, rim: 0.90, emitter: EmitterMode::Off, emit_int: 0.0, bypass: false },
            distort: vec![DistortNode::Scatter { spread: 0.09, edge_bias: 0.90, burn: 0.14, bypass: false }],
            print: PrintNode { mode: PrintMode::Dither, pitch: 2.6, cut: 0.0, weight: 1.02, bypass: false },
            grade: GradeNode { ramp: "gilded_ash".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.28, bloom: 0.26, dust: 0.36, bypass: false },
        },
        "crimson" => ForgeChain {
            subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: -6.0, pitch: 2.0, scale: 1.06, pan_x: 0.0, pan_y: 0.04, twist: 0.0, thorns: 0.14, decay: 0.16, bypass: false },
            world: WorldNode { mode: WorldMode::Vortex, horizon: 0.50, density: 0.88, backlight: 0.70, bypass: false },
            light: LightNode { lx: 0.68, ly: 0.60, crush: 0.44, rim: 1.25, emitter: EmitterMode::Blade, emit_int: 0.72, bypass: false },
            distort: vec![DistortNode::ScanTear { bands: 4.0, shear: 0.42, jagged: 0.52, bypass: false }],
            print: PrintNode { mode: PrintMode::Halftone, pitch: 2.1, cut: 0.05, weight: 1.14, bypass: false },
            grade: GradeNode { ramp: "blood_wire".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.18, bloom: 0.38, dust: 0.24, bypass: false },
        },
        "cobalt" => ForgeChain {
            subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 0.0, pitch: 0.0, scale: 1.02, pan_x: 0.0, pan_y: 0.02, twist: 0.0, thorns: 0.0, decay: 0.08, bypass: false },
            world: WorldNode { mode: WorldMode::Cathedral, horizon: 0.50, density: 0.72, backlight: 0.62, bypass: false },
            light: LightNode { lx: 0.50, ly: 0.76, crush: 0.42, rim: 1.28, emitter: EmitterMode::Off, emit_int: 0.0, bypass: false },
            distort: vec![DistortNode::EchoCascade { count: 2.0, drift: 0.32, angle: 18.0, scale_step: 0.08, heat: 0.55, bypass: false }],
            print: PrintNode { mode: PrintMode::Contour, pitch: 2.2, cut: 0.06, weight: 1.15, bypass: false },
            grade: GradeNode { ramp: "cobalt_optic".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.14, bloom: 0.30, dust: 0.20, bypass: false },
        },
        "emerald" => ForgeChain {
            subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 6.0, pitch: 2.0, scale: 1.04, pan_x: -0.02, pan_y: 0.04, twist: 0.0, thorns: 0.24, decay: 0.22, bypass: false },
            world: WorldNode { mode: WorldMode::PhosphorDrift, horizon: 0.56, density: 0.96, backlight: 0.84, bypass: false },
            light: LightNode { lx: 0.66, ly: 0.62, crush: 0.40, rim: 1.22, emitter: EmitterMode::Off, emit_int: 0.0, bypass: false },
            distort: vec![DistortNode::Scatter { spread: 0.10, edge_bias: 0.88, burn: 0.20, bypass: false }],
            print: PrintNode { mode: PrintMode::Filaments, pitch: 1.8, cut: 0.06, weight: 1.12, bypass: false },
            grade: GradeNode { ramp: "phosphor".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.08, bloom: 0.30, dust: 0.34, bypass: false },
        },
        _ => ForgeChain {
            subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 10.0, pitch: 4.0, scale: 1.02, pan_x: -0.05, pan_y: 0.04, twist: 0.0, thorns: 0.0, decay: 0.20, bypass: false },
            world: WorldNode { mode: WorldMode::EclipseSea, horizon: 0.50, density: 0.96, backlight: 0.78, bypass: false },
            light: LightNode { lx: 0.60, ly: 0.62, crush: 0.44, rim: 1.05, emitter: EmitterMode::Eyes, emit_int: 1.05, bypass: false },
            distort: vec![DistortNode::Scatter { spread: 0.11, edge_bias: 0.92, burn: 0.30, bypass: false }],
            print: PrintNode { mode: PrintMode::Stipple, pitch: 1.4, cut: 0.04, weight: 1.08, bypass: false },
            grade: GradeNode { ramp: "abyssal_zine".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.14, bloom: 0.36, dust: 0.32, bypass: false },
        },
    };
    if let Some(sec) = secondary.filter(|s| !s.is_empty() && *s != primary) {
        chain.grade.secondary_ramp = Some(color_default_ramp(sec).to_string());
        chain.grade.seam_angle_deg = Some(seam_angle_deg.unwrap_or(0.0));
    }
    chain
}

/// 5 color-grammar starter patches (Gold, Crimson, Cobalt, Emerald, Violet) + 1-Bit Zine.
pub fn color_starter_patches() -> Vec<ForgePatch> {
    let mut zine = color_starter_chain("violet", None, None);
    zine.world.mode = WorldMode::Void;
    zine.world.backlight = 0.0;
    zine.distort.clear();
    zine.print = PrintNode { mode: PrintMode::Dither, pitch: 1.6, cut: 0.06, weight: 1.10, bypass: false };
    zine.grade = GradeNode { ramp: "bone_mono".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.0, bloom: 0.14, dust: 0.38, bypass: false };
    vec![
        ForgePatch { id: "solar_relic".into(), name: "Solar Relic".into(), chain: color_starter_chain("solar", None, None) },
        ForgePatch { id: "crimson_zine".into(), name: "Crimson Cut".into(), chain: color_starter_chain("crimson", None, None) },
        ForgePatch { id: "cobalt_optic".into(), name: "Cobalt Optic".into(), chain: color_starter_chain("cobalt", None, None) },
        ForgePatch { id: "emerald_blight".into(), name: "Emerald Wild".into(), chain: color_starter_chain("emerald", None, None) },
        ForgePatch { id: "violet_abyss".into(), name: "Violet Abyss".into(), chain: color_starter_chain("violet", None, None) },
        ForgePatch { id: "mono_dither".into(), name: "1-Bit Dither".into(), chain: zine },
    ]
}

/// All 6 reference-calibrated Reaper patches proving the 5-Core + 4-Distort range.
pub fn reaper_patches() -> Vec<ForgePatch> {
    vec![
        ForgePatch {
            id: "abyssal_zine".into(),
            name: "Abyssal Zine".into(),
            chain: ForgeChain {
                subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 10.0, pitch: 4.0, scale: 1.02, pan_x: -0.05, pan_y: 0.04, twist: 0.0, thorns: 0.0, decay: 0.20, bypass: false },
                world: WorldNode { mode: WorldMode::EclipseSea, horizon: 0.50, density: 0.96, backlight: 0.78, bypass: false },
                light: LightNode { lx: 0.60, ly: 0.62, crush: 0.44, rim: 1.05, emitter: EmitterMode::Eyes, emit_int: 1.05, bypass: false },
                distort: vec![DistortNode::Scatter { spread: 0.11, edge_bias: 0.92, burn: 0.30, bypass: false }],
                print: PrintNode { mode: PrintMode::Stipple, pitch: 1.4, cut: 0.04, weight: 1.08, bypass: false },
                grade: GradeNode { ramp: "abyssal_zine".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.14, bloom: 0.36, dust: 0.32, bypass: false },
            },
        },
        ForgePatch {
            id: "void_halftone".into(),
            name: "Void Halftone".into(),
            chain: ForgeChain {
                subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 14.0, pitch: 6.0, scale: 1.12, pan_x: -0.02, pan_y: 0.06, twist: 0.0, thorns: 0.0, decay: 0.08, bypass: false },
                world: WorldNode { mode: WorldMode::Void, horizon: 0.5, density: 0.65, backlight: 0.0, bypass: false },
                light: LightNode { lx: 0.28, ly: 0.76, crush: 0.56, rim: 1.25, emitter: EmitterMode::Eyes, emit_int: 0.75, bypass: false },
                distort: vec![],
                print: PrintNode { mode: PrintMode::Halftone, pitch: 2.3, cut: 0.04, weight: 1.16, bypass: false },
                grade: GradeNode { ramp: "bone_mono".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.0, bloom: 0.18, dust: 0.42, bypass: false },
            },
        },
        ForgePatch {
            id: "crimson_tear".into(),
            name: "Crimson Tear".into(),
            chain: ForgeChain {
                subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: -4.0, pitch: 2.0, scale: 1.12, pan_x: 0.0, pan_y: 0.06, twist: 0.12, thorns: 0.0, decay: 0.18, bypass: false },
                world: WorldNode { mode: WorldMode::Void, horizon: 0.5, density: 0.2, backlight: 0.0, bypass: false },
                light: LightNode { lx: 0.42, ly: 0.52, crush: 0.28, rim: 0.95, emitter: EmitterMode::Off, emit_int: 0.0, bypass: false },
                distort: vec![
                    DistortNode::FieldWarp { mode: WarpMode::Curl, amount: 0.16, scale: 1.05, bypass: false },
                    DistortNode::ScanTear { bands: 4.0, shear: 0.62, jagged: 0.58, bypass: false },
                ],
                print: PrintNode { mode: PrintMode::Contour, pitch: 2.3, cut: 0.06, weight: 1.18, bypass: false },
                grade: GradeNode { ramp: "blood_wire".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.16, bloom: 0.42, dust: 0.18, bypass: false },
            },
        },
        ForgePatch {
            id: "eclipse_cascade".into(),
            name: "Eclipse Cascade".into(),
            chain: ForgeChain {
                subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 12.0, pitch: -2.0, scale: 0.90, pan_x: -0.06, pan_y: 0.02, twist: 0.0, thorns: 0.22, decay: 0.25, bypass: false },
                world: WorldNode { mode: WorldMode::Cathedral, horizon: 0.54, density: 0.92, backlight: 0.72, bypass: false },
                light: LightNode { lx: 0.24, ly: 0.78, crush: 0.46, rim: 1.15, emitter: EmitterMode::Godray, emit_int: 0.92, bypass: false },
                distort: vec![
                    DistortNode::EchoCascade { count: 4.0, drift: 0.56, angle: 42.0, scale_step: 0.22, heat: 0.95, bypass: false },
                    DistortNode::Scatter { spread: 0.20, edge_bias: 0.85, burn: 0.42, bypass: false },
                ],
                print: PrintNode { mode: PrintMode::Mezzotint, pitch: 2.6, cut: 0.02, weight: 1.05, bypass: false },
                grade: GradeNode { ramp: "eclipse_burn".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.44, bloom: 0.48, dust: 0.48, bypass: false },
            },
        },
        ForgePatch {
            id: "blood_filaments".into(),
            name: "Blood Filaments".into(),
            chain: ForgeChain {
                subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 16.0, pitch: 4.0, scale: 1.18, pan_x: 0.02, pan_y: 0.10, twist: -0.05, thorns: 0.0, decay: 0.28, bypass: false },
                world: WorldNode { mode: WorldMode::Void, horizon: 0.5, density: 0.0, backlight: 0.0, bypass: false },
                light: LightNode { lx: 0.56, ly: 0.50, crush: 0.30, rim: 1.15, emitter: EmitterMode::Eyes, emit_int: 0.70, bypass: false },
                distort: vec![],
                print: PrintNode { mode: PrintMode::Filaments, pitch: 1.8, cut: 0.08, weight: 1.15, bypass: false },
                grade: GradeNode { ramp: "blood_wire".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.08, bloom: 0.36, dust: 0.15, bypass: false },
            },
        },
        ForgePatch {
            id: "phosphor_thorn".into(),
            name: "Phosphor Thorn".into(),
            chain: ForgeChain {
                subject: SubjectNode { mesh_path: None, plate_path: None, scene_plate: false, yaw: 4.0, pitch: 0.0, scale: 0.94, pan_x: -0.04, pan_y: 0.04, twist: 0.0, thorns: 1.0, decay: 0.32, bypass: false },
                world: WorldNode { mode: WorldMode::PhosphorDrift, horizon: 0.58, density: 1.05, backlight: 0.92, bypass: false },
                light: LightNode { lx: 0.72, ly: 0.56, crush: 0.44, rim: 1.35, emitter: EmitterMode::Blade, emit_int: 0.80, bypass: false },
                distort: vec![DistortNode::Scatter { spread: 0.12, edge_bias: 0.92, burn: 0.22, bypass: false }],
                print: PrintNode { mode: PrintMode::Stipple, pitch: 1.5, cut: 0.05, weight: 1.12, bypass: false },
                grade: GradeNode { ramp: "phosphor".into(), secondary_ramp: None, seam_angle_deg: None, split: 0.0, bloom: 0.26, dust: 0.42, bypass: false },
            },
        },
    ]
}

/// Apply real 2.5D/3D diorama parallax + dynamic Lamp Orb sweep for card hover/inspect tilt.
/// Quantized cleanly so resting cards hit the cached 3D SurfaceBuf at ~1ms.
pub fn apply_card_tilt(base: &ForgeChain, tilt: [f32; 2]) -> ForgeChain {
    apply_card_tilt_gains(base, tilt, (8.0, 5.5), (11.0, 7.5), (12.0, 8.5), (0.22, 0.16))
}

/// Close-up inspect tilt profile (used by the interactive Web Codex inspect view):
/// deeper shadow-box POM parallax (~13px across foreground/background within the cliff-aware
/// 0.04 UV clamp) and wider Lamp Orb sweep so sculpted depth reads unmistakably up close.
pub fn apply_card_tilt_inspect(base: &ForgeChain, tilt: [f32; 2]) -> ForgeChain {
    apply_card_tilt_gains(base, tilt, (19.0, 14.0), (20.0, 14.0), (24.0, 18.0), (0.36, 0.26))
}

fn apply_card_tilt_gains(
    base: &ForgeChain,
    tilt: [f32; 2],
    scene_gains: (f32, f32),
    relief_gains: (f32, f32),
    clamps: (f32, f32),
    light_gains: (f32, f32),
) -> ForgeChain {
    let mut chain = base.clone();
    let (yaw_gain, pitch_gain) = if base.subject.scene_plate {
        scene_gains
    } else {
        relief_gains
    };
    let ty = (tilt[0] * yaw_gain).clamp(-clamps.0, clamps.0);
    // Negative vertical pitch matches Bevy's `-tilt.y * max_angle`: tilting the top away
    // shifts recessed background DOWN (+v) and foreground UP (-v).
    let tp = (-tilt[1] * pitch_gain).clamp(-clamps.1, clamps.1);
    if ty.abs() > 0.12 || tp.abs() > 0.12 {
        chain.subject.yaw += (ty * 4.0).round() * 0.25;
        chain.subject.pitch += (tp * 4.0).round() * 0.25;
        chain.light.lx = (chain.light.lx + tilt[0] * light_gains.0).clamp(-1.05, 1.05);
        chain.light.ly = (chain.light.ly - tilt[1] * light_gains.1).clamp(-1.05, 1.05);
    }
    chain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_reaper_patches_render_distinct_and_deterministic() {
        let mut session = ForgeSession::default();
        let patches = reaper_patches();
        assert_eq!(patches.len(), 6);
        let mut checksums = Vec::new();
        for p in &patches {
            let (rgba, stats) = session.render_rgba(&p.chain, 0.0);
            assert_eq!(rgba.len(), FORGE_W * FORGE_H * 4);
            assert!(stats.tri_count > 10_000, "reaper mesh should have high detail");
            let lit_pixels = rgba.chunks_exact(4).filter(|px| px[0] > 20 || px[1] > 20 || px[2] > 20).count();
            assert!(lit_pixels > 4_000, "patch {} rendered too dark ({} lit px)", p.id, lit_pixels);
            let sum: u64 = rgba.iter().enumerate().map(|(i, &b)| (b as u64).wrapping_mul((i as u64 & 255) + 1)).sum();
            checksums.push((p.id.clone(), sum));

            // Re-rendering with only Light/Print change must hit BOTH 3D and World caches!
            let mut tweaked = p.chain.clone();
            tweaked.light.crush = (tweaked.light.crush + 0.05).min(0.8);
            let (_, stats2) = session.render_rgba(&tweaked, 0.0);
            assert!(!stats2.rebuilt_3d, "2.5D light tweak must reuse cached 3D SurfaceBuf");
            assert!(!stats2.rebuilt_world, "2.5D light tweak must reuse cached WorldBuf");

            // Exact determinism check on original chain
            let (rgba_again, _) = session.render_rgba(&p.chain, 0.0);
            let sum_again: u64 = rgba_again.iter().enumerate().map(|(i, &b)| (b as u64).wrapping_mul((i as u64 & 255) + 1)).sum();
            assert_eq!(sum, sum_again, "patch {} must be bit-deterministic", p.id);
        }
        // All 6 patches produce distinct images
        for i in 0..checksums.len() {
            for j in (i + 1)..checksums.len() {
                assert_ne!(checksums[i].1, checksums[j].1, "{} and {} collided", checksums[i].0, checksums[j].0);
            }
        }
    }

    #[test]
    fn json_roundtrip_and_ui_tokens_css_export() {
        let patches = reaper_patches();
        let json = serde_json::to_string(&patches).unwrap();
        let parsed: Vec<ForgePatch> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), patches.len());

        let tokens = UiTokens::load_default();
        assert_eq!(tokens.ramps.len(), 8);
        let css = tokens.to_css_vars(Some("abyssal_zine"));
        assert!(css.contains("--arena-accent: #9a5cff;"));
        assert!(css.contains("--arena-brass: #b89860;"));
    }

    #[test]
    fn relief_plate_dither_and_dual_fusion_ramp_render_cleanly() {
        // Synthesize a 64x64 dome relief plate PNG (normal + depth + mask/AO)
        let (pw, ph) = (64usize, 64usize);
        let mut rgba = vec![0u8; pw * ph * 4];
        for y in 0..ph {
            for x in 0..pw {
                let dx = (x as f32 + 0.5) / pw as f32 * 2.0 - 1.0;
                let dy = (y as f32 + 0.5) / ph as f32 * 2.0 - 1.0;
                let r2 = dx * dx + dy * dy;
                if r2 < 0.75 {
                    let z = (0.75 - r2).sqrt() / 0.75f32.sqrt();
                    let o = (y * pw + x) * 4;
                    rgba[o] = ((dx * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                    rgba[o + 1] = ((dy * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                    rgba[o + 2] = (z * 255.0).clamp(0.0, 255.0) as u8;
                    rgba[o + 3] = 255;
                }
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, pw as u32, ph as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&rgba).unwrap();
        }
        let plate = ForgeReliefPlate::from_png_bytes(&png_bytes).expect("decode synthetic plate PNG");
        let mut session = ForgeSession::default();
        session.set_relief_plate(plate);
        assert!(session.has_relief_plate());

        // Test PrintMode::Dither + dual-color FusionSeam grading
        let mut chain = color_starter_chain("gold", Some("cobalt"), Some(28.0));
        chain.print.mode = PrintMode::Dither;
        let (out, stats) = session.render_rgba(&chain, 0.0);
        assert!(stats.rebuilt_3d);
        let lit = out.chunks_exact(4).filter(|p| p[0] > 24 || p[1] > 24 || p[2] > 24).count();
        assert!(lit > 3_000, "relief plate + dither + dual ramp rendered too dark ({lit})");
        let sum1: u64 = out.iter().map(|&b| b as u64).sum();

        // Moving Lamp Orb must relight the relief plate without rebuilding SurfaceBuf!
        chain.light.lx = 0.18;
        let (out2, stats2) = session.render_rgba(&chain, 0.0);
        assert!(!stats2.rebuilt_3d, "lamp move should hit cached relief SurfaceBuf");
        let sum2: u64 = out2.iter().map(|&b| b as u64).sum();
        assert_ne!(sum1, sum2, "lamp move should visibly relight relief plate");

        // All 6 color starter patches render cleanly
        let starters = color_starter_patches();
        assert_eq!(starters.len(), 6);
        session.clear_custom_mesh();
        for p in &starters {
            let (buf, _) = session.render_rgba(&p.chain, 0.0);
            let lit_p = buf.chunks_exact(4).filter(|px| px[0] > 18 || px[1] > 18 || px[2] > 18).count();
            assert!(lit_p > 2_000, "starter {} rendered too dark", p.id);
        }
    }

    #[test]
    fn glb_loader_parses_normalizes_and_renders() {
        // Minimal valid GLB 2.0 containing a 4-vertex tetrahedron (4 triangles)
        let verts: [[f32; 3]; 4] = [
            [0.0, 2.0, 0.0],
            [-1.5, -1.0, 1.5],
            [1.5, -1.0, 1.5],
            [0.0, -1.0, -1.8],
        ];
        let inds: [u16; 12] = [0, 1, 2, 0, 2, 3, 0, 3, 1, 1, 3, 2];
        let mut bin = Vec::new();
        for v in &verts {
            for &c in v { bin.extend_from_slice(&c.to_le_bytes()); }
        }
        let ind_off = bin.len();
        for &i in &inds { bin.extend_from_slice(&i.to_le_bytes()); }
        while bin.len() % 4 != 0 { bin.push(0); }

        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":48}},{{"buffer":0,"byteOffset":{},"byteLength":24}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":12,"type":"SCALAR"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}]}}"#,
            bin.len(),
            ind_off
        );
        let mut jb = json.into_bytes();
        while jb.len() % 4 != 0 { jb.push(b' '); }

        let total_len = (12 + 8 + jb.len() + 8 + bin.len()) as u32;
        let mut glb = Vec::with_capacity(total_len as usize);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&total_len.to_le_bytes());
        glb.extend_from_slice(&(jb.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(&jb);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"BIN\0");
        glb.extend_from_slice(&bin);

        let mesh = ForgeMesh::from_glb_bytes(&glb).expect("parse synthetic GLB");
        assert_eq!(mesh.tri_count(), 4);
        assert_eq!(mesh.pos.len(), 4);
        assert_eq!(mesh.nrm.len(), 4);
        for p in &mesh.pos {
            assert!(p[0].abs() <= 0.90 && p[1].abs() <= 0.90 && p[2].abs() <= 0.90);
        }

        let mut session = ForgeSession::default();
        session.set_custom_mesh(mesh);
        let patch = reaper_patches().into_iter().next().unwrap();
        let (rgba, stats) = session.render_rgba(&patch.chain, 0.0);
        assert_eq!(stats.tri_count, 4);
        assert!(rgba.chunks_exact(4).any(|px| px[0] > 30 || px[1] > 30 || px[2] > 30));
    }

    #[test]
    fn interactive_edit_timings_are_fast() {
        let mut session = ForgeSession::default();
        let base = reaper_patches().into_iter().next().unwrap().chain;
        let _ = session.render_rgba(&base, 0.0);

        let mut light_edit = base.clone();
        light_edit.light.crush = 0.52;
        let t0 = std::time::Instant::now();
        let (_, s_light) = session.render_rgba(&light_edit, 0.0);
        let light_ms = t0.elapsed().as_secs_f32() * 1000.0;
        assert!(!s_light.rebuilt_3d && !s_light.rebuilt_world);

        let mut orbit_edit = light_edit.clone();
        orbit_edit.subject.yaw = 18.0;
        let t1 = std::time::Instant::now();
        let (_, s_orbit) = session.render_rgba(&orbit_edit, 0.0);
        let orbit_ms = t1.elapsed().as_secs_f32() * 1000.0;
        assert!(s_orbit.rebuilt_3d && !s_orbit.rebuilt_world);

        let mut world_edit = orbit_edit.clone();
        world_edit.world.horizon = 0.62;
        let t2 = std::time::Instant::now();
        let (_, s_world) = session.render_rgba(&world_edit, 0.0);
        let world_ms = t2.elapsed().as_secs_f32() * 1000.0;
        assert!(!s_world.rebuilt_3d && s_world.rebuilt_world);

        eprintln!("forge_timings: light_25d={light_ms:.2}ms orbit_3d={orbit_ms:.2}ms world_edit={world_ms:.2}ms");
    }

    #[test]
    fn full_scene_plate_grainy_dither_and_aura_composite_work() {
        // Synthesize a 64x48 full-scene 2.5D plate (R=lum, G=nx, B=ny, A=depth)
        let (pw, ph) = (64usize, 48usize);
        let mut rgba = vec![0u8; pw * ph * 4];
        for y in 0..ph {
            for x in 0..pw {
                let nx = x as f32 / pw as f32;
                let ny = y as f32 / ph as f32;
                let lum = ((1.0 - ny * 0.7) * 0.65 + (nx * std::f32::consts::PI).sin().abs() * 0.30).clamp(0.0, 1.0);
                let o = (y * pw + x) * 4;
                rgba[o] = (lum * 255.0) as u8;
                rgba[o + 1] = 140;
                rgba[o + 2] = 120;
                rgba[o + 3] = ((0.2 + 0.7 * ny) * 255.0) as u8;
            }
        }
        let plate = ForgeReliefPlate::from_rgba(pw, ph, &rgba).expect("scene plate from rgba");
        let mut session = ForgeSession::default();
        session.set_relief_plate(plate);
        let mut chain = color_starter_chain("gold", None, None);
        chain.subject.scene_plate = true;
        chain.print.mode = PrintMode::Dither;
        chain.print.pitch = 2.6;

        let (out1, stats1) = session.render_rgba(&chain, 0.0);
        assert!(stats1.rebuilt_3d);
        let lit = out1.chunks_exact(4).filter(|p| p[0] > 30 || p[1] > 20).count();
        assert!(lit > 40_000, "full-scene plate should cover portrait cleanly ({lit})");
        let sum1: u64 = out1.iter().map(|&b| b as u64).sum();

        // Tilt parallax updates scene surface cleanly without black edge tears
        chain.subject.yaw = 14.0;
        let (out2, stats2) = session.render_rgba(&chain, 0.0);
        assert!(stats2.rebuilt_3d);
        let sum2: u64 = out2.iter().map(|&b| b as u64).sum();
        assert_ne!(sum1, sum2, "tilt parallax should shift 2.5D scene layers");
    }

    #[test]
    fn scene_plate_lighting_is_smooth_and_cliff_pom_never_smears_rim() {
        // Synthetic high-contrast scene plate: dark background (lum=40, depth=10) behind a
        // foreground slab (depth=235) with a bright specular rim (lum=245) along its right edge.
        let (pw, ph) = (128usize, 96usize);
        let mut rgba = vec![0u8; pw * ph * 4];
        for y in 0..ph {
            for x in 0..pw {
                let o = (y * pw + x) * 4;
                if (32..=64).contains(&x) && (16..=80).contains(&y) {
                    rgba[o] = if x >= 62 { 245 } else { 30 };
                    rgba[o + 1] = 128;
                    rgba[o + 2] = 128;
                    rgba[o + 3] = 235;
                } else {
                    rgba[o] = 40;
                    rgba[o + 1] = 128;
                    rgba[o + 2] = 128;
                    rgba[o + 3] = 10;
                }
            }
        }
        let plate = ForgeReliefPlate::from_rgba(pw, ph, &rgba).expect("synthetic cliff plate");
        let mut session = ForgeSession::default();
        session.set_relief_plate(plate);

        let mut chain = color_starter_chain("gold", None, None);
        chain.subject.scene_plate = true;
        chain.distort.clear();
        chain.print.bypass = true;
        chain.grade.bypass = true;

        // 1) Sweep lamp across the former r^2 = 0.85 cliff: flat plate luminance must stay steady!
        let mut means = Vec::new();
        for &(lx, ly, yaw) in &[
            (0.40f32, 0.65f32, -8.0f32),
            (0.55, 0.72, 0.0),
            (0.75, 0.78, 8.0),
            (0.90, 0.85, 8.0),
        ] {
            chain.light.lx = lx;
            chain.light.ly = ly;
            chain.subject.yaw = yaw;
            let (out, _) = session.render_rgba(&chain, 0.0);
            let mean: f32 = out.chunks_exact(4).map(|p| p[0] as f32).sum::<f32>()
                / (FORGE_W * FORGE_H) as f32;
            means.push(mean);
        }
        let spread = means.iter().cloned().fold(f32::NEG_INFINITY, f32::max)
            - means.iter().cloned().fold(f32::INFINITY, f32::min);
        assert!(
            spread < 4.0,
            "scene plate global brightness should never jump across cursor/lamp sweep: {means:?}"
        );

        // 2) Tilt left (-9.5 deg): disocclusion strip to the right of the slab must NOT smear the
        // 245-luminance armor rim across the background!
        chain.subject.yaw = -9.5;
        let _ = session.render_rgba(&chain, 0.0);
        // Count pixels with very high tone_lum (> 0.75) along center row; rim is ~3px wide, so <= 14px.
        let mid_row = FORGE_H / 2;
        let bright_px = (0..FORGE_W)
            .filter(|&x| session.tone_lum[mid_row * FORGE_W + x] > 0.75)
            .count();
        assert!(
            bright_px <= 14,
            "disocclusion cliff smeared bright rim across {bright_px}px on mid row"
        );
    }
}

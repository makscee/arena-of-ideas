//! High-resolution (`594×834`, 3× of `198×278` design px) CPU-baked card face textures
//! cached by `(Card, active)` plus cached 2.5D portrait depth textures and card back.
//!
//! Renders:
//! - Compact labeled `V` badge top-left (`V2`, `V12`, cleanly expanded row for `>= 1000`)
//! - Blackletter primary card title (`UnifrakturCook-Bold`)
//! - Pre-rolled cardinal direction arrow top-right (`↑ → ↓ ←`)
//! - Engraved portrait (`assets/chains/<Id>.png`) inside the parallax window
//! - Metallic family frame (`assets/chains/Frame<Family>.png`) with rounded alpha cutout
//! - Tier medallion (`I`..`IV`) on the horizontal divider
//! - Styled resolved rule text (Value-scaled outputs bright vs fixed costs muted silver)
//! - Crisp donor nameplate pill (`+ <Donor>`) in donor's faction accent on fused cards

use super::{
    depth::{build_relief_rgba, flat_relief_image, relief_image},
    face::{RuleTone, bright_ink, rule_styled, tone_color},
    *,
};
use ab_glyph::{Font as AbFont, FontRef, PxScale, ScaleFont};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::path::{Path, PathBuf};

/// Logical card dimensions in 1920×1080 design pixels.
pub const CARD_DESIGN_W: f32 = 198.0;
pub const CARD_DESIGN_H: f32 = 278.0;

/// Bake multiplier: `3×` design pixels → `594×834` crisp textures for 1600×900, Retina 2×, and Zoom.
pub const TEX_SCALE: f32 = 3.0;
pub const TEX_W: usize = 594;
pub const TEX_H: usize = 834;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CardTexKey {
    pub id: Id,
    pub donor: Option<Id>,
    pub value: u32,
    pub dir: u8,
    pub active: bool,
}

impl CardTexKey {
    pub fn new(card: Card, active: bool) -> Self {
        Self {
            id: card.id,
            donor: card.donor,
            value: card.value,
            dir: card.dir as u8,
            active,
        }
    }
}

struct DecodedRgba {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

struct FontBytes {
    title: Vec<u8>,
    value: Vec<u8>,
    rule: Vec<u8>,
    serif: Vec<u8>,
    symbols: Vec<u8>,
}

struct Fonts<'a> {
    title: FontRef<'a>,
    value: FontRef<'a>,
    rule: FontRef<'a>,
    serif: FontRef<'a>,
    symbols: FontRef<'a>,
}

impl FontBytes {
    fn as_refs(&self) -> Fonts<'_> {
        Fonts {
            title: FontRef::try_from_slice(&self.title).expect("UnifrakturCook-Bold"),
            value: FontRef::try_from_slice(&self.value).expect("Jersey10-Regular"),
            rule: FontRef::try_from_slice(&self.rule).expect("BarlowSemiCondensed-Medium"),
            serif: FontRef::try_from_slice(&self.serif).expect("PTSerif-Bold"),
            symbols: FontRef::try_from_slice(&self.symbols).expect("DejaVuSans-Bold"),
        }
    }
}

/// CPU baking engine & GPU handle cache for 3D card faces, depth maps, and card back.
#[derive(Resource)]
pub struct CardTexCache {
    fonts: FontBytes,
    frames: HashMap<&'static str, DecodedRgba>,
    portraits: HashMap<Id, DecodedRgba>,
    faces: HashMap<CardTexKey, Handle<Image>>,
    depths: HashMap<Id, Handle<Image>>,
    pub card_back: Handle<Image>,
    pub flat_depth: Handle<Image>,
}

fn assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("chains/FrameCobalt.png").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn decode_png_rgba(path: &Path) -> DecodedRgba {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .unwrap_or_else(|e| panic!("png header {}: {e}", path.display()));
    let mut buf = vec![0u8; reader.output_buffer_size().expect("png buffer size")];
    let info = reader
        .next_frame(&mut buf)
        .unwrap_or_else(|e| panic!("png frame {}: {e}", path.display()));
    let w = info.width as usize;
    let h = info.height as usize;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(w * h * 4);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => panic!("unsupported png color type {other:?} in {}", path.display()),
    };
    DecodedRgba { w, h, rgba }
}

fn make_srgb_image(rgba: Vec<u8>, w: u32, h: u32) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// Portrait UV window `(u_min, v_min, u_max, v_max)` for live 2.5D POM in `card_surface.wgsl`.
pub fn portrait_uv_rect(card: Card) -> Vec4 {
    let header = if card.value >= 1_000 { 66.0 } else { 42.0 };
    Vec4::new(
        5.0 / CARD_DESIGN_W,
        header / CARD_DESIGN_H,
        193.0 / CARD_DESIGN_W,
        156.0 / CARD_DESIGN_H,
    )
}

impl CardTexCache {
    pub fn load(images: &mut Assets<Image>) -> Self {
        let root = assets_root();
        let fonts = FontBytes {
            title: std::fs::read(root.join("fonts/UnifrakturCook-Bold.ttf"))
                .expect("UnifrakturCook-Bold.ttf"),
            value: std::fs::read(root.join("chains/Jersey10-Regular.ttf"))
                .expect("Jersey10-Regular.ttf"),
            rule: std::fs::read(root.join("chains/BarlowSemiCondensed-Medium.ttf"))
                .expect("BarlowSemiCondensed-Medium.ttf"),
            serif: std::fs::read(root.join("fonts/PTSerif-Bold.ttf")).expect("PTSerif-Bold.ttf"),
            symbols: std::fs::read(root.join("fonts/DejaVuSans-Bold.ttf"))
                .expect("DejaVuSans-Bold.ttf"),
        };
        let frames: HashMap<&'static str, DecodedRgba> =
            ["Cobalt", "Crimson", "Emerald", "Solar", "Violet"]
                .into_iter()
                .map(|name| {
                    let path = root.join(format!("chains/Frame{name}.png"));
                    (name, decode_png_rgba(&path))
                })
                .collect();
        let portraits: HashMap<Id, DecodedRgba> = roster()
            .iter()
            .map(|def| {
                let path = root.join(format!("chains/{:?}.png", def.id));
                (def.id, decode_png_rgba(&path))
            })
            .collect();

        let back_rgba = render_card_back_rgba(&frames["Solar"]);
        let card_back = images.add(make_srgb_image(back_rgba, TEX_W as u32, TEX_H as u32));
        let flat_depth = images.add(flat_relief_image());

        Self {
            fonts,
            frames,
            portraits,
            faces: HashMap::new(),
            depths: HashMap::new(),
            card_back,
            flat_depth,
        }
    }

    /// Returns (and caches) the high-res `594×834` face texture for `(card, active)`.
    pub fn face_handle(
        &mut self,
        card: Card,
        active: bool,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        let key = CardTexKey::new(card, active);
        if let Some(handle) = self.faces.get(&key) {
            return handle.clone();
        }
        let rgba = self.render_face_rgba(card, active);
        let handle = images.add(make_srgb_image(rgba, TEX_W as u32, TEX_H as u32));
        self.faces.insert(key, handle.clone());
        handle
    }

    /// Returns (and caches) the 2.5D relief + normal map handle for `id`'s portrait engraving.
    pub fn depth_handle(&mut self, id: Id, images: &mut Assets<Image>) -> Handle<Image> {
        if let Some(handle) = self.depths.get(&id) {
            return handle.clone();
        }
        let portrait = &self.portraits[&id];
        let relief = build_relief_rgba(&portrait.rgba, portrait.w, portrait.h);
        let handle = images.add(relief_image(relief, portrait.w as u32, portrait.h as u32));
        self.depths.insert(id, handle.clone());
        handle
    }

    /// Pure CPU rasterization of a `594×834` RGBA8 sRGB card face (also testable headless).
    pub fn render_face_rgba(&self, card: Card, active: bool) -> Vec<u8> {
        let fonts = self.fonts.as_refs();
        let portrait = &self.portraits[&card.id];
        let frame = &self.frames[card.id.def().family];
        render_face_buffer(card, active, portrait, frame, &fonts)
    }

    #[cfg(test)]
    pub fn load_for_test() -> Self {
        let mut images = Assets::<Image>::default();
        Self::load(&mut images)
    }
}

// ---------------------------------------------------------------------------
// Core 594×834 Face Rasterizer
// ---------------------------------------------------------------------------

struct Canvas {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

fn rgb(hex: u32) -> [u8; 3] {
    [((hex >> 16) & 0xff) as u8, ((hex >> 8) & 0xff) as u8, (hex & 0xff) as u8]
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            rgba: vec![0u8; w * h * 4],
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, col: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.001 {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 4;
        let a = alpha.clamp(0.0, 1.0);
        let dst_a = self.rgba[idx + 3] as f32 / 255.0;
        let out_a = a + dst_a * (1.0 - a);
        if out_a <= 0.001 {
            return;
        }
        for (c, &src_byte) in col.iter().enumerate() {
            let src = src_byte as f32;
            let dst = self.rgba[idx + c] as f32;
            let v = (src * a + dst * dst_a * (1.0 - a)) / out_a;
            self.rgba[idx + c] = v.round().clamp(0.0, 255.0) as u8;
        }
        self.rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    fn fill_rect_d(&mut self, x: f32, y: f32, w: f32, h: f32, hex: u32, alpha: f32) {
        let col = rgb(hex);
        let x0 = (x * TEX_SCALE).floor().max(0.0) as i32;
        let y0 = (y * TEX_SCALE).floor().max(0.0) as i32;
        let x1 = ((x + w) * TEX_SCALE).ceil().min(self.w as f32) as i32;
        let y1 = ((y + h) * TEX_SCALE).ceil().min(self.h as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, col, alpha);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_rounded_rect_d(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        hex: u32,
        alpha: f32,
    ) {
        let col = rgb(hex);
        let sx = x * TEX_SCALE;
        let sy = y * TEX_SCALE;
        let sw = w * TEX_SCALE;
        let sh = h * TEX_SCALE;
        let sr = (r * TEX_SCALE).min(sw * 0.5).min(sh * 0.5);
        let cx = sx + sw * 0.5;
        let cy = sy + sh * 0.5;
        let bx = sw * 0.5 - sr;
        let by = sh * 0.5 - sr;
        let x0 = (sx - 1.0).floor().max(0.0) as i32;
        let y0 = (sy - 1.0).floor().max(0.0) as i32;
        let x1 = (sx + sw + 1.0).ceil().min(self.w as f32) as i32;
        let y1 = (sy + sh + 1.0).ceil().min(self.h as f32) as i32;
        for py in y0..y1 {
            let qy = (py as f32 + 0.5 - cy).abs() - by;
            for px in x0..x1 {
                let qx = (px as f32 + 0.5 - cx).abs() - bx;
                let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - sr;
                let cov = (0.5 - dist).clamp(0.0, 1.0) * alpha;
                if cov > 0.004 {
                    self.blend_px(px, py, col, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_rounded_rect_d(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        hex: u32,
        alpha: f32,
    ) {
        let col = rgb(hex);
        let sx = x * TEX_SCALE;
        let sy = y * TEX_SCALE;
        let sw = w * TEX_SCALE;
        let sh = h * TEX_SCALE;
        let sr = (r * TEX_SCALE).min(sw * 0.5).min(sh * 0.5);
        let st = (thickness * TEX_SCALE).max(1.0);
        let cx = sx + sw * 0.5;
        let cy = sy + sh * 0.5;
        let bx = sw * 0.5 - sr;
        let by = sh * 0.5 - sr;
        let x0 = (sx - 2.0).floor().max(0.0) as i32;
        let y0 = (sy - 2.0).floor().max(0.0) as i32;
        let x1 = (sx + sw + 2.0).ceil().min(self.w as f32) as i32;
        let y1 = (sy + sh + 2.0).ceil().min(self.h as f32) as i32;
        for py in y0..y1 {
            let qy = (py as f32 + 0.5 - cy).abs() - by;
            for px in x0..x1 {
                let qx = (px as f32 + 0.5 - cx).abs() - bx;
                let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - sr;
                let outer = (0.5 - dist).clamp(0.0, 1.0);
                let inner = (0.5 - (dist + st)).clamp(0.0, 1.0);
                let cov = (outer - inner).max(0.0) * alpha;
                if cov > 0.004 {
                    self.blend_px(px, py, col, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn blit_bilinear(
        &mut self,
        src: &DecodedRgba,
        dst_x: f32,
        dst_y: f32,
        dst_w: f32,
        dst_h: f32,
        src_v_top: f32,
        src_v_bot: f32,
    ) {
        let sx0 = (dst_x * TEX_SCALE).floor().max(0.0) as usize;
        let sy0 = (dst_y * TEX_SCALE).floor().max(0.0) as usize;
        let sx1 = ((dst_x + dst_w) * TEX_SCALE).ceil().min(self.w as f32) as usize;
        let sy1 = ((dst_y + dst_h) * TEX_SCALE).ceil().min(self.h as f32) as usize;
        let dw = (dst_w * TEX_SCALE).max(1.0);
        let dh = (dst_h * TEX_SCALE).max(1.0);
        let ox = dst_x * TEX_SCALE;
        let oy = dst_y * TEX_SCALE;

        for py in sy0..sy1 {
            let v = ((py as f32 + 0.5 - oy) / dh).clamp(0.0, 1.0);
            let sv = (src_v_top + (src_v_bot - src_v_top) * v) * (src.h as f32 - 1.0);
            let y0 = (sv.floor() as usize).min(src.h - 1);
            let y1 = (y0 + 1).min(src.h - 1);
            let fy = sv - y0 as f32;
            for px in sx0..sx1 {
                let u = ((px as f32 + 0.5 - ox) / dw).clamp(0.0, 1.0);
                let su = u * (src.w as f32 - 1.0);
                let x0 = (su.floor() as usize).min(src.w - 1);
                let x1 = (x0 + 1).min(src.w - 1);
                let fx = su - x0 as f32;

                let p00 = (y0 * src.w + x0) * 4;
                let p10 = (y0 * src.w + x1) * 4;
                let p01 = (y1 * src.w + x0) * 4;
                let p11 = (y1 * src.w + x1) * 4;

                let w00 = (1.0 - fx) * (1.0 - fy);
                let w10 = fx * (1.0 - fy);
                let w01 = (1.0 - fx) * fy;
                let w11 = fx * fy;

                let a = (src.rgba[p00 + 3] as f32 * w00
                    + src.rgba[p10 + 3] as f32 * w10
                    + src.rgba[p01 + 3] as f32 * w01
                    + src.rgba[p11 + 3] as f32 * w11)
                    / 255.0;
                if a <= 0.004 {
                    continue;
                }
                let r = src.rgba[p00] as f32 * w00
                    + src.rgba[p10] as f32 * w10
                    + src.rgba[p01] as f32 * w01
                    + src.rgba[p11] as f32 * w11;
                let g = src.rgba[p00 + 1] as f32 * w00
                    + src.rgba[p10 + 1] as f32 * w10
                    + src.rgba[p01 + 1] as f32 * w01
                    + src.rgba[p11 + 1] as f32 * w11;
                let b = src.rgba[p00 + 2] as f32 * w00
                    + src.rgba[p10 + 2] as f32 * w10
                    + src.rgba[p01 + 2] as f32 * w01
                    + src.rgba[p11 + 2] as f32 * w11;
                self.blend_px(
                    px as i32,
                    py as i32,
                    [
                        r.round().clamp(0.0, 255.0) as u8,
                        g.round().clamp(0.0, 255.0) as u8,
                        b.round().clamp(0.0, 255.0) as u8,
                    ],
                    a,
                );
            }
        }
    }

    fn apply_rounded_card_mask(&mut self, radius_design: f32) {
        let r = radius_design * TEX_SCALE;
        let cx = self.w as f32 * 0.5;
        let cy = self.h as f32 * 0.5;
        let bx = cx - r;
        let by = cy - r;
        for y in 0..self.h {
            let qy = (y as f32 + 0.5 - cy).abs() - by;
            for x in 0..self.w {
                let qx = (x as f32 + 0.5 - cx).abs() - bx;
                let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                if dist > 0.5 {
                    let idx = (y * self.w + x) * 4;
                    self.rgba[idx + 3] = 0;
                } else if dist > -0.5 {
                    let idx = (y * self.w + x) * 4;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    self.rgba[idx + 3] = ((self.rgba[idx + 3] as f32) * cov).round() as u8;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        font: &FontRef<'_>,
        fallback: &FontRef<'_>,
        text: &str,
        x_design: f32,
        baseline_y_design: f32,
        size_design: f32,
        hex: u32,
        shadow: bool,
    ) -> f32 {
        let px_size = size_design * TEX_SCALE;
        let scale = PxScale::from(px_size);
        let col = rgb(hex);
        let mut pen_x = x_design * TEX_SCALE;
        let base_y = baseline_y_design * TEX_SCALE;
        let mut prev: Option<(bool, ab_glyph::GlyphId)> = None;

        for ch in text.chars() {
            let use_fallback = font.glyph_id(ch).0 == 0 && fallback.glyph_id(ch).0 != 0;
            let f = if use_fallback { fallback } else { font };
            let sf = f.as_scaled(scale);
            let gid = sf.glyph_id(ch);
            if let Some((prev_fb, prev_gid)) = prev
                && prev_fb == use_fallback
            {
                pen_x += sf.kern(prev_gid, gid);
            }
            if shadow {
                let sg = gid.with_scale_and_position(
                    scale,
                    ab_glyph::point(pen_x + 1.5, base_y + 2.0),
                );
                if let Some(og) = f.outline_glyph(sg) {
                    let bb = og.px_bounds();
                    og.draw(|gx, gy, cov| {
                        let px = bb.min.x as i32 + gx as i32;
                        let py = bb.min.y as i32 + gy as i32;
                        if cov > 0.01 {
                            self.blend_px(px, py, [3, 4, 9], cov * 0.85);
                        }
                    });
                }
            }
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, base_y));
            if let Some(og) = f.outline_glyph(glyph) {
                let bb = og.px_bounds();
                og.draw(|gx, gy, cov| {
                    let px = bb.min.x as i32 + gx as i32;
                    let py = bb.min.y as i32 + gy as i32;
                    if cov > 0.008 {
                        self.blend_px(px, py, col, cov);
                    }
                });
            }
            pen_x += sf.h_advance(gid);
            prev = Some((use_fallback, gid));
        }
        (pen_x - x_design * TEX_SCALE) / TEX_SCALE
    }
}

pub(super) fn measure_text_design(
    font: &FontRef<'_>,
    fallback: &FontRef<'_>,
    text: &str,
    size_design: f32,
) -> f32 {
    let scale = PxScale::from(size_design * TEX_SCALE);
    let mut w = 0.0f32;
    let mut prev: Option<(bool, ab_glyph::GlyphId)> = None;
    for ch in text.chars() {
        let use_fallback = font.glyph_id(ch).0 == 0 && fallback.glyph_id(ch).0 != 0;
        let f = if use_fallback { fallback } else { font };
        let sf = f.as_scaled(scale);
        let gid = sf.glyph_id(ch);
        if let Some((prev_fb, prev_gid)) = prev
            && prev_fb == use_fallback
        {
            w += sf.kern(prev_gid, gid);
        }
        w += sf.h_advance(gid);
        prev = Some((use_fallback, gid));
    }
    w / TEX_SCALE
}

fn draw_cardinal_arrow(canvas: &mut Canvas, cx: f32, cy: f32, dir: Direction, hex: u32) {
    // Crisp dark silhouette halo behind the arrow for clean readability on any header tint.
    for (pad, col) in [(1.2, 0x05070e), (0.0, hex)] {
        for (offset, width, height) in [
            (-12.5, 13.5, 5.8),
            (1.0, 2.8, 19.6),
            (3.8, 2.8, 15.2),
            (6.6, 2.8, 10.6),
            (9.4, 2.8, 5.8),
        ] {
            let off = if matches!(dir, Direction::Left | Direction::Up) {
                -offset - width
            } else {
                offset
            };
            let (rx, ry, rw, rh) = match dir {
                Direction::Left | Direction::Right => (
                    cx + off - pad,
                    cy - height * 0.5 - pad,
                    width + pad * 2.0,
                    height + pad * 2.0,
                ),
                Direction::Up | Direction::Down => (
                    cx - height * 0.5 - pad,
                    cy + off - pad,
                    height + pad * 2.0,
                    width + pad * 2.0,
                ),
            };
            canvas.fill_rect_d(rx, ry, rw, rh, col, 1.0);
        }
    }
}

/// Breaks styled rule spans into wrapped visual lines that fit within `max_w` design px.
pub(super) fn wrap_styled_spans(
    spans: &[(String, RuleTone)],
    font: &FontRef<'_>,
    fallback: &FontRef<'_>,
    size_design: f32,
    max_w: f32,
) -> Vec<Vec<(String, RuleTone)>> {
    let mut lines: Vec<Vec<(String, RuleTone)>> = vec![Vec::new()];
    let mut line_w = 0.0f32;

    for (text, tone) in spans {
        for piece in text.split_inclusive([' ', '\n']) {
            let newline = piece.ends_with('\n');
            let content = piece.trim_end_matches('\n');
            if !content.is_empty() {
                let word_trimmed = content.trim_end_matches(' ');
                let word_w = measure_text_design(font, fallback, word_trimmed, size_design);
                let full_w = measure_text_design(font, fallback, content, size_design);
                if line_w > 0.0 && line_w + word_w > max_w {
                    // Trim trailing space on previous line before wrapping.
                    if let Some((last_s, _)) = lines.last_mut().and_then(|l| l.last_mut()) {
                        let trimmed = last_s.trim_end_matches(' ').to_owned();
                        *last_s = trimmed;
                    }
                    lines.push(Vec::new());
                    line_w = 0.0;
                }
                lines.last_mut().unwrap().push((content.to_owned(), *tone));
                line_w += full_w;
            }
            if newline {
                if let Some((last_s, _)) = lines.last_mut().and_then(|l| l.last_mut()) {
                    let trimmed = last_s.trim_end_matches(' ').to_owned();
                    *last_s = trimmed;
                }
                lines.push(Vec::new());
                line_w = 0.0;
            }
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) && lines.len() > 1 {
        lines.pop();
    }
    lines
}

/// Computes the best-fitting font size and wrapped lines for a rule box `(max_w × max_h)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn fit_rule_lines(
    id: Id,
    value: u32,
    font: &FontRef<'_>,
    fallback: &FontRef<'_>,
    max_w: f32,
    max_h: f32,
    preferred: f32,
    min_size: f32,
) -> (f32, f32, Vec<Vec<(String, RuleTone)>>) {
    let spans = rule_styled(id, value);
    let mut size = preferred;
    while size >= min_size {
        let leading = (size * 1.14).max(size + 1.8);
        let lines = wrap_styled_spans(&spans, font, fallback, size, max_w);
        let total_h = lines.len() as f32 * leading;
        let widest = lines
            .iter()
            .map(|l| {
                l.iter()
                    .map(|(s, _)| measure_text_design(font, fallback, s, size))
                    .sum::<f32>()
            })
            .fold(0.0f32, f32::max);
        if total_h <= max_h + 0.5 && widest <= max_w + 0.5 {
            return (size, leading, lines);
        }
        size -= 0.75;
    }
    let leading = (min_size * 1.12).max(min_size + 1.5);
    let lines = wrap_styled_spans(&spans, font, fallback, min_size, max_w);
    (min_size, leading, lines)
}

#[allow(clippy::too_many_arguments)]
fn draw_rule_box(
    canvas: &mut Canvas,
    id: Id,
    value: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    preferred: f32,
    min_size: f32,
    fonts: &Fonts<'_>,
) {
    let (size, leading, lines) = fit_rule_lines(
        id,
        value,
        &fonts.rule,
        &fonts.symbols,
        w,
        h,
        preferred,
        min_size,
    );
    let sf = fonts.rule.as_scaled(PxScale::from(size * TEX_SCALE));
    let ascent = sf.ascent() / TEX_SCALE;
    let total_h = lines.len() as f32 * leading;
    let start_y = y + ((h - total_h) * 0.5).max(0.0);

    for (li, line) in lines.iter().enumerate() {
        let mut pen_x = x;
        let base_y = start_y + li as f32 * leading + ascent;
        for (text, tone) in line {
            let col = tone_color(id, *tone);
            // Subtle shadow on Scaled numbers makes them glow crisply against obsidian.
            let shadow = *tone == RuleTone::Scaled;
            let adv = canvas.draw_text(
                &fonts.rule,
                &fonts.symbols,
                text,
                pen_x,
                base_y,
                size,
                col,
                shadow,
            );
            pen_x += adv;
        }
    }
}

fn render_face_buffer(
    card: Card,
    active: bool,
    portrait: &DecodedRgba,
    frame: &DecodedRgba,
    fonts: &Fonts<'_>,
) -> Vec<u8> {
    let mut canvas = Canvas::new(TEX_W, TEX_H);
    let accent = ink(card.id);
    let hi_accent = bright_ink(card.id);
    let ivory = if active { 0xffe6ad } else { TEXT };
    let tall = card.value >= 1_000;
    let header = if tall { 66.0 } else { 42.0 };

    // 1. Dark obsidian card body & header backing
    canvas.fill_rounded_rect_d(2.0, 2.0, CARD_DESIGN_W - 4.0, CARD_DESIGN_H - 4.0, 7.5, 0x080a13, 1.0);
    canvas.fill_rect_d(
        4.0,
        4.0,
        CARD_DESIGN_W - 8.0,
        header - 4.0,
        if active { 0x4b3018 } else { 0x0b0e19 },
        1.0,
    );
    // Subtle dark-parchment tint in lower rule box for crisp reading contrast
    canvas.fill_rect_d(5.0, 158.0, CARD_DESIGN_W - 10.0, 114.0, 0x0b0e18, 1.0);

    // 2. Engraved portrait inside portrait window (`x = 5..193`, `y = header..156`)
    let p_h = 156.0 - header;
    let crop_frac = ((114.0 - p_h) / 114.0).clamp(0.0, 0.35) * 0.5;
    canvas.blit_bilinear(
        portrait,
        5.0,
        header,
        188.0,
        p_h,
        crop_frac,
        1.0 - crop_frac,
    );
    // Gentle 3px inner top & bottom inset shadow so portrait feels recessed behind the metallic frame
    canvas.fill_rect_d(5.0, header, 188.0, 2.5, 0x03040a, 0.55);
    canvas.fill_rect_d(5.0, 153.5, 188.0, 2.5, 0x03040a, 0.65);

    // 3. Metallic family frame overlay (396×556 upscaled smoothly to 594×834)
    canvas.blit_bilinear(frame, 0.0, 0.0, CARD_DESIGN_W, CARD_DESIGN_H, 0.0, 1.0);

    // Active card warm gilt inner keyline
    if active {
        canvas.stroke_rounded_rect_d(3.0, 3.0, CARD_DESIGN_W - 6.0, CARD_DESIGN_H - 6.0, 6.5, 2.0, GOLD, 0.95);
    }

    // 4. Compact labeled `V` badge top-left (or full sub-header row for 4+ digits)
    let v_color = if active { GOLD } else { hi_accent };
    let val_str = card.value.to_string();
    let badge_right = if tall {
        // Dedicated clean row below title so 4+ digits never clip.
        canvas.fill_rounded_rect_d(8.0, 41.0, 182.0, 22.0, 3.5, 0x060811, 0.96);
        canvas.stroke_rounded_rect_d(8.0, 41.0, 182.0, 22.0, 3.5, 1.1, if active { GOLD } else { accent }, 0.95);
        let full = format!("V {val_str}");
        let mut sz = 23.0f32;
        while sz > 12.0 && measure_text_design(&fonts.value, &fonts.symbols, &full, sz) > 170.0 {
            sz -= 1.0;
        }
        let w = measure_text_design(&fonts.value, &fonts.symbols, &full, sz);
        let sf = fonts.value.as_scaled(PxScale::from(sz * TEX_SCALE));
        let base_y = 41.0 + (22.0 + sf.ascent() / TEX_SCALE) * 0.5 - 1.0;
        canvas.draw_text(
            &fonts.value,
            &fonts.symbols,
            &full,
            8.0 + (182.0 - w) * 0.5,
            base_y,
            sz,
            v_color,
            true,
        );
        8.0
    } else {
        let (badge_w, num_sz) = match card.value {
            0..=9 => (38.0, 29.0),
            10..=99 => (44.0, 26.5),
            _ => (50.0, 21.5),
        };
        let bx = 7.0;
        let by = 7.5;
        let bh = 28.0;
        canvas.fill_rounded_rect_d(bx, by, badge_w, bh, 4.0, 0x050710, 0.96);
        canvas.stroke_rounded_rect_d(
            bx,
            by,
            badge_w,
            bh,
            4.0,
            1.2,
            if active { GOLD } else { accent },
            0.92,
        );
        let prefix_sz = 13.5;
        let pw = measure_text_design(&fonts.serif, &fonts.symbols, "V", prefix_sz);
        let nw = measure_text_design(&fonts.value, &fonts.symbols, &val_str, num_sz);
        let gap = 1.2;
        let start_x = bx + (badge_w - (pw + gap + nw)) * 0.5;
        let sf_num = fonts.value.as_scaled(PxScale::from(num_sz * TEX_SCALE));
        let num_base_y = by + (bh + sf_num.ascent() / TEX_SCALE) * 0.5 - 1.0;
        canvas.draw_text(
            &fonts.serif,
            &fonts.symbols,
            "V",
            start_x,
            num_base_y - 0.5,
            prefix_sz,
            0xe0d8c6,
            true,
        );
        canvas.draw_text(
            &fonts.value,
            &fonts.symbols,
            &val_str,
            start_x + pw + gap,
            num_base_y,
            num_sz,
            v_color,
            true,
        );
        bx + badge_w
    };

    // 5. Primary Blackletter Name centered between V-badge and cardinal arrow
    let name = card.id.def().name;
    let title_left = badge_right + 3.0;
    let title_right = 162.5;
    let title_w = (title_right - title_left).max(40.0);
    let mut title_sz = if card.id == Id::SunMirror { 22.5 } else { 25.0 };
    while title_sz > 15.0
        && measure_text_design(&fonts.title, &fonts.serif, name, title_sz) > title_w
    {
        title_sz -= 0.75;
    }
    let tw = measure_text_design(&fonts.title, &fonts.serif, name, title_sz);
    let sf_t = fonts.title.as_scaled(PxScale::from(title_sz * TEX_SCALE));
    let title_base_y = 4.0 + (37.0 + sf_t.ascent() / TEX_SCALE) * 0.5 - 1.5;
    canvas.draw_text(
        &fonts.title,
        &fonts.serif,
        name,
        title_left + (title_w - tw) * 0.5,
        title_base_y,
        title_sz,
        ivory,
        true,
    );

    // 6. Top-Right Pre-Rolled Cardinal Arrow
    draw_cardinal_arrow(&mut canvas, 178.0, 22.0, card.dir, ivory);

    // 7. Tier Medallion (`I`..`IV`) on horizontal bar
    let tab_x = 79.0;
    let tab_y = 152.5;
    let tab_w = 40.0;
    let tab_h = 19.0;
    let is_fused = card.donor.is_some();
    canvas.fill_rounded_rect_d(tab_x, tab_y, tab_w, tab_h, 3.5, 0x060811, 0.98);
    canvas.stroke_rounded_rect_d(
        tab_x,
        tab_y,
        tab_w,
        tab_h,
        3.5,
        1.4,
        if is_fused || active { GOLD } else { accent },
        0.98,
    );
    let roman = ["", "I", "II", "III", "IV"][card.id.def().tier as usize];
    let tier_sz = 13.5;
    let rw = measure_text_design(&fonts.serif, &fonts.symbols, roman, tier_sz);
    let sf_r = fonts.serif.as_scaled(PxScale::from(tier_sz * TEX_SCALE));
    let tier_base_y = tab_y + (tab_h + sf_r.ascent() / TEX_SCALE) * 0.5 - 1.0;
    canvas.draw_text(
        &fonts.serif,
        &fonts.symbols,
        roman,
        tab_x + (tab_w - rw) * 0.5,
        tier_base_y,
        tier_sz,
        if is_fused { GOLD } else { TEXT },
        true,
    );

    // 8. Rule text (single vs fused with crisp Donor Nameplate Pill)
    let rule_x = 11.0;
    let rule_w = CARD_DESIGN_W - 22.0; // 176 design px
    if let Some(donor) = card.donor {
        // Primary (receiver) rule line
        draw_rule_box(
            &mut canvas,
            card.id,
            card.value,
            rule_x,
            172.5,
            rule_w,
            39.5,
            16.5,
            12.5,
            fonts,
        );

        // Crisp Donor Nameplate Divider & Pill (`+ <Donor>`) in donor's faction accent
        let d_accent = ink(donor);
        let d_hi = bright_ink(donor);
        let div_y = 222.5;
        canvas.fill_rect_d(10.0, div_y - 0.7, CARD_DESIGN_W - 20.0, 1.4, d_accent, 0.78);

        let donor_label = format!("+ {}", donor.def().name);
        let mut d_sz = 14.5f32;
        while d_sz > 10.5
            && measure_text_design(&fonts.serif, &fonts.symbols, &donor_label, d_sz) > 154.0
        {
            d_sz -= 0.5;
        }
        let dw = measure_text_design(&fonts.serif, &fonts.symbols, &donor_label, d_sz);
        let pill_w = (dw + 18.0).min(172.0);
        let pill_h = 18.5;
        let pill_x = (CARD_DESIGN_W - pill_w) * 0.5;
        let pill_y = div_y - pill_h * 0.5;
        canvas.fill_rounded_rect_d(pill_x, pill_y, pill_w, pill_h, 4.0, 0x060812, 0.98);
        canvas.stroke_rounded_rect_d(pill_x, pill_y, pill_w, pill_h, 4.0, 1.3, d_accent, 0.98);
        let sf_d = fonts.serif.as_scaled(PxScale::from(d_sz * TEX_SCALE));
        let d_base_y = pill_y + (pill_h + sf_d.ascent() / TEX_SCALE) * 0.5 - 1.0;
        canvas.draw_text(
            &fonts.serif,
            &fonts.symbols,
            &donor_label,
            pill_x + (pill_w - dw) * 0.5,
            d_base_y,
            d_sz,
            d_hi,
            true,
        );

        // Donor rule line
        draw_rule_box(
            &mut canvas,
            donor,
            card.value,
            rule_x,
            233.0,
            rule_w,
            39.0,
            16.0,
            12.0,
            fonts,
        );
    } else {
        draw_rule_box(
            &mut canvas,
            card.id,
            card.value,
            rule_x,
            177.0,
            rule_w,
            93.0,
            19.5,
            14.5,
            fonts,
        );
    }

    // 9. Rounded card silhouette mask (matches Frame*.png exact outer corner radius)
    canvas.apply_rounded_card_mask(8.0);
    canvas.rgba
}

/// Renders an ornate dark-obsidian & brass Arena card back (`594×834`) for 3D deal flips.
fn render_card_back_rgba(frame: &DecodedRgba) -> Vec<u8> {
    let mut canvas = Canvas::new(TEX_W, TEX_H);
    canvas.fill_rounded_rect_d(2.0, 2.0, CARD_DESIGN_W - 4.0, CARD_DESIGN_H - 4.0, 7.5, 0x080c19, 1.0);
    canvas.fill_rounded_rect_d(12.0, 12.0, CARD_DESIGN_W - 24.0, CARD_DESIGN_H - 24.0, 5.0, 0x0c1124, 1.0);
    canvas.stroke_rounded_rect_d(12.0, 12.0, CARD_DESIGN_W - 24.0, CARD_DESIGN_H - 24.0, 5.0, 1.5, 0x8e6b38, 0.85);
    canvas.stroke_rounded_rect_d(18.0, 18.0, CARD_DESIGN_W - 36.0, CARD_DESIGN_H - 36.0, 4.0, 1.0, 0x4f4436, 0.70);

    // Central brass astrolabe diamond emblem
    let cx = CARD_DESIGN_W * 0.5 * TEX_SCALE;
    let cy = CARD_DESIGN_H * 0.5 * TEX_SCALE;
    for y in 0..TEX_H {
        let dy = y as f32 + 0.5 - cy;
        for x in 0..TEX_W {
            let dx = x as f32 + 0.5 - cx;
            let manhattan = dx.abs() + dy.abs();
            let dist = dx.hypot(dy);
            let ring = (dist - 115.0).abs();
            let inner = (manhattan - 140.0).abs();
            let small = (manhattan - 54.0).abs();
            if ring < 2.2 || inner < 2.4 || small < 2.0 {
                canvas.blend_px(x as i32, y as i32, rgb(0xc99c52), 0.78);
            } else if manhattan < 24.0 {
                canvas.blend_px(x as i32, y as i32, rgb(0xefc278), 0.88);
            }
        }
    }

    // Outer metallic frame trim
    canvas.blit_bilinear(frame, 0.0, 0.0, CARD_DESIGN_W, CARD_DESIGN_H, 0.0, 1.0);
    canvas.apply_rounded_card_mask(8.0);
    canvas.rgba
}

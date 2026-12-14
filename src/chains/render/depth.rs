//! 2.5D relief heightfield and surface normal map synthesis for the 48 `assets/chains/*.png`
//! engravings. Drives live GPU Parallax Occlusion Mapping (POM) in `card_surface.wgsl`.
//!
//! Each engraving (`388×248` RGBA) is transformed into a cached `Rgba8Unorm` relief texture:
//! - `R`: smooth foreground relief height (`0..255`), combining perceptual luminance,
//!   broad silhouette mounding, and centered subject falloff so foreground figures float
//!   cleanly above dark ink backgrounds without stipple noise artifacts.
//! - `G`: surface normal X mapped to `0..255` (`nx * 0.5 + 0.5`).
//! - `B`: surface normal Y mapped to `0..255` (`ny * 0.5 + 0.5`).
//! - `A`: `255`.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Generates an RGBA8 relief + normal map (`w * h * 4` bytes) from an sRGB RGBA engraving.
pub fn build_relief_rgba(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    assert_eq!(rgba.len(), w * h * 4);
    let n = w * h;

    // 1. Perceptual luminance + gentle radial subject prominence.
    let mut raw = vec![0.0f32; n];
    let inv_w = 1.0 / (w.max(1) as f32);
    let inv_h = 1.0 / (h.max(1) as f32);
    for y in 0..h {
        let ny = (y as f32 + 0.5) * inv_h * 2.0 - 1.0;
        for x in 0..w {
            let nx = (x as f32 + 0.5) * inv_w * 2.0 - 1.0;
            let idx = (y * w + x) * 4;
            let luma = (0.299 * rgba[idx] as f32
                + 0.587 * rgba[idx + 1] as f32
                + 0.114 * rgba[idx + 2] as f32)
                / 255.0;
            // Smooth foreground silhouette bias: engraved subjects sit in bright ink near center.
            let radial = (1.0 - (nx * nx * 0.42 + ny * ny * 0.48)).clamp(0.0, 1.0);
            let tone = luma.powf(0.72);
            raw[y * w + x] = (tone * 0.78 + tone * radial * 0.28 + radial * 0.08).clamp(0.0, 1.0);
        }
    }

    // 2. Separable box-blur passes at two scales:
    //    - broad silhouette relief (radius 7, 2 passes) lifts the whole subject smoothly;
    //    - medium engraving relief (radius 2, 2 passes) preserves sculptural form without stipple jitter.
    let mut broad = raw.clone();
    let mut scratch = vec![0.0f32; n];
    box_blur_sep(&mut broad, &mut scratch, w, h, 7);
    box_blur_sep(&mut broad, &mut scratch, w, h, 7);

    let mut detail = raw;
    box_blur_sep(&mut detail, &mut scratch, w, h, 2);
    box_blur_sep(&mut detail, &mut scratch, w, h, 2);

    // 3. Combine broad silhouette mound + medium sculpted detail and normalize to [0.04, 0.98].
    let mut height = vec![0.0f32; n];
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for i in 0..n {
        let v = broad[i] * 0.62 + detail[i] * 0.38;
        height[i] = v;
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let span = (hi - lo).max(0.05);
    for v in &mut height {
        *v = ((*v - lo) / span).clamp(0.0, 1.0);
        // S-curve separation so dark ink recedes cleanly and engraved figures pop forward.
        *v = (*v * *v * (3.0 - 2.0 * *v)) * 0.94 + 0.03;
    }

    // 4. Sobel normals from the smoothed relief heightfield.
    let mut out = vec![0u8; n * 4];
    let strength = 3.2f32;
    for y in 0..h {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(h - 1);
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            let tl = height[ym * w + xm];
            let tc = height[ym * w + x];
            let tr = height[ym * w + xp];
            let ml = height[y * w + xm];
            let mr = height[y * w + xp];
            let bl = height[yp * w + xm];
            let bc = height[yp * w + x];
            let br = height[yp * w + xp];

            let gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
            let gy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
            let nx = (-gx * strength).clamp(-1.0, 1.0);
            let ny = (-gy * strength).clamp(-1.0, 1.0);

            let idx = (y * w + x) * 4;
            out[idx] = (height[y * w + x] * 255.0).round() as u8;
            out[idx + 1] = ((nx * 0.5 + 0.5) * 255.0).round() as u8;
            out[idx + 2] = ((ny * 0.5 + 0.5) * 255.0).round() as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

/// Wraps an RGBA8 relief buffer into a linear-sampled Bevy `Image` (`Rgba8Unorm`).
pub fn relief_image(rgba: Vec<u8>, w: u32, h: u32) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8Unorm,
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

/// Flat neutral relief image for card backs or fallback when no portrait depth map is needed.
pub fn flat_relief_image() -> Image {
    relief_image(vec![128, 128, 128, 255], 1, 1)
}

fn box_blur_sep(buf: &mut [f32], scratch: &mut [f32], w: usize, h: usize, radius: usize) {
    if w == 0 || h == 0 || radius == 0 {
        return;
    }
    let window = (radius * 2 + 1) as f32;
    // Horizontal pass
    for y in 0..h {
        let row = y * w;
        let mut sum = buf[row] * (radius as f32 + 1.0);
        for k in 1..=radius {
            sum += buf[row + k.min(w - 1)];
        }
        for x in 0..w {
            scratch[row + x] = sum / window;
            let remove = x.saturating_sub(radius);
            let add = (x + radius + 1).min(w - 1);
            sum += buf[row + add] - buf[row + remove];
        }
    }
    // Vertical pass
    for x in 0..w {
        let mut sum = scratch[x] * (radius as f32 + 1.0);
        for k in 1..=radius {
            sum += scratch[k.min(h - 1) * w + x];
        }
        for y in 0..h {
            buf[y * w + x] = sum / window;
            let remove = y.saturating_sub(radius);
            let add = (y + radius + 1).min(h - 1);
            sum += scratch[add * w + x] - scratch[remove * w + x];
        }
    }
}

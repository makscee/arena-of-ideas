//! Temporary scratchboard emblems for the practice build.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub fn image(id: Id) -> Image {
    let mut pixels = Vec::new();
    for y in -48i32..48 {
        for x in -74i32..74 {
            let (u, v) = (x as f32, y as f32);
            let r = u.hypot(v);
            let angle = v.atan2(u);
            let hash = (x * 167 + y * 647 + x * y * 47).rem_euclid(113);
            let rays = (angle * 24.).sin().abs();
            let ring = (r - 37.).abs() < 0.65 || (r - 40.).abs() < 0.6;
            let ornament = ring || ((41.0..46.).contains(&r) && rays < 0.24);
            let mark = match id {
                Id::Well => {
                    (y > 7
                        && y < 28
                        && (v - 17.).hypot(u * 0.36) < 10.
                        && (v - 17.).hypot(u * 0.36) > 7.)
                        || (y < 11
                            && y > -30
                            && (u.abs() < (v + 30.) * 0.43 && u.hypot(v + 3.) < 14.))
                }
                Id::Bolt => {
                    (u + v * 0.62).abs() < 9. && y.abs() < 31 && (u + v * 0.62) * v < 0.
                        || (y.abs() < 4 && x.abs() < 14)
                }
                Id::Barrier => {
                    (-22..29).contains(&y)
                        && x.abs() < 22
                        && y + x.abs() * x.abs() / 30 < 29
                        && (x.abs() > 16
                            || y < -17
                            || y + x.abs() * x.abs() / 30 > 22
                            || x.abs() < 3
                            || y.abs() < 3)
                }
                Id::Scout => {
                    (v.abs() + u * u / 55. - 18.).abs() < 2. && x.abs() < 33
                        || (r < 14. && r > 7.)
                        || (x + 4).abs() < 3 && (y + 5).abs() < 3
                }
                Id::Dynamo => (r > 10. && r < 22. + 8. * (angle * 8. + r * 0.14).sin()) || r < 6.,
                Id::Teacher => {
                    x.abs() < 29
                        && y.abs() < 19
                        && (x.abs() < 3
                            || x.abs() > 25
                            || (y.abs() > 15)
                            || (y % 7 == 0 && x.abs() < 21))
                }
                _ => r < 28. && (angle * (3 + id as usize % 7) as f32 + r * 0.13).cos() > 0.35,
            };
            let intensity = if mark {
                if hash < 28 { 0.64 } else { 1. }
            } else if ornament {
                0.76
            } else if rays < 0.13 && r > 25. || hash < 4 {
                0.32
            } else {
                0.045 + (1. - r / 82.).max(0.) * 0.16
            };
            let c = ink(id);
            for shift in [16, 8, 0] {
                pixels.push((((c >> shift) & 255) as f32 * intensity) as u8)
            }
            pixels.push(255);
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: 148,
            height: 96,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

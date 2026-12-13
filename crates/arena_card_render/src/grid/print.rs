//! Printed decoration. The atlas is rasterized once from the approved SVGs by ornaments.py.
use std::{io::Cursor, sync::LazyLock};

use crate::badges::{H, W, sd_rounded_box};
use crate::portrait::hash21_u32;

use super::ART_H;

pub(super) type Ink = [u8; 3];
pub(super) const GOLD: Ink = [255, 205, 82];

pub(super) struct Family {
    pub ink: Ink,
    row: usize,
}

impl Family {
    pub fn new(color: &str) -> Self {
        let (index, ink) = match color {
            "solar" | "gold" => (0, [255, 140, 35]),
            "crimson" => (1, [255, 73, 63]),
            "emerald" => (2, [117, 235, 142]),
            "cobalt" => (3, [130, 225, 255]),
            "violet" => (4, [228, 135, 253]),
            _ => panic!("unknown grid color {color}"),
        };
        Self {
            ink,
            row: H + index * 272,
        }
    }

    pub fn flourish(&self, rgba: &mut [u8], width: usize) {
        let height = width * 48 / 100;
        for dy in 0..height {
            for dx in 0..width {
                let x = 22 + dx;
                let y = 435 - height / 2 + dy;
                let a = mask(272 + dx * 200 / width, self.row + dy * 96 / height);
                for px in [x, W - x - 1] {
                    blend(&mut rgba[(y * W + px) * 4..], self.ink, a);
                }
            }
        }
    }

    pub fn verso(&self, px: &mut [u8], x: usize, y: usize) {
        let radius = ((x as f32 - 320.) / 320.).hypot((y as f32 - 398.) / 398.);
        let tint = (1. - radius).max(0.);
        px[..3].copy_from_slice(&[6, 7, 14]);
        blend(px, self.ink, tint * 0.065);
        blend(px, self.ink, 0.47 * mask(x, y));
        if (184..456).contains(&x) && (262..534).contains(&y) {
            blend(px, self.ink, 0.8 * mask(x - 184, self.row + y - 262));
        }
    }
}

fn mask(x: usize, y: usize) -> f32 {
    static MASK: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let mut reader = png::Decoder::new(Cursor::new(include_bytes!("ornaments.png")))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        assert_eq!(
            (info.width, info.height, info.color_type),
            (640, 2156, png::ColorType::Rgba)
        );
        data.chunks_exact(4)
            .map(|p| ((p[0] as u16 * p[3] as u16) / 255) as u8)
            .collect()
    });
    MASK[y * W + x] as f32 / 255.
}

fn blend(px: &mut [u8], ink: Ink, alpha: f32) {
    for (out, c) in px.iter_mut().zip(ink) {
        *out = (*out as f32 + (c as f32 - *out as f32) * alpha).round() as u8;
    }
}

pub(super) struct Print {
    pub family: Family,
    pub copies: u8, // 0 is the public back
    pub warded: bool,
    pub sealed: bool,
}

impl Print {
    /// Negative d_port values hold the fraction of portrait visible through the ink.
    /// The immutable base layer lets Forge recompose it on every tilt without buildup.
    pub fn draw(&self, rgba: &mut [u8], mut d_port: Option<&mut [f32]>) {
        let back = self.copies == 0;
        let golden = self.copies == 3;
        let rim = if golden { GOLD } else { self.family.ink };
        let height = if self.copies == 2 { H - 16 } else { H };
        for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % W, i / W);
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let half = height as f32 / 2.;
            let edge = -sd_rounded_box(fx - 320., fy - half, 320., half, 30.);
            if edge <= 0. {
                if height != H && y > height - 31 {
                    let under = -sd_rounded_box(fx - 320., fy - half - 16., 320., half, 30.);
                    if under > 0. {
                        px[..3].copy_from_slice(if under < 5. { &rim } else { &[7, 6, 12] });
                        px[3] = 255;
                    }
                }
                continue;
            }
            px[3] = (edge.min(1.) * 255.) as u8;
            let mut art = 0.;
            let noise = hash21_u32(x as u32, y as u32, 59);
            if back {
                self.family.verso(px, x, y);
            } else {
                px[..3].copy_from_slice(&[7, 7, 10]);
                if y < ART_H {
                    art = 1. - 0.4 * ((fy / ART_H as f32 - 0.9) * 10.).max(0.);
                } else if (484..490).contains(&y) && (10..630).contains(&x) {
                    blend(px, self.family.ink, 0.92);
                }
                let rough = edge + (noise - 0.5) * 2.8;
                if rough < 9. {
                    art = 0.;
                    if rough > 1. {
                        blend(px, rim, 0.84 + noise * 0.16);
                    }
                }
                let dash = if edge == fx.min(640. - fx) { y } else { x };
                if (8.0..10.).contains(&edge) && matches!(dash % 125, 0..8 | 27..55 | 112..115) {
                    blend(px, [255, 241, 206], 0.65);
                    art = 0.;
                }
                if golden {
                    let u = x.min(W - 1 - x);
                    let v = y.min(H - 1 - y);
                    let leaf = if (16..84).contains(&u)
                        && ((101..169).contains(&y) || (16..84).contains(&v) && y > ART_H)
                    {
                        mask(472 + u - 16, H + if y < ART_H { y - 101 } else { v - 16 })
                    } else {
                        0.
                    };
                    let gilt = if (14.0..17.).contains(&edge) {
                        1.
                    } else {
                        leaf
                    };
                    blend(px, GOLD, gilt);
                    art *= 1. - gilt;
                }
            }
            if self.warded && edge < 38. {
                let glow = (1. - (edge - 18.).abs() / 20.).max(0.);
                let (ink, a) = if (16.0..20.).contains(&edge) {
                    ([255, 235, 152], 1.)
                } else {
                    ([65, 252, 239], glow * glow * 0.95)
                };
                blend(px, ink, a);
                art *= 1. - a;
            }
            if self.sealed && edge > 10. && (back || y < ART_H) {
                let cy = if back { 398. } else { 221. };
                if let Some(ink) = chain(fx - 320., fy - cy) {
                    px[..3].copy_from_slice(&ink);
                    art = 0.;
                }
            }
            for c in &mut px[..3] {
                *c = c.saturating_add(if noise > 0.995 {
                    32
                } else {
                    (noise * 6.) as u8
                });
            }
            if let Some(port) = &mut d_port {
                port[i] = -art;
            }
        }
    }
}

// Interlocking iron links crossing the artwork, clear of the type and tabs.
fn chain(x: f32, y: f32) -> Option<Ink> {
    for slope in [0.42, -0.42] {
        let v = (y - slope * x) * 0.922;
        if v.abs() > 14. {
            continue;
        }
        let u = (x + slope * y) * 0.922;
        // A broad oval alternates with a foreshortened joining link.
        let along = u.rem_euclid(44.) - 22.;
        if along.abs() > 10. && v.abs() < 5. {
            return Some(if v.abs() > 3.5 {
                [20, 13, 31]
            } else {
                [195, 188, 178]
            });
        }
        let d = sd_rounded_box(along, v, 16., 9., 9.).abs();
        if d < 3. {
            return Some(if v < 0. {
                [246, 226, 186]
            } else {
                [146, 144, 163]
            });
        }
        if d < 5. {
            return Some([20, 13, 31]);
        }
    }
    None
}

pub(super) fn tabs(rgba: &mut [u8], d_port: &mut [f32], copies: u8) {
    let gold = copies == 3;
    let rim = if gold {
        [255, 207, 88]
    } else {
        [214, 189, 137]
    };
    let top = if gold { 12 } else { 5 };
    for (center, half) in [(61usize, 37), (565, 51)] {
        for y in top..top + 92 {
            for x in center - half..center + half {
                let dx = x.abs_diff(center) as f32;
                let dy = (y - top) as f32;
                let bottom = 92. - dx * 26. / half as f32;
                if dy > bottom {
                    continue;
                }
                let mut ink = if dx > half as f32 - 5. || dy > bottom - 6. {
                    rim
                } else {
                    [8, 7, 10]
                };
                if center == 565 {
                    for dot in 0..3 {
                        let r = (x as f32 - 537. - 28. * dot as f32).hypot(dy - 38.);
                        if dot < copies && r < 11. {
                            ink = if gold {
                                [255, 218, 92]
                            } else {
                                [255, 240, 206]
                            };
                        } else if (r - 9.).abs() <= 2. {
                            ink = [162, 153, 136];
                        }
                    }
                }
                let i = y * W + x;
                rgba[i * 4..i * 4 + 3].copy_from_slice(&ink);
                d_port[i] = 0.;
            }
        }
    }
}

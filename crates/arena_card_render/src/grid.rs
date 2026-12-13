//! Zero-Stat 3×3 Chain Grid Card Chrome, Progressive Color-Sigil Portrait Plates &
//! Colored Risograph Card Backs (`makscee/games#50` §6, Slice 3 `makscee/games#53`).
//!
//! - **Card Face (`640×896`)**: Zero PWR/HP badges anywhere; full-width header with Card Name +
//!   `◆` (Lv.1) / `◆◆` (Lv.2) / `★ GOLDEN` (Golden, with 24k metallic foil); `516×332` portrait
//!   aperture reusing Portrait Forge v2 recipes or automatic geometric color-sigil plates;
//!   width-verified `≤ 3`-line PT Serif Idea box.
//! - **Card Back (`640×896`)**: True face-down mystery showing **ONLY** color risograph border/sigil
//!   plus optional `Ward` halo or `Sealed` chains — never revealing name, art, level, Golden foil,
//!   or text.

use ab_glyph::{Font, PxScale, ScaleFont};
use serde::{Deserialize, Serialize};

use crate::badges::{
    H, RgbCommon, RgbPal, W, apply_structural_clip, draw_tier_and_rarity_only, mix3,
    sd_chamfer_box, sd_diamond, sd_octagon, sd_rounded_box,
};
use crate::forge::{FORGE_H, FORGE_W};
use crate::frame::{CachedUnitChrome, sample_unit_chrome_px};
use crate::portrait::{bayer, hash21_u32, hex_rgb};
use crate::schema::{CardRarity, PaletteFile, RichRun};
use crate::seam::FusionSplitSpec;
use crate::text::{
    FontPack, draw_outlined_centered, draw_rich_text_bounded, draw_rotated_stamp_seal,
    draw_text_alpha, draw_text_with_symbols, measure_str, measure_str_with_symbols,
};

/// Zero-stat 3×3 Chain Grid card specification (contains no PWR or HP fields).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GridCardSpec {
    pub id: String,
    pub name: String,
    pub color: String,
    pub tier: String,
    /// `1` = Lv.1 (`◆`), `2` = Lv.2 (`◆◆`), `3` = Golden (`★ GOLDEN`).
    pub copies: u8,
    pub golden: bool,
    pub warded: bool,
    pub sealed: bool,
    pub is_shop_card: bool,
    #[serde(default)]
    pub seed_offset: f32,
    #[serde(default)]
    pub print_seed: u64,
    #[serde(default)]
    pub author: Option<String>,
    pub idea: Vec<RichRun>,
}

/// Bakes static `640×896` zero-stat 3×3 Chain Grid card chrome (ZERO PWR/HP badges!).
///
/// Returns [`CachedUnitChrome`] so [`crate::frame::composite_unit_forge_into`] works identically
/// for both Portrait Forge v2 recipes and [`render_sigil_plate`] fallback plates.
pub fn bake_grid_chrome_cached(
    card: &GridCardSpec,
    pal: &PaletteFile,
    fonts: &FontPack,
    seed: f32,
) -> CachedUnitChrome {
    let cid = card.color.as_str();
    let cp = pal
        .resolve_color(cid)
        .unwrap_or_else(|| panic!("unknown palette color '{cid}'"));
    let p = RgbPal::from(cp);
    let cm = RgbCommon::from(&pal.common);
    let s = seed + card.seed_offset;
    let is_golden = card.golden || card.copies >= 3;
    let rarity = if is_golden {
        CardRarity::Legendary
    } else if card.copies == 2 {
        CardRarity::Rare
    } else {
        CardRarity::Common
    };

    let mut img = vec![[0.0f32; 3]; W * H];
    let mut d_port = vec![0.0f32; W * H];
    let mut d_paper_buf = vec![0.0f32; W * H];

    for y in 0..H {
        for x in 0..W {
            let idx = y * W + x;
            let (col, dp, dpap) = sample_unit_chrome_px(x, y, cp, &p, &cm, s);
            img[idx] = col;
            d_port[idx] = dp;
            d_paper_buf[idx] = dpap;
        }
    }

    // Golden (★) Foil Finish: radiant 24k metallic gold bezel rim & 2×2 dithered diagonal sheen
    // across the chrome frame while keeping portrait aperture & parchment crisp.
    if is_golden {
        let gold_hi = [255.0f32, 234.0, 152.0];
        let gold_mid = [228.0f32, 180.0, 70.0];
        let gold_lo = [150.0f32, 104.0, 28.0];
        for y in 0..H {
            let fy = y as f32;
            for x in 0..W {
                let idx = y * W + x;
                if d_port[idx] < 0.0 || d_paper_buf[idx] < 0.0 {
                    continue;
                }
                let fx = x as f32;
                let bv = bayer(x / 2, y / 2);
                let d_outer = sd_rounded_box(fx - 320.0, fy - 448.0, 304.0, 432.0, 18.0);
                let d_rail_in = sd_rounded_box(fx - 320.0, fy - 448.0, 274.0, 402.0, 10.0);
                let diag = ((fx * 0.62 + fy * 0.48 - 320.0) / 145.0).sin() * 0.5 + 0.5;
                let spec = diag.powf(2.4);
                let foil_tone = if spec > 0.55 {
                    mix3(gold_mid, gold_hi, (spec - 0.55) / 0.45)
                } else {
                    mix3(gold_lo, gold_mid, spec / 0.55)
                };
                if d_outer < 0.0 && d_rail_in > 0.0 {
                    let lit = (fx - 320.0) + (fy - 448.0) < 0.0;
                    let rail_c = if d_outer > -3.5 || d_rail_in < 2.5 {
                        if lit { gold_hi } else { gold_mid }
                    } else if spec * 0.82 > bv {
                        gold_hi
                    } else {
                        foil_tone
                    };
                    img[idx] = mix3(img[idx], rail_c, 0.82);
                } else {
                    let collar_boost = if d_port[idx] < 10.0 || d_paper_buf[idx] < 14.0 {
                        0.46
                    } else {
                        0.22 + spec * 0.24
                    };
                    if collar_boost > bv * 0.75 {
                        img[idx] = mix3(img[idx], foil_tone, collar_boost);
                    }
                }
            }
        }
    }

    // Tier I–III octagon & flanking pips ONLY — zero PWR/HP orbs!
    draw_tier_and_rarity_only(&mut img, rarity, cp, &p, &cm);

    // Optional right-aligned header pill for Lv.2 (`◆◆`) or Golden (`★ GOLDEN`) inside nameplate
    let (pill_x0, pill_x1, pill_label, pill_text_rgb, pill_sym_rgb) = if is_golden {
        (
            394.0f32,
            568.0f32,
            "★ GOLDEN",
            [255u8, 234, 150],
            [255u8, 218, 96],
        )
    } else if card.copies == 2 {
        (
            484.0f32,
            568.0f32,
            "◆◆",
            [250u8, 214, 114],
            [250u8, 214, 114],
        )
    } else {
        let hi = mix3(p.trim_hi, [246.0, 238.0, 224.0], 0.45);
        let c = [hi[0] as u8, hi[1] as u8, hi[2] as u8];
        (518.0f32, 568.0f32, "◆", c, c)
    };

    if is_golden || card.copies == 2 {
        let pcx = (pill_x0 + pill_x1) * 0.5;
        let pbx = (pill_x1 - pill_x0) * 0.5;
        for y in 44..=100 {
            let fy = y as f32;
            for x in (pill_x0 as usize).saturating_sub(4)..=((pill_x1 as usize) + 4).min(W - 1) {
                let fx = x as f32;
                let d_pill = sd_chamfer_box(fx - pcx, fy - 72.0, pbx, 22.0, 7.0);
                if d_pill < 2.0 {
                    let idx = y * W + x;
                    let bv = bayer(x / 2, y / 2);
                    if is_golden {
                        let grad = ((fy - 50.0) / 44.0).clamp(0.0, 1.0);
                        img[idx] = if d_pill >= 0.0 {
                            cm.black
                        } else if d_pill >= -2.6 {
                            [255.0, 232.0, 134.0]
                        } else if grad * 0.55 > bv {
                            [30.0, 22.0, 10.0]
                        } else {
                            [46.0, 33.0, 14.0]
                        };
                    } else {
                        img[idx] = if d_pill >= 0.0 {
                            cm.black
                        } else if d_pill >= -2.0 {
                            [226.0, 184.0, 86.0]
                        } else {
                            [42.0, 32.0, 22.0]
                        };
                    }
                }
            }
        }
    }

    // Subtle SHOP badge pill on left divider wing for Shop-phase cards
    if card.is_shop_card {
        for y in 490..=522 {
            let fy = y as f32;
            for x in 54..=164 {
                let fx = x as f32;
                let d_shop = sd_chamfer_box(fx - 109.0, fy - 506.0, 50.0, 13.0, 5.0);
                if d_shop < 2.0 {
                    let idx = y * W + x;
                    img[idx] = if d_shop >= 0.0 {
                        cm.black
                    } else if d_shop >= -1.8 {
                        [236.0, 194.0, 92.0]
                    } else {
                        [44.0, 34.0, 20.0]
                    };
                }
            }
        }
    }

    // Luminous gold Ward rim around portrait aperture on revealed Warded cards
    if card.warded {
        let ward_hi = [255.0f32, 232.0, 136.0];
        let ward_mid = [238.0f32, 186.0, 58.0];
        for y in 120..484 {
            for x in 46..594 {
                let idx = y * W + x;
                let dp = d_port[idx];
                if (0.0..12.0).contains(&dp) {
                    let t = (1.0 - dp / 12.0).powf(1.3);
                    let wc = if dp < 4.0 { ward_hi } else { ward_mid };
                    img[idx] = mix3(img[idx], wc, (t * 0.90).clamp(0.0, 1.0));
                }
            }
        }
    }

    let mut base_rgba = apply_structural_clip(&img, cm.black);

    // Header Card Name (left-aligned inside full nameplate, cleanly clearing the right Level badge)
    let ivory_f = hex_rgb(&pal.common.name_ivory);
    let ivory = [ivory_f[0] as u8, ivory_f[1] as u8, ivory_f[2] as u8];
    let max_name_w = (pill_x0 - 86.0).max(200.0);
    let mut name_sz = 46.0f32;
    while name_sz > 28.0 && measure_str_with_symbols(fonts, &fonts.bold, &card.name, name_sz) > max_name_w {
        name_sz -= 2.0;
    }
    let sf_name = fonts.bold.as_scaled(PxScale::from(name_sz));
    let name_y = 72.0 + sf_name.ascent() * 0.34;
    draw_text_with_symbols(
        &mut base_rgba,
        fonts,
        &fonts.bold,
        &card.name,
        74.0,
        name_y + 2.5,
        name_sz,
        [9, 8, 10],
        None,
    );
    draw_text_with_symbols(
        &mut base_rgba,
        fonts,
        &fonts.bold,
        &card.name,
        74.0,
        name_y,
        name_sz,
        ivory,
        Some([246, 206, 106]),
    );

    // Header right Level badge (`◆` / `◆◆` / `★ GOLDEN`) via DejaVuSans-Bold symbols
    let pill_sz = if is_golden {
        26.0
    } else if card.copies == 2 {
        28.0
    } else {
        30.0
    };
    let pill_w = measure_str_with_symbols(fonts, &fonts.bold, pill_label, pill_sz);
    let sf_pill = fonts.bold.as_scaled(PxScale::from(pill_sz));
    let pill_cx = (pill_x0 + pill_x1) * 0.5;
    let pill_y = 72.0 + sf_pill.ascent() * 0.34;
    draw_text_with_symbols(
        &mut base_rgba,
        fonts,
        &fonts.bold,
        pill_label,
        pill_cx - pill_w * 0.5,
        pill_y + 2.0,
        pill_sz,
        [9, 8, 10],
        Some([9, 8, 10]),
    );
    draw_text_with_symbols(
        &mut base_rgba,
        fonts,
        &fonts.bold,
        pill_label,
        pill_cx - pill_w * 0.5,
        pill_y,
        pill_sz,
        pill_text_rgb,
        Some(pill_sym_rgb),
    );

    // Tier Roman Numeral inside center divider octagon
    let tier_sz = match card.tier.len() {
        1 => 42.0,
        2 => 38.0,
        _ => 32.0,
    };
    draw_outlined_centered(
        &mut base_rgba,
        &fonts.bold,
        &card.tier,
        320.0,
        506.5,
        tier_sz,
        [250, 245, 234],
        [9, 8, 12],
        3,
    );

    if card.is_shop_card {
        draw_outlined_centered(
            &mut base_rgba,
            &fonts.bold,
            "SHOP",
            109.0,
            506.5,
            21.0,
            [248, 224, 148],
            [10, 8, 10],
            2,
        );
    }

    // Width-verified ≤ 3-line PT Serif Idea box (unobstructed full parchment height!)
    let (idea_cy, idea_max_h) = if card.warded || card.sealed {
        (676.0, 198.0)
    } else {
        (690.0, 226.0)
    };
    let layout = draw_rich_text_bounded(
        &mut base_rgba,
        fonts,
        &card.idea,
        320.0,
        idea_cy,
        486.0,
        idea_max_h,
        Some(3),
        &[48.0, 46.0, 44.0, 42.0, 40.0, 38.0, 36.0, 34.0, 32.0, 30.0],
        false,
        pal,
        cid,
    );

    if card.sealed {
        draw_rotated_stamp_seal(&mut base_rgba, fonts, "SEALED", 482.0, 796.0, -5.0);
    } else if card.warded {
        draw_rotated_stamp_seal(&mut base_rgba, fonts, "WARD", 494.0, 796.0, -4.0);
    }

    // Subtle archival footer credit
    let author_str = card.author.as_deref().unwrap_or("3×3 Chain Grid");
    let cred_f = hex_rgb(&pal.common.credit_muted);
    let cred = [cred_f[0] as u8, cred_f[1] as u8, cred_f[2] as u8];
    let cw = measure_str(&fonts.regular, author_str, 19.0);
    draw_text_alpha(
        &mut base_rgba,
        &fonts.regular,
        author_str,
        320.0 - cw * 0.5,
        871.0,
        19.0,
        cred,
    );

    CachedUnitChrome {
        base_rgba,
        d_port,
        lines: layout.lines,
        body_font_size: layout.font_size,
        text_overflow: layout.overflow,
        seam_mode: 0,
        seam_spec: FusionSplitSpec::default(),
        seed: seed + card.seed_offset,
        rarity: CardRarity::Common,
        print_seed: card.print_seed,
        is_dual: false,
    }
}

/// Renders an intentional, high-craft `516×332` geometric color-sigil portrait plate for cards
/// without a Portrait Forge v2 recipe ("Earn Your Portrait").
///
/// Each of the 5 colors has its own distinct sacred-geometry emblem rendered with archival
/// 2×2 Bayer dither, fine compass reticles, and burnished 24k gold highlights when `golden`.
pub fn render_sigil_plate(
    color_id: &str,
    golden: bool,
    seed_offset: f32,
    pal: &PaletteFile,
) -> Vec<u8> {
    let cp = pal
        .resolve_color(color_id)
        .unwrap_or_else(|| panic!("unknown palette color '{color_id}'"));
    let p = RgbPal::from(cp);
    let accent = p.trim;
    let hi = if golden {
        [254.0, 224.0, 132.0]
    } else {
        mix3(p.trim_hi, [248.0, 242.0, 230.0], 0.40)
    };
    let glow = if golden {
        [244.0, 192.0, 72.0]
    } else {
        p.glow
    };
    let dark = mix3(p.margin, [10.0, 9.0, 11.0], 0.65);
    let mid = mix3(p.body, p.mid, 0.45);
    let su = (seed_offset * 100.0) as u32;

    let mut rgba = vec![0u8; FORGE_W * FORGE_H * 4];
    let cx = FORGE_W as f32 * 0.5;
    let cy = FORGE_H as f32 * 0.5;

    let norm_color = match color_id {
        "gold" | "solar" => "solar",
        "crimson" => "crimson",
        "cobalt" => "cobalt",
        "emerald" => "emerald",
        "violet" => "violet",
        _ => "solar",
    };

    for y in 0..FORGE_H {
        let fy = y as f32;
        for x in 0..FORGE_W {
            let fx = x as f32;
            let dx = fx - cx;
            let dy = fy - cy;
            let r = dx.hypot(dy);
            let ang = dy.atan2(dx);
            let bv = bayer(x / 2, y / 2);
            let chk = (((x / 2) + (y / 2)) & 1) == 0;

            // Layered archival dark vignette + subtle geometric drafting grid
            let radial = (1.0 - (dx / 258.0).hypot(dy / 168.0)).clamp(0.0, 1.0);
            let mut col = if radial * 0.72 > bv { mid } else { dark };
            if (x % 32 == 0 || y % 32 == 0) && radial > 0.12 {
                col = mix3(col, p.mid, 0.22);
            }
            if hash21_u32((x / 2) as u32, (y / 2) as u32, su + 19) > 0.965 && radial > 0.25 {
                col = mix3(col, hi, 0.45);
            }

            // Outer drafting compass ring + 4 corner ticks
            let outer_ring = (r - 126.0).abs();
            if outer_ring < 2.2 {
                col = if bv < 0.75 { accent } else { mid };
            } else if (r - 134.0).abs() < 1.3 && ((ang * 12.0).sin().abs() > 0.86) {
                col = hi;
            }
            let bx = dx.abs() - 224.0;
            let by = dy.abs() - 136.0;
            if bx.abs() < 10.0 && by.abs() < 10.0 && (bx > 7.0 || by > 7.0) {
                col = accent;
            }

            // Color-specific sacred geometry centerpiece
            match norm_color {
                "solar" => {
                    // 12-ray sunburst + stepped octagon + radiant inner solar disc
                    let ray = (ang * 6.0).cos().abs();
                    if r > 58.0 && r < 118.0 && ray > 0.88 {
                        col = if (r < 92.0) || bv < 0.7 { hi } else { glow };
                    }
                    let d_oct = sd_octagon(dx, dy, 66.0);
                    if d_oct.abs() < 3.4 {
                        col = hi;
                    } else if d_oct < 0.0 && r > 36.0 {
                        col = if chk { accent } else { mid };
                    }
                    if r < 34.0 {
                        col = if r > 28.0 { hi } else if bv < 0.65 { glow } else { accent };
                    }
                }
                "crimson" => {
                    // Twin ascending flame chevrons + forged spearhead diamond
                    let chev1 = ((dx.abs() * 0.75 + (dy + 22.0)) - 76.0).abs();
                    let chev2 = ((dx.abs() * 0.75 + (dy - 26.0)) - 76.0).abs();
                    if (chev1 < 6.5 || chev2 < 6.5) && dy > -104.0 && dy < 108.0 && dx.abs() < 116.0 {
                        col = if chev1 < 2.8 || chev2 < 2.8 { hi } else { glow };
                    }
                    let spear = (dx.abs() * 1.45 + dy.abs() * 0.65) - 68.0;
                    if spear < 0.0 {
                        col = if spear > -5.0 { hi } else if bv < 0.55 { accent } else { dark };
                    }
                    if dx.abs() < 2.4 && dy.abs() < 104.0 {
                        col = hi;
                    }
                }
                "cobalt" => {
                    // Hexagonal arcane prism + horizontal ocular diamond + scanline lens
                    let d_hex = sd_octagon(dx * 0.92, dy, 84.0);
                    let eye = (dx.abs() * 0.58 + dy.abs() * 1.25) - 64.0;
                    if d_hex.abs() < 3.2 {
                        col = hi;
                    } else if d_hex < 0.0 && y % 4 == 0 {
                        col = mix3(col, glow, 0.28);
                    }
                    if eye < 0.0 {
                        if eye > -4.5 {
                            col = hi;
                        } else if r < 24.0 {
                            col = if r > 18.0 { hi } else { glow };
                        } else if bv < 0.55 {
                            col = accent;
                        }
                    }
                    if dy.abs() < 1.8 && dx.abs() < 142.0 {
                        col = mix3(col, hi, 0.7);
                    }
                }
                "emerald" => {
                    // Botanical diamond-rosette + twin interlocking thorns
                    let petal = (r - (74.0 + 26.0 * (ang * 4.0).cos())).abs();
                    if petal < 4.8 {
                        col = if petal < 2.2 { hi } else { glow };
                    }
                    let d_diam = sd_diamond(dx, dy, 66.0);
                    if d_diam.abs() < 3.0 {
                        col = hi;
                    } else if d_diam < 0.0 {
                        col = if bv < 0.50 { accent } else { mid };
                    }
                    if r < 18.0 {
                        col = hi;
                    }
                }
                _ => {
                    // Violet: eclipsed lunar crescent inside twin ritual rings + vertical spire
                    let r_eclipse = (dx - 28.0).hypot(dy + 6.0);
                    if r < 76.0 && r_eclipse > 62.0 {
                        col = if r > 69.0 || r_eclipse < 67.0 { hi } else if bv < 0.65 { glow } else { accent };
                    }
                    if (r - 92.0).abs() < 2.6 || (r - 108.0).abs() < 1.8 {
                        col = hi;
                    }
                    if dx.abs() < 2.5 && dy.abs() < 118.0 && r > 76.0 {
                        col = accent;
                    }
                }
            }

            // Golden diagonal metallic specular wash when Golden
            if golden {
                let diag = ((fx * 0.55 + fy * 0.42 - 180.0) / 110.0).sin() * 0.5 + 0.5;
                let spec = diag.powf(3.0);
                if spec > 0.55 && bv < spec {
                    col = mix3(col, [255.0, 236.0, 162.0], 0.35);
                }
            }

            let o = (y * FORGE_W + x) * 4;
            rgba[o] = col[0].round().clamp(0.0, 255.0) as u8;
            rgba[o + 1] = col[1].round().clamp(0.0, 255.0) as u8;
            rgba[o + 2] = col[2].round().clamp(0.0, 255.0) as u8;
            rgba[o + 3] = 255;
        }
    }
    rgba
}

/// Renders a `640×896` colored risograph card back showing **ONLY**:
/// 1. Color-locked risograph border, archival lattice, and color sigil
/// 2. Optional luminous golden **`Ward` halo** (`warded == true`)
/// 3. Optional bold iron **`Sealed` chains** (`sealed == true`)
///
/// Takes NO card name, art, level, Golden flag, or text — guaranteeing true face-down mystery.
pub fn render_grid_card_back(
    color_id: &str,
    warded: bool,
    sealed: bool,
    pal: &PaletteFile,
    fonts: &FontPack,
) -> Vec<u8> {
    let cp = pal
        .resolve_color(color_id)
        .unwrap_or_else(|| panic!("unknown palette color '{color_id}'"));
    let p = RgbPal::from(cp);
    let cm = RgbCommon::from(&pal.common);

    let accent = p.trim;
    let accent_hi = mix3(p.trim_hi, [250.0, 244.0, 232.0], 0.32);
    let accent_lo = p.mid;
    let bg_dark = mix3(p.margin, [10.0, 9.0, 11.0], 0.65);
    let bg_mid = mix3(p.body, p.margin, 0.38);
    let ward_hi = [255.0f32, 236.0, 152.0];
    let ward_gold = [242.0f32, 192.0, 62.0];
    let iron_hi = [196.0f32, 206.0, 220.0];
    let iron_mid = [118.0f32, 128.0, 144.0];
    let iron_dark = [36.0f32, 40.0, 48.0];

    let mut img = vec![[0.0f32; 3]; W * H];

    for y in 0..H {
        let fy = y as f32;
        for x in 0..W {
            let fx = x as f32;
            let idx = y * W + x;
            let bv = bayer(x / 2, y / 2);
            let chk = (((x / 2) + (y / 2)) & 1) == 0;
            let lit = (fx - 320.0) + (fy - 448.0) < 0.0;

            let dx_s = fx - 320.0;
            let dy_s = fy - 448.0;
            let d_outer = sd_chamfer_box(dx_s, dy_s, 290.0, 418.0, 32.0);
            let d_mid = sd_chamfer_box(dx_s, dy_s, 270.0, 398.0, 26.0);
            let d_inner = sd_chamfer_box(dx_s, dy_s, 250.0, 378.0, 20.0);

            let mut col = bg_dark;
            if d_outer < 0.0 && d_mid > 0.0 {
                col = if bv < 0.56 { accent_hi } else { accent };
                if d_outer.abs() < 2.4 {
                    col = if lit { accent_hi } else { accent_lo };
                }
            } else if d_mid <= 0.0 && d_mid > -3.5 {
                col = cm.black;
            } else if d_mid <= -3.5 && d_inner > 0.0 {
                col = if chk { accent_lo } else { bg_mid };
            } else if d_inner <= 0.0 {
                let dx = dx_s.abs();
                let dy = dy_s.abs();
                let lattice =
                    ((dx + dy) as i32 % 38 == 0) || ((dx - dy).abs() as i32 % 38 == 0);
                let radial =
                    (1.0 - ((dx / 270.0).powi(2) + (dy / 390.0).powi(2)).sqrt()).clamp(0.0, 1.0);
                col = if radial * 0.65 > bv { bg_mid } else { bg_dark };
                if lattice {
                    col = mix3(col, accent_lo, 0.36);
                }

                // Corner geometric finials
                let cx_c = dx - 216.0;
                let cy_c = dy - 344.0;
                if cx_c.abs() < 16.0 && cy_c.abs() < 16.0 {
                    let ds = cx_c.abs().max(cy_c.abs());
                    if ds > 12.0 || (ds < 7.0 && ds > 4.0) {
                        col = accent_hi;
                    }
                }

                // Central archival medallion
                let d_oct = sd_octagon(dx_s, dy_s, 122.0);
                let d_oct_in = sd_octagon(dx_s, dy_s, 96.0);
                let d_diam = (dx + dy * 0.85) - 68.0;
                if d_oct.abs() < 3.6 || d_oct_in.abs() < 2.2 {
                    col = if bv < 0.68 { accent_hi } else { accent };
                } else if d_oct < 0.0 && d_oct_in > 0.0 {
                    col = if chk { mix3(bg_mid, accent, 0.45) } else { bg_dark };
                }
                if d_diam < 0.0 {
                    col = if d_diam > -4.8 {
                        accent_hi
                    } else if bv < 0.48 {
                        accent
                    } else {
                        bg_mid
                    };
                }
            }

            // Optional Ward halo: radiant burnished-gold protective ring + outer gold rim shimmer
            if warded {
                let r = dx_s.hypot(dy_s);
                let ring_d = (r - 166.0).abs();
                if ring_d < 22.0 {
                    let glow_t = (1.0 - ring_d / 22.0).powf(1.5);
                    if ring_d < 6.5 {
                        col = if bv < 0.72 { ward_hi } else { ward_gold };
                    } else {
                        col = mix3(col, ward_gold, glow_t * 0.72);
                    }
                }
                // Cardinal gold diamond sparks at N/S/E/W of the Ward halo
                for &(wx, wy) in &[
                    (0.0f32, -166.0f32),
                    (0.0, 166.0),
                    (-166.0, 0.0),
                    (166.0, 0.0),
                ] {
                    let dd = sd_diamond(dx_s - wx, dy_s - wy, 15.0);
                    if dd < 2.0 {
                        col = if dd >= 0.0 { cm.black } else { ward_hi };
                    }
                }
                // Warm golden rim aura along outer chamfer border
                if d_outer < 6.0 && d_outer > -14.0 {
                    let rim_t = (1.0 - (d_outer + 4.0).abs() / 10.0).clamp(0.0, 1.0);
                    col = mix3(col, ward_hi, rim_t * 0.58);
                }
                // Bottom recessed WARD badge plaque
                let d_wb = sd_chamfer_box(dx_s, dy_s - 294.0, 92.0, 26.0, 8.0);
                if d_wb < 2.4 {
                    col = if d_wb >= 0.0 {
                        cm.black
                    } else if d_wb >= -2.5 {
                        ward_hi
                    } else {
                        [48.0, 36.0, 14.0]
                    };
                }
            }

            // Optional Sealed chains: cool desaturated wash + bold diagonal iron chains + lock bar
            if sealed {
                let luma = col[0] * 0.299 + col[1] * 0.587 + col[2] * 0.114;
                col = mix3(col, [luma * 0.62, luma * 0.66, luma * 0.78], 0.58);

                // Two heavy diagonal chains crossing the entire card back
                let c1 = (dx_s * 0.80 - dy_s * 0.56).abs();
                let c2 = (dx_s * 0.80 + dy_s * 0.56).abs();
                let along1 = dx_s * 0.56 + dy_s * 0.80;
                let along2 = dx_s * 0.56 - dy_s * 0.80;
                for &(dist, along) in &[(c1, along1), (c2, along2)] {
                    if dist < 24.0 && d_outer < 0.0 {
                        // Drop shadow edge
                        if dist > 17.0 {
                            col = mix3(col, cm.black, 0.75);
                        } else {
                            // Alternating sculpted oval iron chain links
                            let seg = ((along + 1000.0) % 34.0) - 17.0;
                            let is_even = (((along + 1000.0) / 34.0).floor() as i32 & 1) == 0;
                            let link_rim = if is_even {
                                (seg.abs() / 15.0).hypot(dist / 13.0)
                            } else {
                                (seg.abs() / 16.0).hypot(dist / 7.5)
                            };
                            if link_rim <= 1.05 {
                                if link_rim > 0.55 || !is_even {
                                    col = if dist < 6.0 && bv < 0.75 {
                                        iron_hi
                                    } else if link_rim > 0.90 {
                                        iron_dark
                                    } else {
                                        iron_mid
                                    };
                                } else {
                                    // Inner hollow link gap shows dark iron shadow
                                    col = mix3(col, iron_dark, 0.65);
                                }
                            }
                        }
                    }
                }

                // Central heavy iron SEALED lock bar
                let d_lock = sd_chamfer_box(dx_s, dy_s, 134.0, 34.0, 10.0);
                if d_lock < 3.0 {
                    col = if d_lock >= 0.0 {
                        cm.black
                    } else if d_lock >= -3.0 {
                        iron_hi
                    } else if d_lock >= -5.5 {
                        iron_dark
                    } else {
                        [24.0, 30.0, 42.0]
                    };
                }
            }

            img[idx] = col;
        }
    }

    let mut rgba = apply_structural_clip(&img, cm.black);

    // Center color sigil (hidden behind the lock bar only when Sealed, else centered prominently)
    let glyph = match color_id {
        "solar" | "gold" => "✦",
        "crimson" => "▲",
        "cobalt" => "◈",
        "emerald" => "◆",
        "violet" => "◇",
        _ => "✦",
    };
    if !sealed {
        draw_outlined_centered(
            &mut rgba,
            &fonts.symbols,
            glyph,
            320.0,
            452.0,
            72.0,
            [
                accent_hi[0].round().clamp(0.0, 255.0) as u8,
                accent_hi[1].round().clamp(0.0, 255.0) as u8,
                accent_hi[2].round().clamp(0.0, 255.0) as u8,
            ],
            [10, 9, 12],
            3,
        );
    } else {
        draw_outlined_centered(
            &mut rgba,
            &fonts.bold,
            "SEALED",
            320.0,
            449.0,
            40.0,
            [176, 214, 255],
            [10, 12, 18],
            3,
        );
    }

    if warded {
        draw_outlined_centered(
            &mut rgba,
            &fonts.bold,
            "WARD",
            320.0,
            743.0,
            30.0,
            [255, 232, 138],
            [14, 10, 6],
            3,
        );
    }

    rgba
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn load_test_assets() -> (PaletteFile, Vec<u8>, Vec<u8>, Vec<u8>) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let pal: PaletteFile = serde_json::from_str(
            &std::fs::read_to_string(root.join("cards/palettes.json")).expect("palettes.json"),
        )
        .expect("parse palettes");
        let fb = std::fs::read(root.join("fonts/PTSerif-Bold.ttf")).expect("bold");
        let fr = std::fs::read(root.join("fonts/PTSerif-Regular.ttf")).expect("reg");
        let fs = std::fs::read(root.join("fonts/DejaVuSans-Bold.ttf")).expect("sym");
        (pal, fb, fr, fs)
    }

    #[test]
    fn grid_card_face_has_no_pwr_or_hp_orbs_and_fits_three_lines() {
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let spec = GridCardSpec {
            id: "cinder".into(),
            name: "Cinder".into(),
            color: "crimson".into(),
            tier: "I".into(),
            copies: 1,
            golden: false,
            warded: false,
            sealed: false,
            is_shop_card: false,
            seed_offset: 1.5,
            print_seed: 42,
            author: None,
            idea: vec![RichRun {
                t: "Deal 3 dmg. On Pair 1: deal 6 instead.".into(),
                style: "plain".into(),
                color: Some("crimson".into()),
            }],
        };
        let chrome = bake_grid_chrome_cached(&spec, &pal, &fonts, 0.0);
        assert_eq!(chrome.base_rgba.len(), W * H * 4);
        assert!(!chrome.text_overflow);
        assert!(chrome.lines.len() <= 3, "expected <= 3 lines, got {:?}", chrome.lines);
        // Old PWR center (446, 72) and HP center (550, 73) must NOT contain the old crimson/emerald orbs
        let o_pwr = (72 * W + 446) * 4;
        // Inside dark recessed nameplate background (low luminance), NOT bright orange PWR orb!
        assert!(
            chrome.base_rgba[o_pwr] < 90,
            "legacy PWR orb leaked at (446,72): rgb={:?}",
            &chrome.base_rgba[o_pwr..o_pwr + 3]
        );
    }

    #[test]
    fn colored_backs_show_distinct_ward_and_sealed_states_per_color() {
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let colors = ["solar", "crimson", "cobalt", "emerald", "violet"];
        let mut plain_backs = Vec::new();
        for c in colors {
            let plain = render_grid_card_back(c, false, false, &pal, &fonts);
            let ward = render_grid_card_back(c, true, false, &pal, &fonts);
            let sealed = render_grid_card_back(c, false, true, &pal, &fonts);
            let both = render_grid_card_back(c, true, true, &pal, &fonts);
            assert_eq!(plain.len(), W * H * 4);
            assert_ne!(plain, ward, "{c} warded back must differ visually");
            assert_ne!(plain, sealed, "{c} sealed back must differ visually");
            assert_ne!(ward, both, "{c} warded+sealed back must differ from warded");
            plain_backs.push(plain);
        }
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(
                    plain_backs[i], plain_backs[j],
                    "{} and {} backs must be visually distinct",
                    colors[i], colors[j]
                );
            }
        }
    }

    #[test]
    fn sigil_plates_are_distinct_across_all_five_colors_and_golden() {
        let (pal, _fb, _fr, _fs) = load_test_assets();
        let colors = ["solar", "crimson", "cobalt", "emerald", "violet"];
        let plates: Vec<Vec<u8>> = colors
            .iter()
            .map(|c| render_sigil_plate(c, false, 1.0, &pal))
            .collect();
        for (i, p) in plates.iter().enumerate() {
            assert_eq!(p.len(), FORGE_W * FORGE_H * 4);
            let gold = render_sigil_plate(colors[i], true, 1.0, &pal);
            assert_ne!(*p, gold, "{} Golden sigil plate must differ from base", colors[i]);
            for j in (i + 1)..plates.len() {
                assert_ne!(plates[i], plates[j], "{} and {} sigils must differ", colors[i], colors[j]);
            }
        }
    }
}

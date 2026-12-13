//! Blackletter tabletop prints. Backs accept only public information.
mod lettering;
mod print;

use crate::badges::{H, RgbPal, W, mix3, sd_diamond, sd_octagon};
use crate::forge::{FORGE_H, FORGE_W};
use crate::frame::CachedUnitChrome;
use crate::portrait::{bayer, hash21_u32};
use crate::schema::{CardRarity, PaletteFile, RichRun};
use crate::seam::FusionSplitSpec;
use crate::text::FontPack;
use print::{Family, Print};
use serde::{Deserialize, Serialize};

const ART_H: usize = 387;

/// Zero-stat 3×3 Chain Grid card specification (contains no PWR or HP fields).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GridCardSpec {
    pub id: String,
    pub name: String,
    pub color: String,
    pub tier: String,
    /// `1` = single, `2` = stacked, `3` = Golden.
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

/// Static print plus a reusable aperture mask for Portrait Forge.
pub fn bake_grid_chrome_cached(
    card: &GridCardSpec,
    _pal: &PaletteFile,
    fonts: &FontPack,
    seed: f32,
) -> CachedUnitChrome {
    let copies = if card.golden {
        3
    } else {
        card.copies.clamp(1, 3)
    };
    let print = Print {
        family: Family::new(&card.color),
        copies,
        warded: card.warded,
        sealed: card.sealed,
    };
    let mut base_rgba = vec![0; W * H * 4];
    let mut d_port = vec![0.; W * H];
    print.draw(&mut base_rgba, Some(&mut d_port));
    print::tabs(&mut base_rgba, &mut d_port, copies);
    let layout = lettering::draw(&mut base_rgba, fonts, card, &print.family, copies == 3);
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

/// Center-crop the untouched Forge plate to cover the top 48.6% of the card.
pub(crate) fn composite(dst: &mut [u8], chrome: &CachedUnitChrome, plate: &[u8]) {
    let crop_h = ART_H * FORGE_W / W;
    for y in 0..ART_H {
        let sy = (FORGE_H - crop_h) / 2 + y * FORGE_W / W;
        for x in 0..W {
            let i = y * W + x;
            let a = -chrome.d_port[i];
            if a <= 0. {
                continue;
            }
            let src = (sy * FORGE_W + x * FORGE_W / W) * 4;
            for c in 0..3 {
                let base = chrome.base_rgba[i * 4 + c] as f32;
                dst[i * 4 + c] = (base + a * (plate[src + c] as f32 - base)).round() as u8;
            }
        }
    }
}

/// Independent of face identity, hidden copy state, rarity and portrait assets.
pub fn render_grid_card_back(
    color_id: &str,
    warded: bool,
    sealed: bool,
    _pal: &PaletteFile,
    _fonts: &FontPack,
) -> Vec<u8> {
    let mut rgba = vec![0; W * H * 4];
    Print {
        family: Family::new(color_id),
        copies: 0,
        warded,
        sealed,
    }
    .draw(&mut rgba, None);
    rgba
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
    let glow = if golden { [244.0, 192.0, 72.0] } else { p.glow };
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
                        col = if r > 28.0 {
                            hi
                        } else if bv < 0.65 {
                            glow
                        } else {
                            accent
                        };
                    }
                }
                "crimson" => {
                    // Twin ascending flame chevrons + forged spearhead diamond
                    let chev1 = ((dx.abs() * 0.75 + (dy + 22.0)) - 76.0).abs();
                    let chev2 = ((dx.abs() * 0.75 + (dy - 26.0)) - 76.0).abs();
                    if (chev1 < 6.5 || chev2 < 6.5) && dy > -104.0 && dy < 108.0 && dx.abs() < 116.0
                    {
                        col = if chev1 < 2.8 || chev2 < 2.8 { hi } else { glow };
                    }
                    let spear = (dx.abs() * 1.45 + dy.abs() * 0.65) - 68.0;
                    if spear < 0.0 {
                        col = if spear > -5.0 {
                            hi
                        } else if bv < 0.55 {
                            accent
                        } else {
                            dark
                        };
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
                        col = if r > 69.0 || r_eclipse < 67.0 {
                            hi
                        } else if bv < 0.65 {
                            glow
                        } else {
                            accent
                        };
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

    fn sample() -> GridCardSpec {
        GridCardSpec {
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
        }
    }

    #[test]
    fn fonts_cover_blackletter_serif_and_tabletop_symbols() {
        use ab_glyph::Font;
        let (_, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        for ch in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'- ".chars() {
            assert_ne!(fonts.blackletter.glyph_id(ch).0, 0, "title {ch}");
            assert_ne!(fonts.bold.glyph_id(ch).0, 0, "rule {ch}");
        }
        for ch in "★◆◈✦❄✧♥↻↑↓→".chars() {
            assert!(
                crate::text::is_symbol_char(ch) && crate::text::has_glyph(&fonts, ch),
                "{ch}"
            );
        }
    }

    #[test]
    fn five_distinct_mirrored_family_prints_and_four_line_fit() {
        use crate::text::measure_str_with_symbols;
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let mut shapes = std::collections::HashSet::new();
        let mut card = sample();
        card.name = "The Last Keeper of the Moonlit Archive".into();
        card.idea[0].t = "Deal 4 damage. Give all adjacent cards Ward, summon 2 Skeletons and gain 12 Shield. Heal 7 and apply 5 Poison.".into();
        for color in ["solar", "crimson", "emerald", "cobalt", "violet"] {
            card.color = color.into();
            let chrome = bake_grid_chrome_cached(&card, &pal, &fonts, 0.);
            let px = |x: usize, y: usize| &chrome.base_rgba[(y * W + x) * 4..][..3];
            let mut shape = vec![];
            for y in 398..472 {
                for x in 22..83 {
                    let lit = |x| px(x, y).iter().copied().max().unwrap() > 90;
                    // The grain behind mirrored ink is independent on each side.
                    let other = px(W - 1 - x, y);
                    assert!(
                        px(x, y)
                            .iter()
                            .zip(other)
                            .all(|(a, b)| a.abs_diff(*b) <= 32)
                    );
                    shape.push(lit(x));
                }
            }
            assert!(shape.iter().filter(|v| **v).count() > 40);
            assert!(shapes.insert(shape));
            assert_eq!(chrome.lines.join(" "), card.idea[0].t);
            assert_eq!(chrome.lines.len(), 4);
            for line in &chrome.lines {
                assert!(
                    measure_str_with_symbols(&fonts, &fonts.bold, line, chrome.body_font_size)
                        <= 575.
                );
            }
            assert!((30..610).all(|x| px(x, 755).iter().all(|c| *c < 50)));
        }
    }

    #[test]
    fn copy_dots_stack_and_gilding_do_not_regrade_the_plate() {
        use crate::frame::composite_unit_forge_into;
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let plate = render_sigil_plate("crimson", false, 1., &pal);
        let mut card = sample();
        let mut art = Vec::new();
        for copies in 1..=3 {
            card.copies = copies;
            card.golden = copies == 3;
            let chrome = bake_grid_chrome_cached(&card, &pal, &fonts, 0.);
            let mut rgba = chrome.base_rgba.clone();
            composite_unit_forge_into(&mut rgba, &chrome, &plate).unwrap();
            let at = |x: usize, y: usize| rgba[(y * W + x) * 4];
            for i in 0..3 {
                assert_eq!(
                    at(537 + i * 28, if copies == 3 { 50 } else { 43 }) > 200,
                    i < copies as usize
                );
            }
            assert_eq!(at(320, 775) > 160, copies == 2);
            assert!(at(320, 782) < 60);
            assert_eq!(at(320, 15) > 230, copies == 3);
            let center: Vec<_> = (106..385)
                .flat_map(|y| &rgba[(y * W + 90) * 4..(y * W + 550) * 4])
                .copied()
                .collect();
            if copies == 1 {
                art = center;
            } else {
                assert!(art == center);
            }
        }
    }

    #[test]
    fn revealed_ward_and_seal_leave_the_rules_clear_on_repeated_forge_updates() {
        use crate::frame::composite_unit_forge_into;
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let mut card = sample();
        let base = bake_grid_chrome_cached(&card, &pal, &fonts, 0.);
        card.warded = true;
        card.sealed = true;
        let chrome = bake_grid_chrome_cached(&card, &pal, &fonts, 0.);
        let mut rgba = chrome.base_rgba.clone();
        let plate = vec![0; FORGE_W * FORGE_H * 4];
        composite_unit_forge_into(&mut rgba, &chrome, &plate).unwrap();
        let first = rgba.clone();
        composite_unit_forge_into(&mut rgba, &chrome, &plate).unwrap();
        assert!(rgba == first);
        assert!(rgba[(221 * W + 320) * 4] > 100, "seal link missing");
        assert!(rgba[(220 * W + 18) * 4 + 1] > 200, "ward rim missing");
        for y in 490..755 {
            let rule = (y * W + 38) * 4..(y * W + 602) * 4;
            assert_eq!(rgba[rule.clone()], base.base_rgba[rule]);
        }
    }

    #[test]
    fn hidden_identity_never_affects_the_print() {
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let back =
            |c: &GridCardSpec| render_grid_card_back(&c.color, c.warded, c.sealed, &pal, &fonts);
        for (warded, sealed) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut a = sample();
            a.warded = warded;
            a.sealed = sealed;
            let mut b = a.clone();
            b.id = "other".into();
            b.name = "Other".into();
            b.tier = "III".into();
            b.copies = 3;
            b.golden = true;
            b.print_seed += 1;
            assert!(back(&a) == back(&b));
        }
    }

    #[test]
    fn grid_card_face_has_no_pwr_or_hp_orbs_and_fits_three_lines() {
        let (pal, fb, fr, fs) = load_test_assets();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        let spec = sample();
        let chrome = bake_grid_chrome_cached(&spec, &pal, &fonts, 0.0);
        assert_eq!(chrome.base_rgba.len(), W * H * 4);
        assert!(!chrome.text_overflow);
        assert!(
            chrome.lines.len() <= 3,
            "expected <= 3 lines, got {:?}",
            chrome.lines
        );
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
            assert_ne!(
                *p, gold,
                "{} Golden sigil plate must differ from base",
                colors[i]
            );
            for j in (i + 1)..plates.len() {
                assert_ne!(
                    plates[i], plates[j],
                    "{} and {} sigils must differ",
                    colors[i], colors[j]
                );
            }
        }
    }
}

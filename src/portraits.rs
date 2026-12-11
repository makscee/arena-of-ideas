//! Verification suite for 3×3 Chain Grid card chrome, progressive Portrait Forge / geometric
//! sigil art, colored risograph card backs, and `≤ 3`-line PT Serif typography (`makscee/games#53`).

#[cfg(test)]
mod tests {
    use std::path::Path;

    use arena_card_render::badges::{H, W};
    use arena_card_render::frame::composite_unit_forge_into;
    use arena_card_render::grid::{
        bake_grid_chrome_cached, render_grid_card_back, render_sigil_plate,
    };
    use arena_card_render::schema::PaletteFile;
    use arena_card_render::seam::{FusionSeam, FusionSplitSpec};
    use arena_card_render::text::{FontPack, has_glyph, is_symbol_char};

    use crate::card_ui::{CardArtEngine, build_grid_card_spec};
    use crate::grid_cards::{GridCatalog, GridColor};

    fn load_palettes() -> PaletteFile {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cards");
        serde_json::from_str(
            &std::fs::read_to_string(root.join("palettes.json")).expect("read palettes.json"),
        )
        .expect("parse palettes.json")
    }

    #[test]
    fn every_starter_grid_card_base_and_golden_renders_cleanly_within_three_lines() {
        let engine = CardArtEngine::load_default();
        let fonts = engine.fonts();
        let catalog = GridCatalog::starter();
        assert_eq!(catalog.cards.len(), 28, "27 starter cards + Skeleton token");

        let mut forged_count = 0usize;
        let mut sigil_count = 0usize;

        for def in &catalog.cards {
            if let Some(key) = def.portrait_recipe.as_deref() {
                assert!(
                    engine.forge_chain_for(key).is_some(),
                    "card '{}' references portrait_recipe '{}' missing from forge_recipes.json",
                    def.id,
                    key
                );
                forged_count += 1;
            } else {
                sigil_count += 1;
            }

            for copies in [1u8, 2u8, 3u8] {
                let spec = build_grid_card_spec(def, copies, false, false);
                let chrome = bake_grid_chrome_cached(&spec, &engine.palettes, &fonts, 0.0);
                assert_eq!(chrome.base_rgba.len(), W * H * 4);
                assert_eq!(
                    chrome.base_rgba[3], 0,
                    "top-left rounded corner must be clipped transparent for {}",
                    def.id
                );
                assert!(
                    !chrome.text_overflow,
                    "card '{}' (copies={copies}) overflowed Idea box: lines={:?}, font={}",
                    def.id, chrome.lines, chrome.body_font_size
                );
                assert!(
                    chrome.lines.len() <= 3,
                    "card '{}' (copies={copies}) exceeded 3 lines ({}): {:?}",
                    def.id,
                    chrome.lines.len(),
                    chrome.lines
                );
                // Verify zero tofu glyphs in card name & printed copy
                for ch in def.name.chars().chain(def.printed_copy(copies >= 3).chars()) {
                    if ch.is_whitespace() {
                        continue;
                    }
                    assert!(
                        has_glyph(&fonts, ch),
                        "card '{}' contains glyph '{ch}' (U+{:04X}) missing from fonts",
                        def.id,
                        ch as u32
                    );
                }

                // Composite sigil plate cleanly onto chrome
                let mut rgba = chrome.base_rgba.clone();
                let plate = render_sigil_plate(
                    def.color.id(),
                    copies >= 3,
                    spec.seed_offset,
                    &engine.palettes,
                );
                composite_unit_forge_into(&mut rgba, &chrome, &plate)
                    .expect("composite sigil plate");
            }
        }

        assert!(forged_count >= 20, "expected >= 20 Portrait Forge recipes reused, got {forged_count}");
        assert!(sigil_count >= 5, "expected >= 5 geometric sigil fallback cards, got {sigil_count}");
    }

    #[test]
    fn colored_backs_hide_identity_and_render_ward_and_sealed_states() {
        let engine = CardArtEngine::load_default();
        let fonts = engine.fonts();
        let colors = [
            GridColor::Solar,
            GridColor::Crimson,
            GridColor::Cobalt,
            GridColor::Emerald,
            GridColor::Violet,
        ];
        let mut plains = Vec::new();
        for c in colors {
            let plain = render_grid_card_back(c.id(), false, false, &engine.palettes, &fonts);
            let ward = render_grid_card_back(c.id(), true, false, &engine.palettes, &fonts);
            let sealed = render_grid_card_back(c.id(), false, true, &engine.palettes, &fonts);
            let both = render_grid_card_back(c.id(), true, true, &engine.palettes, &fonts);
            assert_eq!(plain.len(), W * H * 4);
            assert_eq!(plain[3], 0, "rounded corner clipped transparent");
            assert_ne!(plain, ward, "{c:?} Ward halo must change back visibly");
            assert_ne!(plain, sealed, "{c:?} Sealed chains must change back visibly");
            assert_ne!(ward, both, "{c:?} Ward+Sealed must differ from Ward alone");
            plains.push(plain);
        }
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(plains[i], plains[j], "every color back must be distinct");
            }
        }
    }

    #[test]
    fn symbol_chars_all_have_real_glyphs_zero_tofu() {
        let fonts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
        let fb = std::fs::read(fonts_dir.join("PTSerif-Bold.ttf")).unwrap();
        let fr = std::fs::read(fonts_dir.join("PTSerif-Regular.ttf")).unwrap();
        let fs = std::fs::read(fonts_dir.join("DejaVuSans-Bold.ttf")).unwrap();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();
        for ch in ['◈', '✦', '★', '☆', '◆', '◇', '↳', '▲', '▼', '◀', '▶', '→'] {
            assert!(is_symbol_char(ch), "expected '{ch}' in is_symbol_char");
            assert!(
                has_glyph(&fonts, ch),
                "glyph '{ch}' missing from DejaVuSans-Bold (would render tofu box)"
            );
        }
    }

    #[test]
    fn fusion_seam_splits_cleanly_at_every_angle() {
        let _pal = load_palettes();
        for deg in (0..360).step_by(15) {
            let seam = FusionSeam::new(FusionSplitSpec {
                angle_deg: deg as f32,
                jag_amp: 12.0,
                step_px: 16.0,
                seed: 404,
            });
            let mut side1 = 0usize;
            let mut total = 0usize;
            for y in (136..468).step_by(4) {
                for x in (62..578).step_by(4) {
                    side1 += seam.side_at_card(x as f32, y as f32) as usize;
                    total += 1;
                }
            }
            let ratio = side1 as f32 / total as f32;
            assert!(
                (0.42..=0.58).contains(&ratio),
                "angle {deg}° unbalanced portrait split: {ratio:.3}"
            );
        }
    }
}

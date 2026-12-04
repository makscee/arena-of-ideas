//! Verification suite for `assets/cards/recipes.json` and `arena_card_render`:
//! 1. Every Foundation card, token, and aura has a valid linted `PortraitRecipe`.
//! 2. Every recipe passes a 30fps temporal continuity audit (catches frame-1 snaps,
//!    teleporting particles, and bounding-box jerks before they reach the tabletop).
//! 3. Arbitrary-angle `FusionSeam` invariants hold across all `0°..360°`.
//! 4. Full 640×896 Unit, Fusion, and Aura renders succeed with clean alpha clipping.

#[cfg(test)]
mod tests {
    use std::path::Path;

    use arena_card_render::aura::render_aura_card_recipe;
    use arena_card_render::badges::{H, W};
    use arena_card_render::frame::render_unit_card_recipe;
    use arena_card_render::portrait_v2::render_portrait_v2_full;
    use arena_card_render::recipe::lint_recipe;
    use arena_card_render::schema::{AuraCardSpec, PaletteFile, RichRun, UnitCardSpec};
    use arena_card_render::seam::{FusionSeam, FusionSplitSpec};
    use arena_card_render::text::FontPack;

    use crate::card_ui::RecipeCatalog;
    use crate::cards::{AURAS, TOKENS, starter_cards, token_card};

    fn load_palettes_and_recipes() -> (PaletteFile, RecipeCatalog) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cards");
        let pal: PaletteFile = serde_json::from_str(
            &std::fs::read_to_string(root.join("palettes.json")).expect("read palettes.json"),
        )
        .expect("parse palettes.json");
        let cat: RecipeCatalog = serde_json::from_str(
            &std::fs::read_to_string(root.join("recipes.json")).expect("read recipes.json"),
        )
        .expect("parse recipes.json");
        (pal, cat)
    }

    #[test]
    fn every_card_token_and_aura_recipe_lints_cleanly() {
        let (_pal, cat) = load_palettes_and_recipes();
        for c in starter_cards().into_iter().chain(TOKENS.map(token_card)) {
            let rec = cat
                .cards
                .get(c.recipe_id)
                .unwrap_or_else(|| panic!("missing recipe '{}' for {}", c.recipe_id, c.name));
            lint_recipe(rec)
                .unwrap_or_else(|e| panic!("recipe '{}' failed lint: {}", c.recipe_id, e.join("; ")));
        }
        for a in AURAS {
            let id = a.name.to_lowercase();
            let rec = cat
                .auras
                .get(&id)
                .unwrap_or_else(|| panic!("missing aura recipe '{id}'"));
            lint_recipe(rec)
                .unwrap_or_else(|e| panic!("aura recipe '{id}' failed lint: {}", e.join("; ")));
        }
    }

    #[test]
    fn all_recipes_pass_30fps_temporal_smoothness_audit() {
        let (pal, cat) = load_palettes_and_recipes();
        let (w, h) = (172usize, 110usize);
        // Check 31 frames over 1.0s at 30fps (catches t=0 snaps, centroid teleports, strobe jumps)
        let n_frames = 31usize;

        let mut checks: Vec<(String, String, &arena_card_render::recipe::PortraitRecipe)> = Vec::new();
        for c in starter_cards().into_iter().chain(TOKENS.map(token_card)) {
            let rec = &cat.cards[c.recipe_id];
            checks.push((c.recipe_id.to_string(), c.primary.id().to_string(), rec));
        }
        for a in AURAS {
            let id = a.name.to_lowercase();
            let rec = &cat.auras[&id];
            checks.push((format!("aura:{id}"), a.color.id().to_string(), rec));
        }

        for (label, color_id, rec) in checks {
            let cp = &pal.colors[&color_id];
            let mut prev: Option<Vec<[f32; 3]>> = None;
            let mut prev_cen: Option<(f32, f32)> = None;
            let mut max_chg = 0.0f32;
            let mut t0_jump = 0.0f32;
            let mut max_cen = 0.0f32;

            for k in 0..n_frames {
                let t = k as f32 / 30.0;
                let cur = render_portrait_v2_full(rec, w, h, cp, None, 0, [0.0, 0.0], t, 6);
                let (mut sx, mut sy, mut sw) = (0.0f32, 0.0f32, 0.0f32);
                for y in 0..h {
                    for x in 0..w {
                        let c = cur[y * w + x];
                        let l = (c[0] + c[1] + c[2]) / 3.0;
                        if l > 28.0 {
                            sx += x as f32 * l;
                            sy += y as f32 * l;
                            sw += l;
                        }
                    }
                }
                let cen = if sw > 1.0 {
                    (sx / sw, sy / sw)
                } else {
                    (w as f32 * 0.5, h as f32 * 0.5)
                };
                if let Some(p) = &prev {
                    let chg = p
                        .iter()
                        .zip(cur.iter())
                        .filter(|(a, b)| {
                            (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() > 22.0
                        })
                        .count();
                    let pct = 100.0 * chg as f32 / (w * h) as f32;
                    if k == 1 {
                        t0_jump = pct;
                    }
                    max_chg = max_chg.max(pct);
                }
                if let Some(pc) = prev_cen {
                    max_cen = max_cen.max((cen.0 - pc.0).hypot(cen.1 - pc.1));
                }
                prev = Some(cur);
                prev_cen = Some(cen);
            }

            assert!(
                t0_jump <= 6.0 && max_chg <= 7.5 && max_cen <= 1.9,
                "Recipe '{label}' failed 30fps smoothness: t0_jump={t0_jump:.2}%, max_chg={max_chg:.2}%, max_cen={max_cen:.2}px"
            );
        }
    }

    #[test]
    fn fusion_seam_splits_cleanly_at_every_angle() {
        for deg in (0..360).step_by(15) {
            let seam = FusionSeam::new(FusionSplitSpec {
                angle_deg: deg as f32,
                jag_amp: 12.0,
                step_px: 16.0,
                seed: 404,
            });
            // Aperture split should stay close to 50/50 at every angle (anchored at portrait center 320, 302)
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
            // Tier octagon split must also be balanced (~50/50) around (320, 506)
            let mut tier1 = 0usize;
            let mut tier_tot = 0usize;
            for y in (476..536).step_by(2) {
                for x in (290..350).step_by(2) {
                    tier1 += seam.tier_side(x as f32, y as f32).0 as usize;
                    tier_tot += 1;
                }
            }
            let tr = tier1 as f32 / tier_tot as f32;
            assert!(
                (0.40..=0.60).contains(&tr),
                "angle {deg}° unbalanced tier split: {tr:.3}"
            );
        }
    }

    #[test]
    fn unit_fusion_and_aura_full_card_render_smoke() {
        let (pal, cat) = load_palettes_and_recipes();
        let fonts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
        let fb = std::fs::read(fonts_dir.join("PTSerif-Bold.ttf")).unwrap();
        let fr = std::fs::read(fonts_dir.join("PTSerif-Regular.ttf")).unwrap();
        let fs = std::fs::read(fonts_dir.join("DejaVuSans-Bold.ttf")).unwrap();
        let fonts = FontPack::from_bytes(&fb, &fr, &fs).unwrap();

        let unit = UnitCardSpec {
            id: "knight".into(),
            name: "Knight".into(),
            color: "gold".into(),
            secondary: None,
            lineage: None,
            tier: "I".into(),
            pwr: 1,
            hp: 2,
            pwr_buffed: true,
            author: Some("by @maks".into()),
            portrait: "knight".into(),
            seed_offset: 1.7,
            default_seam: 0,
            seam_angle_deg: None,
            idea: vec![RichRun {
                t: "Start of battle: Add ◈ SHIELD ×2 to my lane.".into(),
                style: "plain".into(),
                color: None,
            }],
        };
        let rgba = render_unit_card_recipe(&unit, &cat.cards["knight"], &pal, &fonts, [0.0, 0.0]).unwrap();
        assert_eq!(rgba.len(), W * H * 4);
        assert_eq!(rgba[3], 0, "top-left rounded corner must be clipped transparent");

        let fusion = UnitCardSpec {
            id: "pack_leader".into(),
            name: "Pack Leader".into(),
            color: "emerald".into(),
            secondary: Some("crimson".into()),
            lineage: Some(["BEASTMASTER".into(), "DUAL WIELDER".into()]),
            tier: "III".into(),
            pwr: 1,
            hp: 3,
            pwr_buffed: false,
            author: Some("by @maks".into()),
            portrait: "pack_leader".into(),
            seed_offset: 21.8,
            default_seam: 1,
            seam_angle_deg: Some(28.0),
            idea: vec![RichRun {
                t: "Start of rounds 1–3: Summon a 1/1 Wolf in front of me.".into(),
                style: "plain".into(),
                color: None,
            }],
        };
        let frgba = render_unit_card_recipe(&fusion, &cat.cards["pack_leader"], &pal, &fonts, [0.0, 0.0]).unwrap();
        assert_eq!(frgba.len(), W * H * 4);

        let t4_fusion = UnitCardSpec {
            id: "soulwarden".into(),
            name: "Soulwarden".into(),
            color: "gold".into(),
            secondary: Some("violet".into()),
            lineage: Some(["PALADIN".into(), "VAMPIRE".into()]),
            tier: "IV".into(),
            pwr: 6,
            hp: 10,
            pwr_buffed: false,
            author: Some("by @maks".into()),
            portrait: "soulwarden".into(),
            seed_offset: 37.5,
            default_seam: 1,
            seam_angle_deg: Some(32.0),
            idea: vec![RichRun {
                t: "Start of battle: Add ◈ SHIELD ×3 here. Any friendly ◈ SHIELD block (1/turn): Steal 2 enemy HP.".into(),
                style: "plain".into(),
                color: None,
            }],
        };
        let t4rgba = render_unit_card_recipe(&t4_fusion, &cat.cards["soulwarden"], &pal, &fonts, [0.0, 0.0]).unwrap();
        assert_eq!(t4rgba.len(), W * H * 4);

        let aura = AuraCardSpec {
            id: "shield".into(),
            name: "SHIELD".into(),
            glyph: "◈".into(),
            scope: "LANE AURA".into(),
            badge: "×2".into(),
            color: "gold".into(),
            portrait: "shield".into(),
            seed_offset: 0.0,
            subline: Some("PERMANENT · STACKS".into()),
            idea: vec![RichRun {
                t: "Blocks the next strike on a unit in this lane.".into(),
                style: "plain".into(),
                color: None,
            }],
        };
        let argba = render_aura_card_recipe(&aura, &cat.auras["shield"], &pal, &fonts, [0.0, 0.0]).unwrap();
        assert_eq!(argba.len(), W * H * 4);
    }
}

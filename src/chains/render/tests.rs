use super::*;
use ab_glyph::{Font as AbFont, FontRef};
use std::collections::HashSet;

#[test]
fn one_print_per_card() {
    let mut scans = HashSet::new();
    let mut images = HashSet::new();
    let claims = include_str!("../../../art/SOURCES.md");
    let archive: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../art/portraits.json")).unwrap();
    for def in roster() {
        let id = def.id;
        let row = claims
            .lines()
            .find(|line| line.starts_with(&format!("| `{id:?}` |")))
            .unwrap();
        let url = row.split_once("](").unwrap().1.split_once(") |").unwrap().0;
        assert!(scans.insert(url), "{id:?}");
        if let Some(old) = archive.iter().find(|a| a["url"] == url) {
            assert_eq!(old["id"], def.name.to_lowercase().replace(' ', "_"));
        }
        let bytes = std::fs::read(format!("assets/chains/{id:?}.png")).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((frame.width, frame.height), (388, 248));
        assert!(images.insert(pixels), "{id:?}");
    }
}

fn text(id: Id, v: u32) -> String {
    face::rule(id, v)
        .into_iter()
        .map(|(s, _)| s)
        .collect::<String>()
        .replace('\n', " ")
}

#[test]
fn only_resolve_the_current_cards_value() {
    use Id::*;
    for def in roster() {
        let want = if matches!(def.id, Alchemist | Overdrive | Squire | Parasite) {
            def.rule.to_owned()
        } else {
            def.rule.replace("twice V", "246").replace('V', "123")
        };
        assert_eq!(text(def.id, 123), want, "{:?}", def.id);
    }
    assert_eq!(text(Curse, 0), "Give Opposite −0.");
    assert_eq!(text(Hollow, 999), "Deal 999, plus 999 per empty neighbor.");
    assert_eq!(text(Shunt, 999), "Spend ≤999 Charge for 2 Shield each.");
}

#[test]
fn value_scaled_numbers_are_distinct_from_fixed_costs() {
    // Barrier: "Spend 3 Mana. Gain twice V Shield."
    let barrier = rule_styled(Id::Barrier, 2);
    assert!(
        barrier
            .iter()
            .any(|(s, t)| s.contains("3 Mana") && *t == RuleTone::FixedCost),
        "Barrier fixed cost should be FixedCost: {barrier:?}"
    );
    assert!(
        barrier
            .iter()
            .any(|(s, t)| s.contains("4 Shield") && *t == RuleTone::Scaled),
        "Barrier scaled output should be Scaled: {barrier:?}"
    );

    // Bolt: "Spend ½ Mana, round up. Deal V + spent."
    let bolt = rule_styled(Id::Bolt, 2);
    assert!(
        bolt.iter()
            .any(|(s, t)| s.contains("½ Mana") && *t == RuleTone::FixedCost),
        "Bolt fixed cost should be FixedCost: {bolt:?}"
    );
    assert!(
        bolt.iter()
            .any(|(s, t)| s.contains('2') && *t == RuleTone::Scaled),
        "Bolt V output should be Scaled: {bolt:?}"
    );

    // Scout: "First: Deal V damage. Gain 1 Mana."
    let scout = rule_styled(Id::Scout, 1);
    assert!(
        scout
            .iter()
            .any(|(s, t)| s.contains("1 damage") && *t == RuleTone::Scaled),
        "Scout V damage should be Scaled: {scout:?}"
    );
    assert!(
        scout
            .iter()
            .any(|(s, t)| s.trim() == "1" && *t == RuleTone::Fixed),
        "Scout fixed 1 Mana should be Fixed: {scout:?}"
    );

    // Distinct colors between Scaled and FixedCost for every family.
    for def in roster() {
        assert_ne!(
            tone_color(def.id, RuleTone::Scaled),
            tone_color(def.id, RuleTone::FixedCost),
            "{:?}",
            def.id
        );
    }
}

#[test]
fn all_ordered_faces_fit_and_have_all_glyphs() {
    let rule_bytes = std::fs::read("assets/chains/BarlowSemiCondensed-Medium.ttf").unwrap();
    let title_bytes = std::fs::read("assets/fonts/UnifrakturCook-Bold.ttf").unwrap();
    let serif_bytes = std::fs::read("assets/fonts/PTSerif-Bold.ttf").unwrap();
    let val_bytes = std::fs::read("assets/chains/Jersey10-Regular.ttf").unwrap();
    let sym_bytes = std::fs::read("assets/fonts/DejaVuSans-Bold.ttf").unwrap();

    let rule_font = FontRef::try_from_slice(&rule_bytes).unwrap();
    let title_font = FontRef::try_from_slice(&title_bytes).unwrap();
    let serif_font = FontRef::try_from_slice(&serif_bytes).unwrap();
    let val_font = FontRef::try_from_slice(&val_bytes).unwrap();
    let sym_font = FontRef::try_from_slice(&sym_bytes).unwrap();

    let has_glyph = |f: &FontRef, fb: &FontRef, text: &str| {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .all(|c| f.glyph_id(c).0 != 0 || fb.glyph_id(c).0 != 0)
    };

    for def in roster() {
        assert!(has_glyph(&title_font, &serif_font, def.name), "{}", def.name);
        assert!(
            has_glyph(&serif_font, &sym_font, &format!("+ {}", def.name)),
            "{}",
            def.name
        );
        for value in [0, 2, 88, 999, 9999, u32::MAX] {
            let spans = rule_styled(def.id, value);
            for (part, _) in &spans {
                assert!(
                    has_glyph(&rule_font, &sym_font, part),
                    "missing glyph in {part:?} for {:?}",
                    def.id
                );
            }
            // Unfused rule box (176 × 93 design px)
            let (sz, leading, lines) =
                card_tex::fit_rule_lines(def.id, value, &rule_font, &sym_font, 176.0, 93.0, 19.5, 14.5);
            assert!(sz >= 14.5);
            assert!(
                lines.len() as f32 * leading <= 93.5,
                "unfused overflow {:?} v={value}: {} lines",
                def.id,
                lines.len()
            );
            // Fused receiver/donor rule box (176 × 39 design px)
            let (fsz, fleading, flines) =
                card_tex::fit_rule_lines(def.id, value, &rule_font, &sym_font, 176.0, 39.0, 16.0, 12.0);
            assert!(fsz >= 12.0);
            assert!(
                flines.len() as f32 * fleading <= 39.5,
                "fused overflow {:?} v={value}: {} lines @ {fsz}",
                def.id,
                flines.len()
            );
        }
        assert!(has_glyph(&val_font, &sym_font, "V 9999"));
    }
}

#[test]
fn card_tex_renders_crisp_normal_fused_and_large_value_faces() {
    let cache = card_tex::CardTexCache::load_for_test();
    let well = Card::new(Id::Well, Direction::Right);
    let fused = Card {
        id: Id::Well,
        donor: Some(Id::Bolt),
        value: 2,
        dir: Direction::Right,
    };
    let huge = Card {
        id: Id::Barrier,
        donor: None,
        value: 4096,
        dir: Direction::Up,
    };

    let well_rgba = cache.render_face_rgba(well, false);
    let fused_rgba = cache.render_face_rgba(fused, false);
    let huge_rgba = cache.render_face_rgba(huge, true);

    assert_eq!(well_rgba.len(), card_tex::TEX_W * card_tex::TEX_H * 4);
    assert_eq!(fused_rgba.len(), card_tex::TEX_W * card_tex::TEX_H * 4);
    assert_eq!(huge_rgba.len(), card_tex::TEX_W * card_tex::TEX_H * 4);

    // Outer rounded corners are transparent (`alpha == 0`) while card interior is opaque.
    assert_eq!(well_rgba[3], 0);
    let mid_idx = ((card_tex::TEX_H / 2) * card_tex::TEX_W + (card_tex::TEX_W / 2)) * 4;
    assert_eq!(well_rgba[mid_idx + 3], 255);

    // Fused card differs in the donor nameplate divider band (y = 216..233 design px → 648..699 tex px).
    let band = (648 * card_tex::TEX_W * 4)..(699 * card_tex::TEX_W * 4);
    assert_ne!(well_rgba[band.clone()], fused_rgba[band]);
}

#[test]
fn relief_depth_maps_cover_all_48_engravings() {
    for def in roster() {
        let bytes = std::fs::read(format!("assets/chains/{:?}.png", def.id)).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        let raw = &pixels[..info.buffer_size()];
        let rgba: Vec<u8> = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => raw
                .chunks_exact(3)
                .flat_map(|c| [c[0], c[1], c[2], 255])
                .collect(),
            other => panic!("unexpected color type {other:?}"),
        };
        let relief = depth::build_relief_rgba(&rgba, info.width as usize, info.height as usize);
        assert_eq!(relief.len(), info.width as usize * info.height as usize * 4);
        let (mut lo, mut hi) = (255u8, 0u8);
        for px in relief.chunks_exact(4) {
            lo = lo.min(px[0]);
            hi = hi.max(px[0]);
            assert_eq!(px[3], 255);
        }
        assert!(
            hi.saturating_sub(lo) >= 120,
            "relief height range too flat for {:?}: {lo}..{hi}",
            def.id
        );
    }
}

#[test]
fn wave3_scene_primitives_and_non_overlapping_deltas() {
    let mut scene = Scene::default();
    let a = square(false, 4);
    let b = square(false, 5);
    ChainCardFace {
        card: Card::new(Id::Well, Direction::Right),
        active: true,
        offer: false,
    }
    .draw(&mut scene, a);
    scene.price_below(a, 3, true);
    scene.board_connector(a.center(), b.center(), GOLD, 1.0, false, 1);
    scene.beam(Beam {
        from: a.center(),
        to: b.center(),
        kind: BeamKind::Damage,
        progress: 0.5,
        color: None,
        label: Some("-4".into()),
    });
    scene.set_card_fx(
        a,
        CardFx {
            z_lift: 0.4,
            lunge: Vec2::new(14.0, 0.0),
            hit_flash: 0.6,
            shake: 3.0,
            dim: 0.0,
            scale: 1.05,
            glow: 0.8,
        },
    );
    scene.set_zoom_card(ZoomCard {
        card: Card::new(Id::Barrier, Direction::Up),
        caption: Some("Barrier · Tier I".into()),
        note: Some("Esc to close".into()),
        center: None,
        scale: None,
    });
    scene.delta(a.center(), "-3 Mana", BLUE, Some(0.4));
    scene.delta(a.center(), "+4 Shield", GREEN, Some(0.4));
    scene.delta(a.center(), "Skipped", ROSE, Some(0.4));

    assert_eq!(scene.cards.len(), 1);
    assert_eq!(scene.board_connectors.len(), 1);
    assert_eq!(scene.beams.len(), 1);
    assert_eq!(scene.card_fx_for(a).hit_flash, 0.6);
    assert!(scene.zoom_card.is_some());

    let placed = layout_deltas(&scene.deltas);
    assert_eq!(placed.len(), 3);
    for i in 0..placed.len() {
        for j in (i + 1)..placed.len() {
            let dy = (placed[i].0.y - placed[j].0.y).abs();
            assert!(dy >= 34.0, "deltas overlapped: {:?} vs {:?}", placed[i].0, placed[j].0);
        }
    }
}

#[test]
fn persistent_3d_card_entities_survive_hover_and_value_updates() {
    use crate::materials::{CardSurfaceMaterial, ShadowMaterial};

    let mut world = World::new();
    let mut images = Assets::<Image>::default();
    let mut meshes = Assets::<Mesh>::default();
    let mut surface_mats = Assets::<CardSurfaceMaterial>::default();
    let mut shadow_mats = Assets::<ShadowMaterial>::default();
    let mut tex_cache = card_tex::CardTexCache::load(&mut images);

    let assets = table3d::Table3dAssets::for_test(&mut meshes);
    let mut state = {
        let mut commands = world.commands();
        table3d::Table3dState::for_test(
            &mut commands,
            &assets,
            &mut surface_mats,
            &mut shadow_mats,
            &tex_cache,
        )
    };
    world.flush();

    let a = square(false, 4);
    let mut scene = Scene::default();
    ChainCardFace {
        card: Card::new(Id::Well, Direction::Right),
        active: false,
        offer: false,
    }
    .draw(&mut scene, a);

    {
        let mut commands = world.commands();
        reconcile_table3d(
            &mut commands,
            &scene,
            &assets,
            &mut tex_cache,
            &mut images,
            &mut surface_mats,
            &mut shadow_mats,
            &mut state,
        );
    }
    world.flush();

    assert_eq!(state.slot_count(), 1);
    let first_entity = state.slot_entity(a).expect("spawned 3D card entity");

    // Hovering or updating card value in place MUST keep the exact same 3D entity alive!
    scene.hovered_card = Some(a);
    scene.cards[0].card.value = 5;
    {
        let mut commands = world.commands();
        reconcile_table3d(
            &mut commands,
            &scene,
            &assets,
            &mut tex_cache,
            &mut images,
            &mut surface_mats,
            &mut shadow_mats,
            &mut state,
        );
    }
    world.flush();

    assert_eq!(state.slot_count(), 1);
    assert_eq!(state.slot_entity(a), Some(first_entity));
}

use super::*;
use bevy::text::{ComputedTextBlock, CosmicFontSystem, LineBreak, TextBounds, TextPipeline};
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

// Shape the actual face items through Bevy, including colored span boundaries.
// Unbounded height makes overflow visible to the test instead of clipping it.
#[test]
fn all_ordered_faces_fit() {
    let mut fonts = Assets::<Font>::default();
    let mut load = |path| fonts.add(Font::try_from_bytes(std::fs::read(path).unwrap()).unwrap());
    let art = Art {
        sky: default(),
        frames: default(),
        serif: load("assets/fonts/PTSerif-Bold.ttf"),
        title: load("assets/fonts/UnifrakturCook-Bold.ttf"),
        value: load("assets/chains/Jersey10-Regular.ttf"),
        rule: load("assets/chains/BarlowSemiCondensed-Medium.ttf"),
        body: load("assets/fonts/DejaVuSans-Bold.ttf"),
        images: default(),
    };
    let mut pipeline = TextPipeline::default();
    let mut system = CosmicFontSystem::default();
    let mut block = ComputedTextBlock::default();
    for scale in [1.0, 2. / 3., 1.5] {
        let mut measure =
            |a: Area, spans: &[(String, u32)], font: TextFont, leading: LineHeight| {
                let width = (a.2 * scale).floor();
                pipeline
                    .update_buffer(
                        &fonts,
                        spans.iter().map(|(s, c)| {
                            (
                                Entity::PLACEHOLDER,
                                0,
                                s.as_str(),
                                &font,
                                color(*c),
                                leading,
                            )
                        }),
                        LineBreak::WordBoundary,
                        Justify::Left,
                        TextBounds::new_horizontal(width),
                        scale.into(),
                        &mut block,
                        &mut system,
                        default(),
                    )
                    .unwrap();
                let runs = block.buffer().layout_runs();
                let mut lines = 0;
                for run in runs {
                    assert!(
                        run.line_w <= width + 0.01
                            && run.line_top + run.line_height <= (a.3 * scale).ceil() + 0.01,
                        "{spans:?} in {a:?} at {scale}"
                    );
                    let expected = pipeline.map_handle_to_font_id[&font.font.id()].0;
                    assert!(
                        run.glyphs
                            .iter()
                            .all(|g| g.glyph_id != 0 && g.font_id == expected),
                        "missing or substituted glyph in {spans:?}"
                    );
                    lines += 1;
                }
                assert!(lines > 0, "{spans:?}");
                lines
            };
        measure(
            Area(0., 0., 180., 30.),
            &[("↑ → ↓ ←".into(), TEXT)],
            art.font(Type::Ui, 19.),
            Type::Rule.leading(),
        );
        for receiver in roster() {
            for donor in roster() {
                for value in [999, 0, 88, 9999, u32::MAX] {
                    if value != 999 && donor.id != receiver.id {
                        continue;
                    }
                    let card = Card {
                        id: receiver.id,
                        donor: Some(donor.id),
                        value,
                        dir: Direction::Left,
                    };
                    if donor.id == receiver.id {
                        let a = Area(0., 0., 178., 92.);
                        let font = art.font(Type::Rule, face::rule_size(a, card.id));
                        assert!(
                            measure(a, &face::rule(card.id, value), font, face::leading(a)) <= 4
                        );
                    }
                    let mut scene = Scene::default();
                    ChainCardFace {
                        card,
                        active: false,
                        offer: false,
                    }
                    .draw(&mut scene, square(false, 0));
                    let mut effects = vec![];
                    let mut portraits = vec![];
                    let mut fused = false;
                    for (a, item) in scene.items {
                        match item {
                            Item::Text(s, size, c, _, role) => {
                                fused |= s == "FUSED";
                                let font = art.font(role, size);
                                assert_eq!(measure(a, &[(s, c)], font, role.leading()), 1);
                            }
                            Item::Rule(id, v) => {
                                effects.push(id);
                                assert_eq!(v, value);
                                let font = art.font(Type::Rule, face::rule_size(a, card.id));
                                assert!(font.font_size * scale >= 11.);
                                assert!(
                                    measure(a, &face::rule(id, v), font, face::leading(a)) <= 2
                                );
                            }
                            Item::Portrait(id) => portraits.push(id),
                            Item::Fill(_) | Item::Frame(_) | Item::Plaque(..) | Item::Inlay(_) => {}
                        }
                    }
                    assert!(fused);
                    assert_eq!(portraits, [receiver.id]);
                    assert_eq!(effects, [receiver.id, donor.id]);
                }
            }
        }
    }
}

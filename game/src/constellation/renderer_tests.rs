//! Renderer scenarios, independent of the guided draft and its fixed IDs.
use super::{
    captions,
    graph::{self, GraphSpec},
    portrait, read, rules, theme,
};
use arena::{hero_visual, spirit_render::battle_shader_handle};
use arena_core::constellation::{Graph, NodeId, SourceId, Status, StatusId, roster};
use bevy::prelude::{Assets, Shader};
use bevy_egui::egui::{
    CentralPanel, Color32, Context, Frame, Pos2, RawInput, Rect, Shape, Vec2, vec2,
};

fn graph(code: &str) -> Graph {
    let keys: Vec<_> = rules::study().entries.keys().collect();
    rules::Draft::parse_code(code).unwrap().to_graph(
        SourceId(111),
        |key| NodeId(300 + keys.iter().position(|k| k.as_str() == key).unwrap() as u32),
        |_| 3,
    )
}

#[test]
fn roster_shader_and_firing_fills_match_current_houses_on_both_sides() {
    // Approved sRGB values, independent of both the roster and the historical catalog.
    let palette = [
        ("Mages", "shot", "Passer Caster Balista Wizard", "#1E88E5"),
        ("Medics", "heal", "Physician Nurse", "#2ED9C3"),
        (
            "Witches",
            "silence curse",
            "Syren Morbid Vixen Hypnotist",
            "#9A8CFF",
        ),
        (
            "Warlocks",
            "bomb bone",
            "Cursed Ritualist Henchman Pit",
            "#7B1FA2",
        ),
        (
            "Druids",
            "summon thorn",
            "Spore Rose Planter Gardener",
            "#EF6C00",
        ),
        ("Assassins", "expose", "Digger Detective", "#FFD600"),
        (
            "Paladins",
            "revive shield",
            "Victim Guardian Protector Sexton",
            "#F06292",
        ),
        (
            "Meta",
            "betray swap",
            "Deceptor Trickster Redirector Mesmerist",
            "#EA80FC",
        ),
        ("Death Knights", "plague", "Injector Virus", "#658D1B"),
        ("Vampires", "feast", "Bat Gnat", "#BA002F"),
    ];
    let mut shaders = Assets::<Shader>::default();
    let mut old = Vec::new();
    let mut heroes = std::collections::BTreeSet::new();
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    let mut assets = theme::AssetCache::default();
    for (house, keys, names, hex) in palette {
        let color = Color32::from_hex(hex).unwrap();
        let srgb = [color.r(), color.g(), color.b()];
        for key in keys.split_whitespace() {
            assert_eq!(
                roster::ability_house(key),
                Some(roster::House { name: house, srgb })
            );
        }
        for hero in names.split_whitespace() {
            let entry = roster::lab::entry(hero);
            assert!(heroes.insert(hero));
            assert_eq!(entry.house(), house);
            let mut visual = hero_visual::VISUALS[hero_visual::visual_index(hero).unwrap()];
            if visual.house != house {
                old.push(hero);
            }
            visual.srgb = srgb;
            let expected = hero_visual::compile_hero_form(visual, None).unwrap();
            for side in 0..2 {
                let (index, uniform) = portrait(&mut shaders, entry, side);
                let shader = shaders
                    .get(battle_shader_handle(index.unwrap()).id())
                    .unwrap();
                assert!(shader.source.as_str().contains(&expected), "{hero} shader");
                assert_eq!(
                    uniform.truncate().to_array(),
                    hero_visual::visual_linear(srgb)
                );
                assert_eq!(uniform.w, if side == 0 { 1. } else { -1. });
            }
            let g = entry.unit(3).graph;
            for w in [320., 960.] {
                let mut spec = GraphSpec::full(&g);
                spec.active = std::slice::from_ref(&g.nodes[1].id);
                let out = ctx.run(RawInput::default(), |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        let area = Rect::from_min_size(Pos2::ZERO, vec2(w, 240.));
                        graph::paint_graph(
                            ui,
                            &mut theme::Probe::default(),
                            &mut assets,
                            area,
                            &spec,
                        );
                    });
                });
                assert!(
                    out.shapes
                        .iter()
                        .any(|s| matches!(&s.shape, Shape::Circle(c) if c.fill == color)),
                    "{hero} fill"
                );
                assert!(
                    out.shapes.iter().any(
                        |s| matches!(&s.shape, Shape::Path(p) if p.fill == Color32::from_gray(242))
                    ),
                    "{hero} trigger"
                );
            }
        }
    }
    assert_eq!(heroes.len(), roster::POOL.len());
    old.sort();
    assert_eq!(
        old,
        [
            "Balista",
            "Cursed",
            "Detective",
            "Digger",
            "Hypnotist",
            "Morbid",
            "Trickster"
        ]
    );
}

#[test]
fn non_adjacent_siblings_share_one_moment_and_every_port_has_a_target() {
    let g = graph("wound L0summon U1heal D1revive L1shield");
    let text = read::describe_graph(&g, false);
    assert_eq!(text.matches("together").count(), 1, "{text}");
    assert!(text.contains("Treant on arrival (together)"), "{text}");
    assert!(text.find("Shield 3 to summoner").unwrap() < text.find("Revive 3").unwrap());
    for (key, entry) in &rules::study().entries {
        for port in &entry.outputs {
            let (when, who) = captions::words(key, port.dir);
            assert!(!when.is_empty() && !who.is_empty(), "{key}");
        }
    }
}

#[test]
fn same_source_applications_keep_distinct_charges_and_continuations() {
    let g = graph(&rules::study().scale[0]);
    let id = |k| g.nodes.iter().find(|n| n.key == k).unwrap().id;
    let a = Status {
        id: StatusId(1),
        source: g.owner,
        bearer: SourceId(222),
        root: id("shield"),
        charges: 1,
        remaining: vec![id("heal")],
    };
    let b = Status {
        id: StatusId(2),
        charges: 3,
        remaining: vec![id("expose"), id("shot")],
        ..a.clone()
    };
    let first = graph::status_fragment_graph(&g, &a, false);
    let second = graph::status_fragment_graph(&g, &b, false);
    assert_eq!(first.owner, a.bearer);
    assert_eq!(first.nodes[0].amount, 1);
    assert_eq!(second.nodes[0].amount, 3);
    assert!(read::describe_graph(&first, true).contains("Heal 3 to this unit"));
    assert!(!read::describe_graph(&second, true).contains("Heal"));
    assert_eq!(graph::compute_coords(&second)[&id("shot")], vec2(1., -1.));
    let spent = graph::status_fragment_graph(&g, &a, true);
    assert_eq!(spent.nodes.len(), 1);
    assert_eq!(spent.nodes[0].amount, 0);
    assert_eq!(g.nodes.len(), 6);
    assert_eq!(g.owner, a.source);
}

#[test]
fn sizes_states_and_glyphs_use_the_same_geometry() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    let mut assets = theme::AssetCache::default();
    for code in &rules::study().scale {
        let g = graph(code);
        for size in [66., 96., 132., 320., 390., 960.] {
            let area = Rect::from_min_size(Pos2::ZERO, vec2(size, size.min(360.)));
            let id = g.nodes.iter().find(|n| n.key == "expose").unwrap().id;
            let mut spec = if size <= 132. {
                GraphSpec::compact(&g)
            } else {
                GraphSpec::full(&g)
            };
            spec.fill_well = spec.compact;
            let layout = graph::layout_graph(area, &spec);
            for state in 0..4 {
                let mut spec = spec.clone();
                let ids = [id];
                spec.use_colour = false;
                match state {
                    1 => spec.armed = &ids,
                    2 => spec.active = &ids,
                    3 => spec.spent = &ids,
                    _ => {}
                }
                let mut p = theme::Probe::default();
                let _ = ctx.run(RawInput::default(), |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        let painted = graph::paint_graph(ui, &mut p, &mut assets, area, &spec);
                        assert_eq!(painted.centers, layout.centers);
                        assert_eq!(painted.painted_edges, g.nodes.len() - 1);
                        for n in &g.nodes {
                            let (_, x, y, _) =
                                p.node_circles.iter().find(|(k, ..)| k == &n.key).unwrap();
                            assert_eq!(painted.centers[&n.id], Pos2::new(*x, *y));
                            if let Some((parent, dir)) = n.parent {
                                let delta = painted.centers[&n.id] - painted.centers[&parent];
                                assert_eq!(delta.normalized(), graph::grid::direction(dir));
                            }
                        }
                    });
                });
                assert_eq!(p.slashes.len(), usize::from(state == 3));
                assert_eq!(p.graphs[0].filled_nodes.contains(&id.0), state == 2);
            }
        }
    }
    let g = graph("hurt R0expose U1shot");
    let mut spec = GraphSpec::compact(&g);
    spec.fixed_radius = Some(7.5);
    let out = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            graph::paint_graph(
                ui,
                &mut theme::Probe::default(),
                &mut assets,
                Rect::from_min_size(Pos2::ZERO, Vec2::splat(132.)),
                &spec,
            );
        });
    });
    for key in ["expose", "shot"] {
        let texture = assets.icon_texture(&ctx, key, true).unwrap();
        assert_eq!(texture.size(), [48, 48]);
        assert!(out.shapes.iter().any(|s| matches!(&s.shape,Shape::Mesh(mesh) if mesh.texture_id == texture.id() && (mesh.calc_bounds().width()-10.8).abs()<0.01)));
    }
}

#[test]
fn dense_bearer_only_paints_visible_application_tabs() {
    use crate::card::{Application, Card, Inspection};
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    let g = graph("hurt R0expose U1shot");
    let marks: Vec<_> = (0..892)
        .map(|id| Status {
            id: StatusId(id),
            source: g.owner,
            bearer: SourceId(2),
            root: g.nodes[1].id,
            remaining: vec![],
            charges: 3,
        })
        .collect();
    let tabs: Vec<_> = marks
        .iter()
        .map(|status| Application {
            status,
            key: "expose",
            spent: false,
        })
        .collect();
    let mut assets = theme::AssetCache::default();
    let mut state = Inspection::default();
    let card = Card {
        title: "Passer",
        ink: theme::key_ink("shot"),
        stats: Some((2, 4)),
        subtitle: "",
        graph: Some(GraphSpec::full(&g)),
        statuses: &tabs,
        current: None,
        ended: None,
        wide: false,
    };
    for w in [320., 960.] {
        let mut p = theme::Probe::default();
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                card.paint(
                    ui,
                    &mut p,
                    &mut assets,
                    &mut state,
                    Rect::from_min_size(Pos2::ZERO, vec2(w, 480.)),
                );
            });
        });
        let chips: Vec<_> = p
            .control_rects
            .iter()
            .filter(|(k, ..)| k.starts_with("application-"))
            .collect();
        assert!(chips.len() >= 3 && chips.len() <= 15);
        for (i, (key, x, _, r, _)) in chips.iter().enumerate() {
            assert_eq!(key, &format!("application-{i}"));
            assert!(r - x >= 40. && *x >= 0. && *r <= w);
        }
    }
}

#[test]
fn hidden_parent_does_not_move_a_firing_grandchild_or_invent_a_link() {
    let mut g = graph(&rules::study().scale[0]);
    let missile = g.nodes.last().unwrap().id;
    let coords = graph::compute_coords(&g);
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    let area = Rect::from_min_size(Pos2::ZERO, vec2(320., 360.));
    let full = graph::layout_graph(area, &GraphSpec::full(&g));
    let pinned = full.centers[&missile];
    graph::retain_firing(&mut g, &[missile]);
    let mut p = theme::Probe::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            graph::paint_graph_with_layout(
                ui,
                &mut p,
                &mut theme::AssetCache::default(),
                area,
                &GraphSpec::full(&g),
                full.clone(),
            );
        });
    });
    let (_, x, y, _) = p.node_circles.iter().find(|(k, ..)| k == "shot").unwrap();
    assert_eq!(Pos2::new(*x, *y), pinned);
    assert_eq!(p.graphs[0].painted_edges, 0);
    assert_eq!(g.nodes.len(), 2);
    assert_eq!(g.nodes[1].parent, None);
    assert_eq!(coords[&g.nodes[1].id], vec2(2., -1.));
}

#[test]
fn narrow_inspection_keeps_the_fifth_column_and_its_text_in_view() {
    use crate::card::{Card, Inspection};
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    let g = graph(&rules::study().scale[1]);
    let mut assets = theme::AssetCache::default();
    let mut state = Inspection::default();
    let card = Card {
        title: "5 columns",
        ink: theme::mono_ink(),
        stats: None,
        subtitle: "",
        graph: Some(GraphSpec::full(&g)),
        statuses: &[],
        current: None,
        ended: None,
        wide: false,
    };
    for w in [304., 359., 374., 944.] {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(w, 490.));
        let mut p = theme::Probe::default();
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                card.paint(ui, &mut p, &mut assets, &mut state, area);
            });
        });
        for (key, x, y, r, b) in p.control_rects {
            assert!(
                area.contains_rect(Rect::from_min_max(Pos2::new(x, y), Pos2::new(r, b))),
                "{key} outside {w}"
            );
        }
        for (i, (key, x, y, r, b, ..)) in p.text_rects.iter().enumerate() {
            let rect = Rect::from_min_max(Pos2::new(*x, *y), Pos2::new(*r, *b));
            assert!(area.expand(0.5).contains_rect(rect), "{key} outside {w}");
            for (prev, l, t, right, bottom, ..) in &p.text_rects[..i] {
                assert!(
                    !rect.shrink(0.5).intersects(Rect::from_min_max(
                        Pos2::new(*l, *t),
                        Pos2::new(*right, *bottom)
                    )),
                    "{key} overlaps {prev} at {w}"
                );
            }
        }
    }
}

#[test]
fn status_ring_yields_to_firing_or_spent_in_both_views() {
    let source = graph("strike R0shield R1shot");
    assert_eq!(
        captions::recipient(
            "shield",
            arena_core::constellation::Direction::Right,
            "opponent"
        ),
        "its attacker"
    );
    let id = source.nodes[1].id;
    let g = rules::fragment_graph(&source, id, &[]);
    let color = theme::key_color("shield");
    for mut spec in [GraphSpec::full(&g), GraphSpec::compact(&g)] {
        spec.status_root = true;
        let style = |s: &GraphSpec| s.node_style(0, color, color, 1., 1.);
        assert!(style(&spec).live);
        spec.armed = std::slice::from_ref(&id);
        spec.active = std::slice::from_ref(&id);
        assert!(style(&spec).filled && !style(&spec).live);
        spec.active = &[];
        spec.spent = std::slice::from_ref(&id);
        assert!(style(&spec).spent && !style(&spec).live);
        assert_ne!(style(&spec).color, color);
    }
}

#[test]
fn rescue_follow_up_names_revive_outside_the_death_group() {
    let g = graph("death D0revive R0heal L1summon");
    let lines = read::describe_lines_with_effects(&g, false);
    assert_eq!(lines[1].text, "together:");
    assert!(lines[2].text.contains("Revive 3"));
    assert!(lines[3].text.contains("Heal 3 to killer"));
    assert_eq!(lines[4].text, "Revive on return ← Treant 3 to rescuer");
    assert_eq!(
        [
            lines[1].depth,
            lines[2].depth,
            lines[3].depth,
            lines[4].depth
        ],
        [0, 1, 1, 0]
    );
}

#[test]
fn five_column_follow_ups_cannot_nest_under_shield() {
    let g = graph(&rules::study().scale[1]);
    let lines = read::describe_lines_with_effects(&g, false);
    assert_eq!(lines[1].text, "together:");
    assert!(lines[2].text.contains("Missile 3"));
    assert!(lines[3].text.contains("Shield 3"));
    for (line, parent) in
        lines[4..7]
            .iter()
            .zip(["Missile on hit", "Shield on block", "Thorns on hit"])
    {
        assert!(line.text.starts_with(parent), "{line:?}");
        assert_eq!(line.depth, lines[1].depth, "{line:?}");
    }
}

#[test]
fn narrow_shield_timing_stays_with_its_arrow() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
    for (index, w, h, interactive) in [
        (0, 296., 198., false),
        (1, 304., 330., true),
        (1, 359., 430., true),
        (1, 374., 480., true),
    ] {
        let g = graph(&rules::study().scale[index]);
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                let mut probe = theme::Probe::default();
                let area = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                let grid = graph::grid::Grid::display(area, &g);
                let scene = graph::tree::paint(
                    ui,
                    &mut probe,
                    &mut theme::AssetCache::default(),
                    &GraphSpec::full(&g),
                    &grid,
                    &graph::tree::View {
                        interactive,
                        ..Default::default()
                    },
                );
                let key = if index == 0 { "expose" } else { "thorn" };
                let arrow = scene.shafts.iter().find(|(k, _)| k == key).unwrap().1;
                let words: Vec<_> = scene
                    .moments
                    .iter()
                    .filter(|(k, _)| k == key)
                    .map(|(_, r)| *r)
                    .collect();
                assert_eq!(words.len(), 2);
                for r in &words {
                    assert!(
                        arrow.x_range().contains(r.center().x),
                        "{w} {arrow:?} {r:?}"
                    );
                    assert!(!arrow.intersects(*r));
                }
                if interactive {
                    assert!(
                        (words[1].top() - words[0].bottom()).abs() < 1.,
                        "{w} {words:?}"
                    );
                } else {
                    assert!(
                        words
                            .iter()
                            .any(|r| r.distance_to_pos(arrow.center()) <= theme::tree_moment_gap()),
                        "{w} {arrow:?} {words:?}"
                    );
                }
            });
        });
    }
}

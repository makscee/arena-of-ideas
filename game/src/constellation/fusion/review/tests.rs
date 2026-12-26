use super::*;
use crate::model::Fixture;
use arena_core::constellation::{Direction::*, graph::Error};

fn place(
    w: &mut Workspace,
    key: &str,
    parent: &str,
    direction: arena_core::constellation::Direction,
) {
    let d = Draft::from_graph(w.fusion.graph());
    let next = d.move_branch(key, parent, direction).unwrap();
    let preview = w.graph(&next);
    w.replace(&next);
    assert_eq!(&preview, w.fusion.graph());
}

fn finish(r: &mut Review) {
    let graph = r.workspace.fusion.confirm().unwrap().graph;
    r.finish(Outcome::Confirmed(graph.clone()));
    let run = r.run.as_ref().unwrap();
    let replay = run.last().unwrap();
    assert_eq!(
        &Record::load(&roster::pool().unwrap(), &replay.save()).unwrap(),
        replay
    );
    assert!(replay.teams()[0].iter().any(|u| u.graph == graph));
    assert!(run.shop().team.iter().any(|u| u.graph == graph));
}

#[test]
fn rescue_is_two_ordinary_fusions_and_four_reloads() {
    let mut r = Review::new("rescue", &Fixture::load()).unwrap();
    let before = r.run.as_ref().unwrap().save();
    r.workspace.fusion.clear();
    assert_eq!(r.workspace.fusion.completion(), Completion::Impossible);
    r.finish(Outcome::Cancelled);
    assert_eq!(r.run.as_ref().unwrap().save(), before);
    let mut r = Review::new("rescue", &Fixture::load()).unwrap();
    assert_eq!(r.workspace.fusion.confirm(), Err(Error::Impossible));
    r.workspace.fusion.switch();
    place(&mut r.workspace, "heal", "death", Right);
    let first = r.workspace.fusion.confirm().unwrap();
    finish(&mut r);
    r.next_pair();
    assert_eq!(r.workspace.fusion.graph(), &first.graph);
    place(&mut r.workspace, "summon", "revive", Left);
    let second = r.workspace.fusion.confirm().unwrap();
    for d in first.donors {
        assert_eq!(second.donor(&d.hero), Some(&d));
    }
    for (k, amount) in [("heal", 1), ("revive", 3), ("summon", 3)] {
        assert_eq!(r.workspace.node(k).amount, amount);
    }
    finish(&mut r);
    assert_eq!(r.beats, [1, 7, 22, 24]);
    assert_eq!(r.run.unwrap().shop().floor, 5);
}

#[test]
fn identical_trigger_keys_keep_distinct_bodies_ids_and_drafts() {
    let mut w = Review::new("twins", &Fixture::load()).unwrap().workspace;
    place(&mut w, "expose", "shot", Up);
    let passer = w.fusion.confirm().unwrap();
    w.fusion.switch();
    place(&mut w, "shot", "expose", Up);
    let digger = w.fusion.confirm().unwrap();
    assert_ne!(passer.graph.owner, digger.graph.owner);
    assert_ne!(passer.graph.nodes[0].id, digger.graph.nodes[0].id);
    assert_eq!(passer.donors, digger.donors);
    w.fusion.switch();
    assert_eq!(w.fusion.confirm().unwrap(), passer);
    for unit in [passer, digger] {
        assert_eq!(fight(unit.clone()).teams()[0][1], unit);
    }
}

#[test]
fn shared_cell_parent_selects_the_actual_hit_and_turn() {
    for (parent, dir, beats) in [("expose", Up, 6), ("thorn", Right, 8)] {
        let mut w = Review::new("links", &Fixture::load()).unwrap().workspace;
        w.fusion.switch();
        place(&mut w, "expose", "shield", Right);
        place(&mut w, "shot", parent, dir);
        let unit = w.fusion.confirm().unwrap();
        let shot = w.node("shot").id;
        let record = fight(unit.clone());
        assert_eq!(record.teams()[0][1], unit);
        assert_eq!(
            record,
            Record::load(&roster::pool().unwrap(), &record.save()).unwrap()
        );
        let report = record.report();
        assert_eq!(report.frames.len(), beats);
        let hits = report
            .replay
            .beats
            .iter()
            .zip(&report.frames)
            .flat_map(|(b, frame)| {
                b.waves
                    .iter()
                    .flatten()
                    .filter(|e| {
                        e.node == Some(shot)
                            && report.details[&e.id].kind
                                == arena_core::constellation::combat::Kind::Hit
                    })
                    .map(|e| (frame.turn, e.hp_delta, report.details[&e.id].hp_lost))
            })
            .collect::<Vec<_>>();
        assert_eq!(hits, if dir == Up { vec![(2, -6, 1)] } else { vec![] });
        if dir == Up {
            let d = Draft::from_graph(w.fusion.graph())
                .swap("shot", "expose")
                .unwrap();
            w.replace(&d);
            let swapped = w.fusion.confirm().unwrap();
            assert_eq!(fight(swapped.clone()).teams()[0][1], swapped);
        }
    }
}

fn victim_with(hero: &str) -> Workspace {
    let mut victim = entry("Victim").unit(4);
    for _ in 0..2 {
        victim.stack("Victim").unwrap();
    }
    Workspace::new(Fusion::new(&entry(hero).unit(5), &victim).unwrap())
}

#[test]
fn unreachable_revive_and_repairable_dead_end_are_different() {
    let mut w = victim_with("Ritualist");
    assert_eq!(w.fusion.completion(), Completion::Impossible);
    w.fusion.clear();
    assert_eq!(w.fusion.completion(), Completion::Impossible);
    w.fusion.switch();
    place(&mut w, "bone", "revive", Left);
    w.fusion.confirm().unwrap().validate().unwrap();

    let mut w = victim_with("Injector");
    place(&mut w, "plague", "strike", Up);
    assert_eq!(w.fusion.confirm(), Err(Error::Impossible));
    w.fusion.switch();
    w.fusion.switch();
    assert_eq!(w.fusion.completion(), Completion::Impossible);
    place(&mut w, "plague", "strike", Right);
    assert_eq!(w.fusion.completion(), Completion::Incomplete);
    place(&mut w, "revive", "plague", Down);
    w.fusion.confirm().unwrap().validate().unwrap();
}

#[test]
fn shelf_detail_clears_the_rescuer_and_its_label() {
    let mut r = Review::new("rescue", &Fixture::load()).unwrap();
    r.workspace.fusion.switch();
    place(&mut r.workspace, "heal", "death", Right);
    finish(&mut r);
    r.next_pair();
    r.workspace.picked = Some("summon".into());
    for_each_viewport(&mut r, |width, p| {
        assert!(
            p.text_rects.iter().any(|r| r.0 == "Revive 3"),
            "{width} {:?}",
            p.text_rects
        );
        let (_, _, _, _, _, x, y, right, bottom) = *p
            .text_rects
            .iter()
            .find(|r| r.0.starts_with("Summons"))
            .unwrap();
        let panel = Rect::from_min_max(pos2(x, y), pos2(right, bottom));
        let (_, tx, ty) = *p.controls.iter().find(|r| r.0 == "slot-revive-L").unwrap();
        assert!(
            panel.distance_to_pos(pos2(tx, ty)) >= 15.,
            "{width} {panel:?} {tx} {ty}"
        );
        let (_, a, b, c, d, ..) = *p.text_rects.iter().find(|r| r.0 == "rescuer").unwrap();
        assert!(
            !panel.intersects(Rect::from_min_max(pos2(a, b), pos2(c, d))),
            "{width} {panel:?}"
        );
    });
}

#[test]
fn inspecting_blocked_expose_keeps_its_name_and_heal_clear() {
    let mut r = Review::new("links", &Fixture::load()).unwrap();
    r.workspace.fusion.switch();
    place(&mut r.workspace, "expose", "shield", Right);
    place(&mut r.workspace, "shot", "thorn", Right);
    r.workspace.picked = Some("expose".into());
    for_each_viewport(&mut r, |width, p| {
        let (_, _, _, _, _, x, y, right, bottom) = *p
            .text_rects
            .iter()
            .find(|r| r.0.starts_with("Doubles"))
            .unwrap();
        let panel = Rect::from_min_max(pos2(x, y), pos2(right, bottom));
        for label in ["Expose 3", "Heal 1", "Thorns 3", "Missile 3"] {
            let Some(&(_, a, b, c, d, ..)) = p.text_rects.iter().find(|r| r.0 == label) else {
                panic!("{width}: missing {label}")
            };
            assert!(
                !panel.intersects(Rect::from_min_max(pos2(a, b), pos2(c, d))),
                "{width} {label} {panel:?} {a} {b} {c} {d}"
            );
        }
    });
}

fn for_each_viewport(r: &mut Review, check: impl Fn(f32, &Probe)) {
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
    let ctx = Context::default();
    let mut assets = theme::AssetCache::default();
    for (width, height) in [
        (320., 568.),
        (375., 667.),
        (390., 720.),
        (568., 320.),
        (720., 390.),
        (960., 600.),
    ] {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
        let input = RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), theme::ensure_fonts);
        let mut p = Probe::default();
        let _ = ctx.run(input, |ctx| {
            theme::ensure_fonts(ctx);
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                p = Probe::default();
                p.push_panel(screen);
                r.workspace
                    .show(ui, &mut p, &mut assets, screen, vec![], true);
            });
        });
        check(width, &p);
    }
}

#[test]
fn missile_can_strand_revive_before_plague_is_placed() {
    let mut w = victim_with("Injector");
    place(&mut w, "revive", "plague", Down);
    let first = w.fusion.confirm().unwrap();
    let mut passer = entry("Passer").unit(6);
    passer.stack("Passer").unwrap();
    passer.stack("Passer").unwrap();
    let mut w = Workspace::new(Fusion::new(&first, &passer).unwrap());
    w.fusion.clear();
    let root = w.fusion.graph().nodes[0].id;
    assert_eq!(
        w.fusion.preview(w.node("shot").id, root, Right),
        Ok(Completion::Impossible)
    );
    place(&mut w, "shot", "strike", Right);
    assert_eq!(w.fusion.confirm(), Err(Error::Impossible));
    place(&mut w, "shot", "strike", Up);
    place(&mut w, "plague", "strike", Right);
    place(&mut w, "revive", "plague", Down);
    w.fusion.confirm().unwrap().validate().unwrap();
}

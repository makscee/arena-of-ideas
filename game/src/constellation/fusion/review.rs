//! Focused, disposable launcher scenarios. No checkpoint reads or writes.
//! The rescue route plays the ordinary shop, including the intervening fights.
use super::*;
use crate::battle::UnitSlotInfo;
use arena_core::constellation::{
    ReplayId, SourceId,
    graph::{Fusion, Unit},
    roster::{self, lab::entry},
    run::{Action, Edit, Fight, Record, Run},
};

pub struct Review {
    case: &'static str,
    pub workspace: Workspace,
    run: Option<Run>,
    pair: [usize; 2],
    result: Option<Outcome>,
    beats: Vec<usize>,
}

fn buy(run: &mut Run, slots: &[usize]) {
    for &slot in slots {
        run.apply(Action::Shop(Edit::Buy(slot))).unwrap();
    }
}

fn climb(run: &mut Run) -> usize {
    run.apply(Action::Fight(Fight::Climb)).unwrap();
    let beats = run.last().unwrap().report().frames.len();
    run.apply(Action::Settle).unwrap();
    *run = Run::load(roster::pool().unwrap(), &run.save()).unwrap();
    beats
}

fn pair(run: &Run, heroes: [&str; 2]) -> [usize; 2] {
    heroes.map(|hero| {
        run.shop()
            .team
            .iter()
            .position(|u| u.body.hero == hero)
            .unwrap()
    })
}

impl Review {
    pub fn new(case: &str, f: &crate::model::Fixture) -> Option<Self> {
        let mut beats = vec![];
        let mut run = None;
        let mut indices = [0, 1];
        let (case, fusion) = match case {
            "rescue" => {
                let mut r = Run::start(roster::pool().unwrap(), 372, "en").unwrap();
                for slots in [&[0][..], &[0, 1]] {
                    buy(&mut r, slots);
                    beats.push(climb(&mut r));
                }
                buy(&mut r, &[2, 3, 0]);
                indices = pair(&r, ["Physician", "Victim"]);
                let draft = r.shop().draft(indices[0], indices[1]).unwrap();
                run = Some(r);
                ("rescue", draft)
            }
            "twins" => {
                let mut passer = entry("Passer").unit(7);
                passer.stack("Passer").unwrap();
                passer.stack("Passer").unwrap();
                (
                    "twins",
                    Fusion::new(&passer, &entry("Digger").unit(4)).unwrap(),
                )
            }
            "links" => ("links", f.fusion.clone()),
            _ => return None,
        };
        let mut workspace = Workspace::new(fusion);
        if case == "links" {
            workspace.guided = true;
            workspace.fusion.switch();
        }
        Some(Self {
            case,
            workspace,
            run,
            pair: indices,
            result: None,
            beats,
        })
    }

    pub fn spirits(&self) -> Vec<UnitSlotInfo> {
        let names = match self.case {
            "rescue" => &["Physician", "Victim", "Planter"][..],
            "twins" => &["Passer", "Digger"],
            _ => &["Digger", "Protector"],
        };
        names
            .iter()
            .enumerate()
            .map(|(i, name)| UnitSlotInfo {
                slot: arena_core::tier_one::Slot(0, i),
                source_id: SourceId(i as u32 + 1),
                hero_name: name,
            })
            .collect()
    }

    fn finish(&mut self, outcome: Outcome) {
        if let Outcome::Confirmed(graph) = &outcome {
            if let Some(run) = &mut self.run {
                let [left, right] = self.pair;
                run.apply(Action::Shop(Edit::Fuse {
                    left,
                    right,
                    graph: graph.clone(),
                }))
                .unwrap();
                self.beats.push(climb(run));
            } else {
                let unit = self.workspace.fusion.confirm().unwrap();
                let record = fight(unit);
                self.beats.push(record.report().frames.len());
            }
        }
        self.result = Some(outcome);
    }

    fn next_pair(&mut self) {
        let run = self.run.as_mut().unwrap();
        buy(run, &[0, 1, 2]);
        self.pair = pair(run, ["Victim", "Planter"]);
        self.workspace = Workspace::new(run.shop().draft(self.pair[0], self.pair[1]).unwrap());
        self.result = None;
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &mut Probe,
        assets: &mut theme::AssetCache,
        events: Vec<Pointer>,
        reduced: bool,
        f: &crate::model::Fixture,
    ) {
        let screen = ui.max_rect();
        let Some(result) = &self.result else {
            if let Some(outcome) = self.workspace.show(ui, p, assets, screen, events, reduced) {
                self.finish(outcome);
            }
            return;
        };
        self.workspace.portraits.clear();
        let body = screen.shrink(12.);
        let next = match result {
            Outcome::Confirmed(g) => {
                let name = &self.workspace.fusion.body().hero;
                theme::paint_text(
                    ui,
                    p,
                    body.center_top() + vec2(0., 18.),
                    Align2::CENTER_CENTER,
                    format!("{name} · {} beats", self.beats.last().unwrap()),
                    theme::font_bold(17.),
                    t::paper(),
                );
                graph::paint_graph(
                    ui,
                    p,
                    assets,
                    Rect::from_min_max(body.min + vec2(0., 42.), body.max - vec2(0., 56.)),
                    &graph::GraphSpec::full(g),
                );
                self.case == "rescue" && self.beats.len() == 3
            }
            Outcome::Cancelled => {
                theme::paint_text(
                    ui,
                    p,
                    body.center(),
                    Align2::CENTER_CENTER,
                    "Cancelled · both units kept",
                    theme::font_bold(16.),
                    t::paper(),
                );
                false
            }
        };
        if theme::button(
            ui,
            p,
            Rect::from_center_size(body.center_bottom() - vec2(0., 24.), vec2(210., 44.)),
            "continue",
            if next {
                "Fuse with Planter"
            } else {
                "Start again"
            },
            t::gold(),
            true,
            false,
        ) {
            if next {
                self.next_pair()
            } else {
                *self = Self::new(self.case, f).unwrap()
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn probe(&self) -> serde_json::Value {
        serde_json::json!({
            "case":self.case, "beats":self.beats, "hero":self.workspace.fusion.body().hero,
            "graph": self.workspace.fusion.graph(), "floor": self.run.as_ref().map(|r| r.shop().floor),
            "outcome": self.result.as_ref().map(|o| if matches!(o, Outcome::Confirmed(_)) {"confirmed"} else {"cancelled"}),
        })
    }
}

fn fight(unit: Unit) -> Record {
    Record::play(
        &roster::pool().unwrap(),
        7,
        Fight::Climb,
        ReplayId(17701),
        177,
        [
            vec![entry("Morbid").unit(2), unit],
            vec![entry("Redirector").unit(3)],
        ],
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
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
}

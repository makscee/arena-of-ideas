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
mod tests;

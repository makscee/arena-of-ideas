//! Ordinary tower behind the review switch. Only committed Run actions persist.
mod market;
mod playback;
use crate::{
    ReviewCounters, Session, card, fusion,
    graph::GraphSpec,
    theme::{self, Probe, tokens as t},
};
use arena_core::constellation::{
    Graph,
    graph::Unit,
    roster::{self, Entry, lab::entry},
    run::{Action, Edit, Fight, Phase, Run},
};
use bevy_egui::egui::{self, Align2, Color32, Key, Rect, Ui, pos2, vec2};

const COLUMNS: usize = 6;
pub const CELLS: usize = COLUMNS * 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subject {
    Offer(usize),
    Team(usize),
}

pub struct Host {
    pub run: Run,
    pub pair: Option<(usize, usize)>,
    pub viewing: bool,
    pub cells: [&'static Entry; CELLS],
    seed: u64,
    checkpoint: String,
    failed: bool,
    message: Option<String>,
    subject: Option<Subject>,
    hover: Option<arena::shop_interaction::HoverState<Subject>>,
    drag: Option<usize>,
    inspection: card::Inspection,
    partner_for: Option<usize>,
    workspace: Option<fusion::Workspace>,
    pages: [usize; 2],
    team_tab: bool,
    swipe: f32,
    touch_drag: bool,
    playhead: Option<(usize, f32)>,
    entry_pointer: Option<egui::Pos2>,
    reset: bool,
}

impl Host {
    pub fn open(seed: u64, save: &str) -> Self {
        let pool = roster::pool().expect("approved roster");
        let (playhead, data) = crate::checkpoint::split(save);
        let restored = Run::open_local(true, pool.clone(), seed, "en", |_| {
            (!save.is_empty()).then(|| data.to_owned())
        })
        .map(|run| run.filter(|r| playhead.is_none() || r.last().is_some()));
        let failed = !matches!(restored, Ok(Some(_)));
        let run = restored
            .ok()
            .flatten()
            .unwrap_or_else(|| Run::start(pool, seed, "en").unwrap());
        Self {
            viewing: !failed && (playhead.is_some() || run.phase() == Phase::Battle),
            checkpoint: if failed {
                String::new()
            } else if playhead.is_some() {
                save.to_owned()
            } else {
                run.save()
            },
            playhead: playhead.filter(|_| !failed).map(|time| (run.beat(), time)),
            run,
            seed,
            failed,
            pair: None,
            subject: None,
            hover: None,
            drag: None,
            inspection: Default::default(),
            partner_for: None,
            workspace: None,
            pages: [0; 2],
            team_tab: false,
            swipe: 0.,
            touch_drag: false,
            reset: false,
            entry_pointer: None,
            message: None,
            cells: [&roster::POOL[0]; CELLS],
        }
    }

    fn apply(&mut self, action: Action) {
        let new_floor = matches!(action, Action::Settle | Action::NewRun(_));
        if let Err(e) = self.run.apply(action) {
            self.message = Some(format!("Action unavailable ({e:?})."));
            return;
        }
        self.viewing = self.run.phase() == Phase::Battle;
        self.checkpoint = self.run.save();
        self.subject = None;
        self.hover = None;
        self.drag = None;
        self.message = None;
        if new_floor {
            self.pages = [0; 2];
            self.team_tab = false;
        }
    }

    fn edit(&mut self, edit: Edit) {
        self.apply(Action::Shop(edit))
    }
    pub fn finish_fusion(&mut self, result: Option<Graph>) {
        if let Some((left, right)) = self.pair.take()
            && let Some(graph) = result
        {
            self.edit(Edit::Fuse { left, right, graph });
        }
        self.workspace = None;
    }
    fn inspect(&mut self, subject: Subject) {
        self.inspection = Default::default();
        self.subject = Some(subject);
    }
    fn back(&mut self) {
        self.hover = None;
        self.drag = None;
        if self.reset {
            self.reset = false;
        } else if self.subject.is_some() {
            self.subject = None;
        } else {
            self.partner_for = None;
            self.message = None;
        }
    }
}

fn label(ui: &Ui, p: &mut Probe, r: Rect, text: impl Into<String>, ink: Color32, size: f32) {
    let text = text.into();
    let mut font = theme::font_bold(size);
    let width = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), ink)
        .size()
        .x;
    if width > r.width() {
        font.size *= r.width() / width;
    }
    theme::paint_text(ui, p, r.center(), Align2::CENTER_CENTER, text, font, ink);
}

fn band(r: Rect, y: f32, h: f32) -> Rect {
    Rect::from_min_size(r.min + vec2(0., y), vec2(r.width(), h))
}
fn column(r: Rect, i: usize, count: usize) -> Rect {
    let pitch = (r.width() + 4.) / count as f32;
    Rect::from_min_size(
        r.min + vec2(pitch * i as f32, 0.),
        vec2(pitch - 4., r.height()),
    )
}
fn button(ui: &mut Ui, p: &mut Probe, r: Rect, id: &str, name: &str, on: bool) -> bool {
    theme::button(ui, p, r, id, name, t::paper(), on, false)
}

pub fn show(
    ctx: &egui::Context,
    s: &mut Session,
    p: &mut Probe,
    _counters: &ReviewCounters,
    events: Vec<fusion::Pointer>,
) {
    let h = s.ordinary.as_mut().unwrap();
    if h.workspace.is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) {
        if s.credits_open {
            s.credits_open = false;
        } else {
            h.back();
        }
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let screen = ui.max_rect();
            let r = Rect::from_center_size(
                screen.center(),
                vec2(screen.width().min(1200.), screen.height().min(840.)),
            )
            .shrink(t::page_pad());
            p.push_panel(r);
            if s.credits_open {
                theme::show_credits_modal(ui, p, screen, &mut s.credits_open);
            } else if h.failed || h.reset || h.message.is_some() {
                let text = if h.failed {
                    "Cannot restore. Checkpoint unchanged."
                } else if h.reset {
                    "Reset this run and tower?"
                } else {
                    h.message.as_ref().unwrap()
                };
                label(ui, p, band(r, r.height() * 0.4, 32.), text, t::paper(), 15.);
                let row = band(r, r.height() * 0.55, t::touch_size());
                if !h.failed && button(ui, p, column(row, 0, 2), "cancel", "Back", true) {
                    h.back();
                }
                if (h.failed || h.reset)
                    && button(
                        ui,
                        p,
                        if h.failed { row } else { column(row, 1, 2) },
                        "fresh",
                        "Start fresh",
                        true,
                    )
                {
                    *h = Host::open(h.seed, "");
                }
            } else if let Some(editor) = &mut h.workspace {
                p.pop_panel();
                p.push_panel(screen);
                let result = editor.show(ui, p, &mut s.assets, screen, events, s.reduced_motion);
                for (i, (hero, center, radius, alpha)) in editor.portraits().enumerate() {
                    h.cells[i] = entry(hero);
                    s.portraits
                        .push((crate::SourceId(i as u32), center, radius, alpha));
                }
                match result {
                    Some(fusion::Outcome::Confirmed(graph)) => h.finish_fusion(Some(graph)),
                    Some(fusion::Outcome::Cancelled) => h.finish_fusion(None),
                    None => {}
                }
            } else if let Some(subject) = h.subject
                && !market::desktop(r)
            {
                market::inspect(ui, p, h, &mut s.assets, r, subject, None);
            } else {
                market::show(
                    ui,
                    p,
                    h,
                    &mut s.assets,
                    &mut s.portraits,
                    &mut s.credits_open,
                    r,
                );
            }
            p.pop_panel();
        });
    #[cfg(target_arch = "wasm32")]
    {
        let shop = h.run.shop();
        let frame = serde_json::json!({
            "app_frames":_counters.app_frames,"pointer_releases":_counters.pointer_releases,"key_presses":_counters.key_presses,
            "state":{"floor":shop.floor,"gold":shop.gold,"lives":h.run.lives(),"team":shop.team,"active":shop.active().len(),
            "offers":shop.offers.iter().map(|o|o.as_ref().map(|o|(&o.unit.body.hero,o.frozen))).collect::<Vec<_>>(),
            "beat":h.run.beat(),"beats":h.run.last().map(|r|r.report().frames.len()),"viewing":h.viewing,"pair":h.pair,
            "failed":h.failed,"phase":format!("{:?}",h.run.phase())},
            "controls":p.controls,"control_rects":p.control_rects,"text_rects":p.text_rects,"focused":p.focused,
            "editor":h.workspace.as_ref().map(|w| &w.editor.probe),
            "graphs":p.graphs,"card_rules":h.inspection.rules,"card_key":h.inspection.key,
            "portraits":s.portraits.iter().map(|(id,_,_,_)|{let e=h.cells[id.0 as usize];(e.hero,e.house(),e.tint())}).collect::<Vec<_>>(),
        });
        crate::arenaReviewFrame(&frame.to_string(), &h.checkpoint);
    }
}

#[cfg(test)]
mod tests;

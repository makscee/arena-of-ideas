//! Text-labelled study circles until the licensed library and renderer land.
use super::{Controls, Session};
use arena_core::constellation::{Direction, Graph, Node, NodeId};
use bevy_egui::egui::*;
use std::collections::BTreeMap;

const BG: Color32 = Color32::from_rgb(8, 14, 24);
const PANEL: Color32 = Color32::from_rgb(16, 26, 42);
const LINE: Color32 = Color32::from_rgb(56, 76, 100);
const GOLD: Color32 = Color32::from_rgb(255, 215, 144);
const MINT: Color32 = Color32::from_rgb(112, 228, 193);
const RED: Color32 = Color32::from_rgb(255, 149, 139);
const BLUE: Color32 = Color32::from_rgb(126, 207, 255);
const TEXT: Color32 = Color32::from_rgb(233, 239, 251);
const MUTED: Color32 = Color32::from_rgb(166, 185, 210);

fn name(n: &Node) -> &'static str {
    match n.key.as_str() {
        "wound" => "Ally Hurt",
        "strike" => "After Strike",
        "shot" => "Missile",
        "expose" => "Expose",
        "shield" => "Shield",
        "heal" => "Heal",
        "thorn" => "Thorns",
        _ => "?",
    }
}
fn color(n: &Node) -> Color32 {
    match n.key.as_str() {
        "heal" => MINT,
        "thorn" | "expose" => RED,
        "shot" => BLUE,
        _ => GOLD,
    }
}
fn output(n: &Node) -> &'static str {
    match n.key.as_str() {
        "shield" => "Hurt ally",
        "heal" => "Bearer",
        "thorn" => "On grant",
        "expose" => "Attacker",
        "shot" => "On apply",
        _ => "",
    }
}
fn hint(n: &Node) -> &'static str {
    match n.key.as_str() {
        "shield" => "Grant Thorns. On block, heal and expose.",
        "heal" => "Heal the bearer on each block.",
        "thorn" => "Thorns waits for HP loss.",
        "expose" => "Mark the attacker. Fire Missile on apply.",
        "shot" => "Hit the exposed attacker for 2 x 2.",
        _ => "",
    }
}
fn label(n: &Node) -> String {
    if n.amount == 0 {
        name(n).into()
    } else {
        format!("{} {}", name(n), n.amount)
    }
}

struct Board<'a> {
    ui: &'a mut Ui,
    controls: &'a mut Controls,
    bounds: Rect,
}

impl Board<'_> {
    fn panel(&self, r: Rect, stroke: Color32) {
        self.ui
            .painter()
            .rect(r, 9, PANEL, Stroke::new(1., stroke), StrokeKind::Inside);
    }
    fn text(&self, p: Pos2, t: impl ToString, size: f32, c: Color32) {
        self.ui
            .painter()
            .text(p, Align2::CENTER_CENTER, t, FontId::proportional(size), c);
    }
    fn hit(&mut self, id: &str, r: Rect, sense: Sense) -> Response {
        let c = r.center();
        self.controls.0.push((id.into(), c.x, c.y));
        self.ui
            .interact(r, Id::new(id), sense)
            .on_hover_cursor(CursorIcon::PointingHand)
    }
    fn button(&mut self, r: Rect, id: &str, t: &str, accent: Color32, enabled: bool) -> bool {
        let response = enabled.then(|| self.hit(id, r, Sense::click()));
        let hover = response
            .as_ref()
            .is_some_and(|v| v.hovered() || v.has_focus());
        let color = if enabled {
            accent
        } else {
            MUTED.gamma_multiply(0.55)
        };
        self.ui.painter().rect(
            r,
            7,
            if hover { LINE } else { PANEL },
            Stroke::new(
                1.,
                if enabled && accent != TEXT {
                    accent
                } else {
                    LINE
                },
            ),
            StrokeKind::Inside,
        );
        self.text(
            r.center(),
            t,
            if r.width() < 80. { 13. } else { 15. },
            color,
        );
        response.is_some_and(|v| v.clicked())
    }
    fn row(&self, y: f32, h: f32, i: usize, count: usize) -> Rect {
        let w = (self.bounds.width() + 6.) / count as f32;
        Rect::from_min_size(self.bounds.min + vec2(w * i as f32, y), vec2(w - 6., h))
    }
    fn line(&self, y: f32, t: impl ToString, size: f32, color: Color32) {
        self.text(
            pos2(self.bounds.center().x, self.bounds.top() + y),
            t,
            size,
            color,
        );
    }

    // One coordinate system for full graphs, status subsets and open sockets.
    fn graph(
        &mut self,
        area: Rect,
        g: &Graph,
        active: &[NodeId],
        compact: bool,
        edit: Option<&mut Session>,
    ) {
        let mut coords = BTreeMap::new();
        for n in &g.nodes {
            let at = if let Some((parent, dir)) = n.parent {
                let d = match dir {
                    Direction::Up => -Vec2::Y,
                    Direction::Down => Vec2::Y,
                    Direction::Left => -Vec2::X,
                    Direction::Right => Vec2::X,
                };
                coords[&parent] + d
            } else {
                Vec2::ZERO
            };
            coords.insert(n.id, at);
        }
        let mut range = Rect::NOTHING;
        for v in coords.values() {
            range.extend_with(v.to_pos2());
        }
        let step = vec2(
            (area.width() / (range.width() + 1.)).min(if compact { 40. } else { 128. }),
            (area.height() / (range.height() + 1.)).min(if compact { 36. } else { 88. }),
        );
        let center = |id| area.center() + (coords[&id] - range.center().to_vec2()) * step;
        let radius = if compact {
            (step.min_elem() * 0.39).min(13.)
        } else {
            17.
        };
        let mut edit = edit;
        let mut drop = None;
        for n in &g.nodes {
            let p = center(n.id);
            let empty = edit
                .as_ref()
                .is_some_and(|s| n.parent.is_some() && !s.run.placed.contains(&n.id));
            if empty
                && !edit
                    .as_ref()
                    .unwrap()
                    .run
                    .can_place(&edit.as_ref().unwrap().f, n.id)
            {
                continue;
            }
            let c = if empty { MINT } else { color(n) };
            let lit = active.contains(&n.id);
            if let Some((parent, dir)) = n.parent {
                let start = center(parent);
                let unit = (p - start).normalized();
                let gap = radius + 1.;
                let caption = if compact { 0. } else { 17. };
                let a = start + unit * (gap + if dir == Direction::Down { caption } else { 0. });
                let b = p - unit * (gap + if dir == Direction::Up { caption } else { 0. });
                self.ui.painter().arrow(
                    a,
                    b - a,
                    Stroke::new(if lit { 2.5 } else { 1.5 }, if lit { c } else { MUTED }),
                );
            }
            if lit {
                self.ui
                    .painter()
                    .circle_filled(p, radius + 4., c.gamma_multiply(0.3));
            }
            self.ui
                .painter()
                .circle(p, radius, if lit { c } else { BG }, Stroke::new(1.5, c));
            let letters = match n.key.as_str() {
                "wound" => "AH",
                "strike" => "AS",
                "shield" => "Sh",
                "thorn" => "Th",
                "shot" => "M",
                "expose" => "E",
                "heal" => "H",
                _ => "?",
            };
            self.text(
                p,
                if empty { "+" } else { letters },
                if compact { radius * 1.04 } else { 15. },
                if lit { BG } else { c },
            );
            if !compact {
                self.text(
                    p + vec2(0., radius + 10.),
                    if empty { output(n).into() } else { label(n) },
                    13.,
                    c,
                );
            }
            if let Some(s) = edit.as_deref_mut()
                && n.parent.is_some()
            {
                let r = Rect::from_center_size(
                    p + vec2(0., 5.),
                    vec2(step.x.min(88.) - 4., step.y.min(62.) - 2.),
                );
                if empty {
                    let resp = self.hit(&format!("slot-{}", n.key), r, Sense::click());
                    if (resp.clicked()
                        || self.ui.input(|i| {
                            i.pointer.any_released()
                                && i.pointer.interact_pos().is_some_and(|p| r.contains(p))
                        }))
                        && s.picked.is_some()
                    {
                        drop = Some(n.id);
                    }
                } else if self
                    .hit(&format!("return-{}", n.key), r, Sense::click())
                    .clicked()
                {
                    s.undo.push(s.run.clone());
                    s.run.remove(&s.f, n.id);
                    s.picked = None;
                    s.invalid = false;
                }
            }
        }
        if let (Some(s), Some(slot)) = (edit, drop)
            && let Some(id) = s.picked.take()
        {
            let old = s.run.clone();
            s.invalid = !s.run.place(&s.f, id, slot);
            if !s.invalid {
                s.undo.push(old);
            }
        }
    }

    fn shop(&mut self, s: &mut Session) {
        use super::Screen::*;
        let h = self.bounds.height();
        let done = matches!(s.run.screen, Next | Ready);
        let next = s.run.screen == Next;
        if done {
            self.line(
                82.,
                if next {
                    "Next shop  /  02"
                } else {
                    "Fusion complete"
                },
                24.,
                GOLD,
            );
            self.line(113., "Ally Hurt   ·   Support   4 / 1", 16., TEXT);
            let area = self.row(140., h - 315., 0, 1);
            self.panel(area, LINE);
            self.graph(area.shrink(8.), &s.run.graph(&s.f), &[], false, None);
            if next {
                if self.button(
                    self.row(h - 163., 42., 0, 1),
                    "stack-next",
                    if s.run.fourth_copy {
                        "Fourth copy stacked   ·   0 gold"
                    } else {
                        "Stack Missile to 3   ·   2g"
                    },
                    MINT,
                    !s.run.fourth_copy,
                ) {
                    s.run.fourth_copy = true;
                }
                self.line(
                    h - 100.,
                    "Last fight   ·   Missile dealt 4   ·   2 HP left",
                    14.,
                    TEXT,
                );
                if self.button(
                    self.row(h - 80., 48., 0, 1),
                    "replay",
                    "Replay last fight",
                    GOLD,
                    true,
                ) {
                    s.play(true);
                }
            } else {
                self.line(
                    h - 130.,
                    "All five abilities placed. Triple spent.",
                    15.,
                    MINT,
                );
                if self.button(self.row(h - 80., 48., 0, 1), "fight", "Fight", GOLD, true) {
                    s.play(false);
                }
            }
            return;
        }
        let offer = &s.f.offer;
        let bought = s.run.bought;
        self.line(
            79.,
            format!(
                "Shop  /  01      {} gold",
                if bought { 0 } else { offer.cost }
            ),
            21.,
            GOLD,
        );
        let a = self.row(109., 110., 0, 1);
        self.panel(a, if bought { MINT } else { GOLD });
        self.line(
            137.,
            if bought {
                "Fusion unlocked"
            } else {
                "Third copy   ·   Missile"
            },
            20.,
            if bought { MINT } else { TEXT },
        );
        self.line(
            167.,
            format!(
                "{} / 3 copies    ·    Level {}    ·    Missile {}",
                offer.copies + u8::from(bought),
                offer.copies + u8::from(bought),
                s.f.donor(bought).nodes[2].amount
            ),
            15.,
            TEXT,
        );
        self.line(
            195.,
            if bought {
                "One ready triple"
            } else {
                "Stack to upgrade Missile to 2"
            },
            14.,
            MUTED,
        );
        self.line(248., "Prepared units", 15., MUTED);
        let pair = [s.f.donor(bought), s.f.support()];
        for (i, g) in pair.iter().enumerate() {
            let a = self.row(269., h - 394., i, 2);
            self.panel(a, LINE);
            self.text(a.center_top() + vec2(0., 21.), name(&g.nodes[0]), 16., GOLD);
            self.graph(
                a.shrink2(vec2(6., 30.)).translate(vec2(0., 5.)),
                g,
                &[],
                true,
                None,
            );
            self.text(
                a.center_bottom() - vec2(0., 17.),
                if i == 0 {
                    "Expose + Missile"
                } else {
                    "Shield + Thorns + Heal"
                },
                12.,
                TEXT,
            );
        }
        if bought {
            if self.button(
                self.row(h - 86., 50., 0, 1),
                "fuse",
                "Fuse prepared units",
                MINT,
                true,
            ) {
                s.run.edit(&s.f);
            }
        } else if self.button(
            self.row(h - 86., 50., 0, 1),
            "buy",
            &format!("Stack third copy   ·   {}g", offer.cost),
            GOLD,
            true,
        ) {
            s.run.buy();
        }
    }

    fn fusion(&mut self, s: &mut Session) {
        let h = self.bounds.height();
        for (i, (id, t)) in [("strike", "After Strike"), ("wound", "Ally Hurt")]
            .iter()
            .enumerate()
        {
            let ally = i == 1;
            if self.button(
                self.row(59., 42., i, 2),
                id,
                t,
                if ally == s.run.ally { GOLD } else { TEXT },
                true,
            ) && s.run.ally != ally
            {
                s.run.ally = ally;
                s.picked = None;
                s.invalid = false;
            }
        }
        let area = self.row(114., h - 351., 0, 1);
        self.panel(area, LINE);
        let g = s.run.graph(&s.f);
        if s.run.ally {
            self.graph(area.shrink(5.), &s.f.build.clone(), &[], false, Some(s));
        } else {
            self.graph(area.shrink(6.), &g, &[], false, None);
        }
        let stock: Vec<_> =
            s.f.build
                .nodes
                .iter()
                .skip(1)
                .filter(|n| !g.nodes.iter().any(|a| a.id == n.id))
                .collect();
        self.line(
            h - 216.,
            format!("Inventory     ·     {} / 5 placed", 5 - stock.len()),
            14.,
            MUTED,
        );
        let mut hover = None;
        for (i, n) in stock.iter().enumerate() {
            let r = self.row(h - 197., 52., i, stock.len());
            let response = self.hit(&format!("item-{}", n.key), r, Sense::click_and_drag());
            if response.clicked() || response.drag_started() {
                s.picked = Some(n.id);
                s.invalid = false;
            }
            if response.hovered() {
                hover = Some(n.id);
            }
            self.panel(
                r,
                if s.picked == Some(n.id) {
                    color(n)
                } else {
                    LINE
                },
            );
            self.text(r.center() - vec2(0., 8.), name(n), 13., color(n));
            self.text(r.center() + vec2(0., 10.), n.amount, 13., TEXT);
            if response.dragged()
                && let Some(p) = response.interact_pointer_pos()
            {
                let painter = self
                    .ui
                    .ctx()
                    .layer_painter(LayerId::new(Order::Tooltip, Id::new("drag")));
                painter.text(
                    p - vec2(0., 22.),
                    Align2::CENTER_CENTER,
                    label(n),
                    FontId::proportional(16.),
                    color(n),
                );
            }
        }
        if stock.is_empty() {
            self.line(h - 171., "All five abilities placed", 16., MINT);
        }
        let tip = if !s.run.ally {
            "Choose Ally Hurt to build the counter."
        } else if s.invalid {
            "That circle needs a different output."
        } else if let Some(id) = s.picked.or(hover) {
            hint(s.f.node(id))
        } else if s.run.complete(&s.f) {
            "Tap a circle to return its branch."
        } else {
            "Drag a circle to + or tap both."
        };
        self.line(h - 124., tip, 14., if s.invalid { RED } else { TEXT });
        if self.button(self.row(h - 97., 40., 0, 3), "cancel", "Cancel", TEXT, true) {
            s.run = super::Run {
                bought: true,
                ..Default::default()
            };
            s.undo.clear();
            s.picked = None;
            s.invalid = false;
        }
        if self.button(
            self.row(h - 97., 40., 1, 3),
            "undo",
            "Undo",
            TEXT,
            s.run.ally && !s.undo.is_empty(),
        ) {
            s.run = s.undo.pop().unwrap();
            s.picked = None;
            s.invalid = false;
        }
        if self.button(
            self.row(h - 97., 40., 2, 3),
            "clear",
            "Clear",
            TEXT,
            s.run.ally && !s.run.placed.is_empty(),
        ) {
            s.undo.push(s.run.clone());
            s.run.placed.clear();
            s.picked = None;
            s.invalid = false;
        }
        if self.button(
            self.row(h - 48., 44., 0, 1),
            "confirm",
            "Confirm fusion",
            MINT,
            s.run.complete(&s.f),
        ) {
            s.run.confirm(&s.f);
            s.undo.clear();
            s.picked = None;
        }
    }

    fn battle(&mut self, s: &mut Session) {
        let h = self.bounds.height();
        let beat = &s.f.beats[s.run.beat];
        let graph = s.run.graph(&s.f);
        let mut active: Vec<_> = beat.waves.iter().flatten().filter_map(|e| e.node).collect();
        if beat.key == "wound" {
            active.push(graph.nodes[0].id);
        }
        let field_h = (h - 357.).min(282.);
        for (i, (unit, hp)) in beat.hp.iter().enumerate() {
            let r = self.row(62., field_h, i, 3);
            self.panel(r, LINE);
            let x = r.center().x;
            let y = r.top();
            self.text(
                pos2(x, y + 17.),
                ["Support", "Front ally", "Attacker"][i],
                15.,
                TEXT,
            );
            self.text(
                pos2(x, y + 40.),
                format!("{} HP", hp),
                16.,
                if i == 2 { RED } else { MINT },
            );
            for event in beat.waves.iter().flatten().filter(|e| e.target == *unit) {
                if event.hp_delta != 0 {
                    self.text(
                        pos2(x, y + 60.),
                        format!("{:+} HP", event.hp_delta),
                        14.,
                        if event.hp_delta < 0 { RED } else { MINT },
                    );
                }
            }
            if *unit == graph.owner {
                let box_r = Rect::from_min_max(
                    pos2(r.left() + 2., y + 75.),
                    r.right_bottom() - vec2(2., 6.),
                );
                if self.hit("full", box_r, Sense::click()).clicked() {
                    s.focus = None;
                    s.playing = false;
                }
                self.graph(box_r.shrink2(vec2(1., 16.)), &graph, &active, true, None);
                self.text(
                    box_r.center_bottom() - vec2(0., 10.),
                    "Ally Hurt",
                    13.,
                    GOLD,
                );
            }
            let mut top = y + 70.;
            for status in beat.statuses.iter().filter(|v| v.bearer == *unit) {
                let node = s.f.node(status.root);
                let height = if status.remaining.is_empty() {
                    43.
                } else {
                    (field_h - 126.).min(125.)
                };
                let box_r =
                    Rect::from_min_size(pos2(r.left() + 3., top), vec2(r.width() - 6., height));
                let selected = s.focus == Some(status.id);
                self.panel(box_r, if selected { GOLD } else { LINE });
                if self
                    .hit(&format!("inspect-{}", node.key), box_r, Sense::click())
                    .clicked()
                {
                    s.focus = Some(status.id);
                    s.playing = false;
                }
                if !status.remaining.is_empty() {
                    let mut fragment = graph.clone();
                    fragment
                        .nodes
                        .retain(|n| n.id == status.root || status.remaining.contains(&n.id));
                    fragment.nodes[0].parent = None;
                    let content =
                        Rect::from_min_max(box_r.min + vec2(3., 4.), box_r.max - vec2(3., 25.));
                    self.graph(content, &fragment, &active, true, None);
                }
                self.text(
                    box_r.center_bottom() - vec2(0., if height == 43. { 21. } else { 13. }),
                    format!("{} {}", name(node), status.charges),
                    13.,
                    color(node),
                );
                top += height + 6.;
            }
        }
        let y = field_h + 77.;
        for (i, b) in s.f.beats.iter().enumerate() {
            if self.button(
                self.row(y, 39., i, s.f.beats.len()),
                &b.key,
                ["Wound", "Grant", "Block", "Impact"][i],
                if i == s.run.beat { GOLD } else { TEXT },
                true,
            ) {
                s.run.beat = i;
                s.playing = false;
                s.focus = None;
                s.elapsed = 0.;
            }
        }
        let (a, b) = match beat.key.as_str() {
            "wound" => ("Front ally loses 1 HP.", "Ally Hurt fires from support."),
            "grant" => (
                "Shield 2 grants Thorns 1.",
                "The two statuses stay separate.",
            ),
            "block" => (
                "Shield stops 1. Heal and Expose fire.",
                "No HP lost, so no retaliation.",
            ),
            _ => (
                "Missile 2 spends Expose 1 for 4.",
                "Shield 1 and Thorns 1 remain.",
            ),
        };
        self.line(y + 63., a, 16., TEXT);
        self.line(y + 85., b, 14., MUTED);
        let focus = beat.statuses.iter().find(|t| Some(t.id) == s.focus);
        let lens = self.row(y + 99., 73., 0, 1);
        self.panel(lens, LINE);
        let (title, first, second) = match focus.map(|t| s.f.node(t.root).key.as_str()) {
            Some("shield") => (
                "Shield  /  on each block",
                "Heal bearer + expose attacker.",
                "Expose fires Missile. Grant is spent.",
            ),
            Some("thorn") => (
                "Thorns  /  on HP loss",
                "Retaliate for 1 against the attacker.",
                "No further branches.",
            ),
            Some("expose") => (
                "Expose  /  one charge",
                "Double the next hit on the attacker.",
                "Missile fires on application.",
            ),
            _ => (
                "Ally Hurt  /  full build",
                "Shield grants Thorns. Block heals",
                "and exposes. Expose fires Missile.",
            ),
        };
        self.line(y + 114., title, 15., GOLD);
        self.line(y + 136., first, 14., TEXT);
        self.line(y + 156., second, 14., TEXT);
        let last = s.run.beat + 1 == s.f.beats.len();
        if self.button(
            self.row(h - 101., 42., 0, 3),
            "pause",
            if s.playing { "Pause" } else { "Resume" },
            TEXT,
            !last,
        ) {
            s.playing = !s.playing;
        }
        if self.button(self.row(h - 101., 42., 1, 3), "step", "Step", TEXT, !last) {
            s.run.beat += 1;
            s.elapsed = 0.;
            s.playing = false;
            s.focus = None;
        }
        if self.button(
            self.row(h - 101., 42., 2, 3),
            "replay",
            "Replay",
            GOLD,
            true,
        ) {
            s.play(true);
        }
        if self.button(
            self.row(h - 50., 44., 0, 1),
            "next",
            "Next shop",
            MINT,
            last,
        ) {
            s.run.advance(&s.f);
            s.playing = false;
            s.focus = None;
        }
    }
}

pub(super) fn show(ctx: &Context, s: &mut Session, controls: &mut Controls) {
    use super::Screen::*;
    CentralPanel::default()
        .frame(Frame::NONE.fill(BG))
        .show(ctx, |ui| {
            let screen = ui.max_rect();
            let size = vec2(
                (screen.width() - 18.).min(620.),
                (screen.height() - 12.).clamp(546., 722.),
            );
            let bounds = Rect::from_center_size(screen.center(), size);
            let mut b = Board {
                ui,
                controls,
                bounds,
            };
            let title = match s.run.screen {
                Shop | Next => "SHOP",
                Ready => "TEAM",
                Fusion => "FUSION",
                Battle if s.run.replaying => "REPLAY",
                Battle => "BATTLE",
            };
            b.text(bounds.left_top() + vec2(46., 23.), title, 18., GOLD);
            b.text(
                bounds.center_top() + vec2(0., 23.),
                format!("Study  ·  {}", s.f.seed),
                13.,
                MUTED,
            );
            if b.button(
                Rect::from_min_size(bounds.right_top() - vec2(74., -3.), vec2(74., 40.)),
                "reset",
                "Reset",
                TEXT,
                true,
            ) {
                *s = Session::new("shop", "");
            }
            match s.run.screen {
                Shop | Ready | Next => b.shop(s),
                Fusion => b.fusion(s),
                Battle => b.battle(s),
            }
        });
}

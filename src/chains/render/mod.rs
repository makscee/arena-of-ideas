//! Native 3D tabletop + letterboxed 2D HUD primitives shared by shop and battle.
//! Hit testing, keyboard order, 3D cards, shadows, beams, connectors, and HUD come from `Scene`.

use super::{app::Action, model::*};
use bevy::{prelude::*, text::LineHeight};
use std::collections::HashMap;

pub(crate) mod card_tex;
pub(crate) mod depth;
mod face;
mod motion;
pub(crate) mod table3d;
#[cfg(test)]
mod tests;

pub use face::{ChainCardFace, RuleTone, bright_ink, rule_styled, tone_color};
pub(crate) use motion::Motion;
pub(crate) use table3d::{
    Table3dState, animate_table3d, fit_table_stage, reconcile_table3d, setup_table3d,
};

pub const DESIGN: Vec2 = Vec2::new(1920., 1080.);
pub const INK: u32 = 0x080a14;
pub const PANEL: u32 = 0x101424;
pub const LINE: u32 = 0x48465a;
pub const TEXT: u32 = 0xf0e5cd;
pub const MUTED: u32 = 0xafaec1;
pub const GOLD: u32 = 0xefc278;
pub const BLUE: u32 = 0x83bde9;
pub const GREEN: u32 = 0x89cda0;
pub const ROSE: u32 = 0xec897b;

pub fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn ink(id: Id) -> u32 {
    match id.def().family {
        "Cobalt" => 0x81bfee,
        "Crimson" => 0xef8070,
        "Solar" => GOLD,
        "Emerald" => 0x89d7aa,
        _ => 0xd4a0ed,
    }
}

#[derive(Resource)]
pub struct Art {
    pub(crate) sky: Handle<Image>,
    serif: Handle<Font>,
    title: Handle<Font>,
    body: Handle<Font>,
}

impl Art {
    pub(crate) fn load(assets: &AssetServer) -> Self {
        Self {
            sky: assets.load("chains/Firmament.png"),
            serif: assets.load("fonts/PTSerif-Bold.ttf"),
            title: assets.load("fonts/UnifrakturCook-Bold.ttf"),
            body: assets.load("fonts/DejaVuSans-Bold.ttf"),
        }
    }

    fn font(&self, role: Type, font_size: f32) -> TextFont {
        let (font, weight) = match role {
            Type::Serif => (&self.serif, FontWeight::BOLD),
            Type::Ui => (&self.body, FontWeight::BOLD),
            Type::Title => (&self.title, FontWeight::BOLD),
        };
        TextFont {
            font: font.clone(),
            font_size,
            weight,
            ..default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area(pub f32, pub f32, pub f32, pub f32);

impl Area {
    pub fn center(self) -> Vec2 {
        Vec2::new(self.0 + self.2 / 2., self.1 + self.3 / 2.)
    }

    pub fn size(self) -> Vec2 {
        Vec2::new(self.2, self.3)
    }

    pub(crate) fn node(self) -> Node {
        Node {
            position_type: PositionType::Absolute,
            left: px(self.0),
            top: px(self.1),
            width: px(self.2),
            height: px(self.3),
            ..default()
        }
    }

    pub fn inset(self, n: f32) -> Self {
        Self(self.0 + n, self.1 + n, self.2 - n * 2., self.3 - n * 2.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Type {
    Ui,
    Serif,
    Title,
}

impl Type {
    fn leading(self) -> LineHeight {
        LineHeight::RelativeToFont(1.16)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Fill(u32),
    FillAlpha(u32, f32),
    Plaque(u32, u32, f32),
    Inlay(u32),
    Text(String, f32, u32, bool, Type),
}

/// A 3D card placed on the tabletop at design rect `area`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneCard {
    pub area: Area,
    pub card: Card,
    pub active: bool,
    pub offer: bool,
}

/// Visual directional chain-flow connector between board cells (used by Shop & Battle routes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardConnector {
    /// Start point in 1920×1080 design coordinates.
    pub from: Vec2,
    /// End point in 1920×1080 design coordinates.
    pub to: Vec2,
    /// Accent RGB hex color (e.g., `GOLD`, `BLUE`, `GREEN`).
    pub color: u32,
    /// Animated travelling pulse intensity (`0.0..=1.0`).
    pub pulse: f32,
    /// True to curve cleanly over empty gaps (e.g., `Bridge` jumps).
    pub arched: bool,
    /// Chain lane index (`1..=3`) for clean separation when chains share edges.
    pub chain: u8,
}

/// Semantic battle / choreography beam types for Wave 3 battle playback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BeamKind {
    Handoff,
    Damage,
    Buff,
    Curse,
    BreakShield,
    Steal,
    SettlementShield,
    SettlementScore,
}

impl BeamKind {
    pub fn default_color(self) -> u32 {
        match self {
            Self::Handoff => GOLD,
            Self::Damage => 0xff624e,
            Self::Buff => GREEN,
            Self::Curse => 0xcf7ef5,
            Self::BreakShield => 0xffa64d,
            Self::Steal => BLUE,
            Self::SettlementShield => 0x6cd4ff,
            Self::SettlementScore => 0xffe078,
        }
    }
}

/// Typed 3D/stage source-to-target directional beam or arc.
#[derive(Clone, Debug, PartialEq)]
pub struct Beam {
    pub from: Vec2,
    pub to: Vec2,
    pub kind: BeamKind,
    /// Travel/reveal progress `0.0..=1.0`.
    pub progress: f32,
    /// Optional explicit color override (`None` uses `kind.default_color()`).
    pub color: Option<u32>,
    /// Optional short label near beam impact/apex (e.g., `Some("6".into())`).
    pub label: Option<String>,
}

/// Per-card 3D presentation pose & shader overrides (lift, lunge, hit flash, shake, dim).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardFx {
    /// Extra 3D Z-lift in world units.
    pub z_lift: f32,
    /// Design-space 2D lunge offset toward target/opponent.
    pub lunge: Vec2,
    /// Archival hit flash `0.0..=1.0` (`u.fx.x`).
    pub hit_flash: f32,
    /// Micro-shake amplitude in design px.
    pub shake: f32,
    /// Dimmed / off-route desaturation tint `0.0..=1.0` (`u.fx.w`).
    pub dim: f32,
    /// Optional visual scale multiplier (`<= 0.0` defaults to `1.0`).
    pub scale: f32,
    /// Optional perimeter highlight glow `0.0..=1.0` (`u.fx.z`).
    pub glow: f32,
}

/// Interactive zoomed 3D inspect card rendered centered on Layer 1 above a crisp dark scrim.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoomCard {
    pub card: Card,
    pub caption: Option<String>,
    pub note: Option<String>,
    pub center: Option<Vec2>,
    pub scale: Option<f32>,
}

/// Floating non-overlapping resource/status delta badge (`-3 Mana`, `-4 Shield`, `+3 Hit`, etc.).
#[derive(Clone, Debug, PartialEq)]
pub struct DeltaBadge {
    pub at: Vec2,
    pub text: String,
    pub color: u32,
    /// Optional rise progress `0.0..=1.0` (`None` rests cleanly at `0.35` above anchor).
    pub progress: Option<f32>,
}

/// Lifted 3D drag ghost following the pointer with velocity tilt and lifted drop shadow.
#[derive(Clone, Debug, PartialEq)]
pub struct DragGhost {
    pub card: Card,
    pub pos: Vec2,
    pub label: Option<String>,
    pub valid: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub cards: Vec<SceneCard>,
    pub hovered_card: Option<Area>,
    pub board_connectors: Vec<BoardConnector>,
    pub beams: Vec<Beam>,
    pub card_fx: Vec<(Area, CardFx)>,
    pub zoom_card: Option<ZoomCard>,
    pub deltas: Vec<DeltaBadge>,
    pub drag_ghost: Option<DragGhost>,
    items: Vec<(Area, Item)>,
    pub targets: Vec<(Area, Action)>,
}

#[derive(Clone, Debug, PartialEq)]
struct ZoomHudCaption {
    caption: Option<String>,
    note: Option<String>,
    center: Option<Vec2>,
    scale: Option<f32>,
}

/// Snapshot of only the 2D HUD layer so hovering a 3D card never forces a 2D HUD despawn/respawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HudSnapshot {
    items: Vec<(Area, Item)>,
    deltas: Vec<DeltaBadge>,
    zoom_caption: Option<ZoomHudCaption>,
    drag_label: Option<(Vec2, String, bool)>,
    beam_labels: Vec<(Vec2, String, u32)>,
}

impl Scene {
    pub fn fill(&mut self, a: Area, c: u32) {
        self.items.push((a, Item::Fill(c)));
    }

    pub fn fill_alpha(&mut self, a: Area, c: u32, alpha: f32) {
        self.items.push((a, Item::FillAlpha(c, alpha)));
    }

    pub fn border(&mut self, Area(x, y, w, h): Area, n: f32, c: u32) {
        for a in [
            Area(x, y, w, n),
            Area(x, y + h - n, w, n),
            Area(x, y, n, h),
            Area(x + w - n, y, n, h),
        ] {
            self.fill(a, c);
        }
    }

    pub fn text(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        let s = s.into();
        let role = if s.is_ascii() || s.chars().all(|c| c.is_ascii() || "·½×–’".contains(c))
        {
            Type::Serif
        } else {
            Type::Ui
        };
        self.items.push((a, Item::Text(s, size, c, false, role)));
    }

    pub fn center(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, Type::Ui)));
    }

    pub fn title(&mut self, a: Area, s: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(s.into(), size, c, true, Type::Title)));
    }

    pub fn serif(&mut self, a: Area, name: impl Into<String>, size: f32, c: u32) {
        self.items
            .push((a, Item::Text(name.into(), size, c, true, Type::Serif)));
    }

    pub fn panel(&mut self, a: Area) {
        self.items.push((a, Item::Plaque(0x0b1020, 0x443d35, 0.82)));
    }

    pub fn diamond(&mut self, x: f32, y: f32, r: f32, c: u32) {
        self.items
            .push((Area(x - r, y - r, 2. * r, 2. * r), Item::Inlay(c)));
    }

    pub fn divider(&mut self, x: f32, y: f32, w: f32) {
        self.fill(Area(x, y, w, 1.5), 0x6b5537);
        self.diamond(x + w * 0.5, y, 5., 0xbd9354);
        self.diamond(x + w * 0.5, y, 2.5, INK);
    }

    pub fn heading(&mut self, x: f32, w: f32, text: &str, c: u32) {
        for dx in [x, x + w * 0.5 + 155.] {
            self.fill(Area(dx, 41., w * 0.5 - 155., 1.5), 0x775e3d);
        }
        for dx in [-138., 138.] {
            self.diamond(x + w * 0.5 + dx, 42., 4., GOLD);
        }
        self.title(Area(x, 3., w, 70.), text, 47., c);
    }

    pub fn rail(&mut self) {
        for x in [882., 1037.] {
            self.fill(Area(x, 22., 1., 952.), 0x453e34);
            for y in [22., 974.] {
                self.diamond(x, y, 3.8, 0xb58a50);
            }
        }
        self.divider(900., 6., 120.);
    }

    pub fn button(&mut self, a: Area, name: &str, action: Action, enabled: bool, primary: bool) {
        let (bg, fg) = match (enabled, primary) {
            (false, _) => (0x090b14, 0x848399),
            (true, true) => (0x422a12, 0xffe1a1),
            _ => (0x11182a, TEXT),
        };
        let rim = match (enabled, primary) {
            (true, true) => 0xc5964e,
            (true, false) => 0x555d77,
            _ => 0x282b3c,
        };
        self.items.push((a, Item::Plaque(bg, rim, 0.95)));
        if primary && enabled {
            self.border(a.inset(4.), 1., 0x8c6335);
        }
        if name
            .chars()
            .any(|c| matches!(c, '↑' | '→' | '↓' | '←' | '⌫'))
        {
            self.center(a, name, 19., fg);
        } else {
            self.serif(a, name, if primary { 21. } else { 19. }, fg);
        }
        if enabled {
            self.targets.push((a, action));
        }
    }

    /// Clean price tag anchored below a shop card frame (never overlapping the portrait).
    pub fn price_below(&mut self, area: Area, cost: u32, affordable: bool) {
        let tag_w = 54.;
        let tag_h = 20.;
        let tag = Area(
            area.0 + (area.2 - tag_w) * 0.5,
            area.1 + area.3 + 1.,
            tag_w,
            tag_h,
        );
        self.items.push((
            tag,
            Item::Plaque(
                0x070912,
                if affordable { 0xb58b45 } else { LINE },
                0.96,
            ),
        ));
        self.serif(
            tag,
            format!("{cost}g"),
            15.,
            if affordable { GOLD } else { MUTED },
        );
    }

    /// Legacy shop price helper — delegates to `price_below` so prices stay off card artwork.
    pub fn price(&mut self, area: Area, cost: u32, affordable: bool) {
        self.price_below(area, cost, affordable);
    }

    /// Adds a directional board chain-flow connector between two design-space points.
    pub fn board_connector(
        &mut self,
        from: Vec2,
        to: Vec2,
        color: u32,
        pulse: f32,
        arched: bool,
        chain: u8,
    ) {
        self.board_connectors.push(BoardConnector {
            from,
            to,
            color,
            pulse,
            arched,
            chain,
        });
    }

    /// Adds a typed 3D directional beam/arc between two design-space points.
    pub fn beam(&mut self, beam: Beam) {
        self.beams.push(beam);
    }

    /// Attaches or replaces per-card 3D pose/shader overrides for `area`.
    pub fn set_card_fx(&mut self, area: Area, fx: CardFx) {
        if let Some((_, existing)) = self.card_fx.iter_mut().find(|(a, _)| *a == area) {
            *existing = fx;
        } else {
            self.card_fx.push((area, fx));
        }
    }

    /// Reads the active `CardFx` for `area` (or default zero overrides).
    pub fn card_fx_for(&self, area: Area) -> CardFx {
        self.card_fx
            .iter()
            .find(|(a, _)| *a == area)
            .map(|(_, fx)| *fx)
            .unwrap_or_default()
    }

    /// Sets the centered interactive 3D zoomed inspect card.
    pub fn set_zoom_card(&mut self, zoom: ZoomCard) {
        self.zoom_card = Some(zoom);
    }

    /// Adds a floating resource/status delta badge (auto-stacked to prevent overlap).
    pub fn delta(
        &mut self,
        at: Vec2,
        text: impl Into<String>,
        color: u32,
        progress: Option<f32>,
    ) {
        self.deltas.push(DeltaBadge {
            at,
            text: text.into(),
            color,
            progress,
        });
    }

    /// Sets the lifted 3D drag ghost rendered on the overlay camera.
    pub fn set_drag_ghost(&mut self, ghost: DragGhost) {
        self.drag_ghost = Some(ghost);
    }

    pub fn has(&self, action: Action) -> bool {
        self.targets.iter().any(|t| t.1 == action)
    }

    pub fn hit(&self, p: Vec2) -> Option<Action> {
        self.targets
            .iter()
            .rev()
            .find(|(Area(x, y, w, h), _)| p.x >= *x && p.x < x + w && p.y >= *y && p.y < y + h)
            .map(|t| t.1)
    }

    pub fn highlight(&mut self, hover: Option<Action>, focus: Option<Action>) {
        self.hovered_card = None;
        for (a, c) in [(hover, BLUE), (focus, GOLD)] {
            if let Some((area, _)) = self.targets.iter().find(|t| Some(t.1) == a) {
                if a == hover && self.cards.iter().any(|f| f.area == *area) {
                    self.hovered_card = Some(*area);
                } else {
                    self.border(area.inset(-2.), 2., c);
                }
            }
        }
    }

    pub(crate) fn hud_snapshot(&self) -> HudSnapshot {
        let beam_labels = self
            .beams
            .iter()
            .filter_map(|b| {
                let text = b.label.clone()?;
                let mid = (b.from + b.to) * 0.5 - Vec2::Y * 28.0;
                Some((mid, text, b.color.unwrap_or_else(|| b.kind.default_color())))
            })
            .collect();
        HudSnapshot {
            items: self.items.clone(),
            deltas: self.deltas.clone(),
            zoom_caption: self.zoom_card.as_ref().map(|z| ZoomHudCaption {
                caption: z.caption.clone(),
                note: z.note.clone(),
                center: z.center,
                scale: z.scale,
            }),
            drag_label: self.drag_ghost.as_ref().and_then(|g| {
                g.label
                    .as_ref()
                    .map(|l| (g.pos, l.clone(), g.valid))
            }),
            beam_labels,
        }
    }

    /// Rebuilds only the 2D HUD children under the persistent letterboxed `CoreHudRoot`.
    /// 3D cards, shadows, connectors, beams, drag ghost, and zoom card are reconciled separately
    /// by `reconcile_table3d` with zero despawn/respawn on hover.
    pub(crate) fn populate_hud(
        &self,
        commands: &mut Commands,
        hud_root: Entity,
        art: &Art,
        motion: &Motion,
    ) {
        commands.entity(hud_root).despawn_related::<Children>();
        commands.entity(hud_root).with_children(|root| {
            for (a, item) in &self.items {
                paint(root, *a, item, art);
            }

            // Beam apex labels (if any declarative beam carries a label)
            for b in &self.beams {
                if let Some(label) = &b.label {
                    let mid = (b.from + b.to) * 0.5 - Vec2::Y * 28.0;
                    let col = b.color.unwrap_or_else(|| b.kind.default_color());
                    spawn_chip(root, mid, label, col, art);
                }
            }

            // Non-overlapping floating resource delta badges
            for (pos, badge) in layout_deltas(&self.deltas) {
                spawn_chip(root, pos, &badge.text, badge.color, art);
            }

            // Transient motion notes (e.g., "+1 gold", "Infused", "+3 score")
            motion.spawn_notes(root, art);

            // Lifted 3D drag ghost caption chip anchored cleanly below (or above near bottom edge)
            if let Some(ghost) = &self.drag_ghost
                && let Some(label) = &ghost.label
            {
                let chip_y = if ghost.pos.y + 158.0 > 1024.0 {
                    (ghost.pos.y - 164.0).max(28.0)
                } else {
                    ghost.pos.y + 158.0
                };
                let chip_x = ghost.pos.x.clamp(120.0, 1800.0);
                spawn_chip(
                    root,
                    Vec2::new(chip_x, chip_y),
                    label,
                    if ghost.valid { GOLD } else { ROSE },
                    art,
                );
            }

            // Interactive 3D zoom card dark scrim & crisp caption/note pills (the 3D card itself
            // renders above this scrim on Layer 1 via OverlayTableCamera).
            if let Some(zoom) = &self.zoom_card {
                root.spawn((
                    Area(0., 0., DESIGN.x, DESIGN.y).node(),
                    BackgroundColor(Color::srgba(0.010, 0.014, 0.038, 0.91)),
                ));
                let center = zoom.center.unwrap_or(Vec2::new(DESIGN.x * 0.5, 520.0));
                let scale = zoom.scale.unwrap_or(1.85);
                let half_h = card_tex::CARD_DESIGN_H * scale * 0.5;
                if let Some(caption) = &zoom.caption {
                    let cap_y = (center.y - half_h - 60.0).max(16.0);
                    let pill_w = (caption.chars().count() as f32 * 13.5 + 56.0).clamp(320.0, 920.0);
                    let pill = Area((DESIGN.x - pill_w) * 0.5, cap_y, pill_w, 46.0);
                    paint(root, pill, &Item::Plaque(0x060914, 0x6b5431, 0.96), art);
                    paint(
                        root,
                        pill,
                        &Item::Text(caption.clone(), 23., GOLD, true, Type::Serif),
                        art,
                    );
                }
                if let Some(note) = &zoom.note {
                    let note_y = (center.y + half_h + 22.0).min(1018.0);
                    let pill_w = (note.chars().count() as f32 * 10.2 + 44.0).clamp(320.0, 820.0);
                    let pill = Area((DESIGN.x - pill_w) * 0.5, note_y, pill_w, 38.0);
                    paint(root, pill, &Item::Plaque(0x060914, 0x353b52, 0.94), art);
                    paint(
                        root,
                        pill,
                        &Item::Text(note.clone(), 18.5, MUTED, true, Type::Serif),
                        art,
                    );
                }
            }
        });
    }
}

/// Resolves vertical stacking for `DeltaBadge`s so simultaneous deltas at the same anchor
/// never overlap and always remain inside the 1920×1080 design bounds.
pub(crate) fn layout_deltas(deltas: &[DeltaBadge]) -> Vec<(Vec2, &DeltaBadge)> {
    let mut placed: Vec<(Vec2, &DeltaBadge)> = Vec::with_capacity(deltas.len());
    for badge in deltas {
        let rise = badge.progress.unwrap_or(0.35).clamp(0.0, 1.0);
        let mut pos = Vec2::new(badge.at.x, badge.at.y - rise * 44.0);
        // Push upward cleanly if overlapping any previously placed chip.
        for _ in 0..8 {
            let clash = placed
                .iter()
                .any(|(p, _)| (p.x - pos.x).abs() < 130.0 && (p.y - pos.y).abs() < 34.0);
            if !clash {
                break;
            }
            pos.y -= 36.0;
        }
        pos.x = pos.x.clamp(80.0, DESIGN.x - 80.0);
        pos.y = pos.y.clamp(24.0, DESIGN.y - 24.0);
        placed.push((pos, badge));
    }
    placed
}

fn spawn_chip(root: &mut ChildSpawnerCommands, pos: Vec2, label: &str, c: u32, art: &Art) {
    let width = (label.chars().count() as f32 * 10.6 + 26.).clamp(88., 310.);
    let x = (pos.x - width * 0.5).clamp(8., DESIGN.x - 8. - width);
    let y = (pos.y - 16.).clamp(8., DESIGN.y - 40.);
    root.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(5.)),
            ..Area(x, y, width, 32.).node()
        },
        BackgroundColor(color(INK).with_alpha(0.95)),
        BorderColor::all(color(c)),
    ))
    .with_child((
        Text::new(label.to_owned()),
        art.font(Type::Serif, 17.5),
        TextColor(color(c)),
    ));
}

fn paint(root: &mut ChildSpawnerCommands, a: Area, item: &Item, art: &Art) {
    match item {
        Item::Inlay(c) => {
            root.spawn((
                a.node(),
                BackgroundColor(color(*c)),
                UiTransform::from_rotation(Rot2::degrees(45.)),
            ));
        }
        Item::Plaque(bg, rim, alpha) => {
            root.spawn((
                Node {
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(3.)),
                    ..a.node()
                },
                BackgroundColor(color(*bg).with_alpha(*alpha)),
                BorderColor::all(color(*rim)),
            ));
        }
        Item::Fill(c) => {
            root.spawn((a.node(), BackgroundColor(color(*c))));
        }
        Item::FillAlpha(c, alpha) => {
            root.spawn((a.node(), BackgroundColor(color(*c).with_alpha(*alpha))));
        }
        Item::Text(s, size, c, center, role) => {
            let align = if *center {
                Justify::Center
            } else {
                Justify::Left
            };
            root.spawn(Node {
                align_items: AlignItems::Center,
                justify_content: if *center {
                    JustifyContent::Center
                } else {
                    JustifyContent::Start
                },
                ..a.node()
            })
            .with_child((
                Text::new(s.clone()),
                Label,
                art.font(*role, *size),
                TextColor(color(*c)),
                TextLayout::new_with_justify(align),
                role.leading(),
            ));
        }
    }
}

pub fn square(right: bool, i: usize) -> Area {
    Area(
        if right { 1052. } else { 34. } + (i % 4) as f32 * 212.,
        104. + (i / 4) as f32 * 298.,
        198.,
        278.,
    )
}

pub fn slot(s: &mut Scene, a: Area, label: &str, entry: bool) {
    let Area(x, y, w, h) = a;
    let c = if entry { 0xc69b59 } else { 0x535973 };
    let rim = if entry { 0x685131 } else { 0x252b42 };
    s.items.push((
        a,
        Item::Plaque(
            if entry { 0x22190f } else { 0x060918 },
            rim,
            if entry { 0.64 } else { 0.33 },
        ),
    ));
    for dx in [0., w - 2.] {
        for dy in [0., h - 2.] {
            s.fill(Area(x + dx * 0.89, y + dy, w - 0.89 * (w - 2.), 2.), c);
            s.fill(Area(x + dx, y + dy * 0.92, 2., h - 0.92 * (h - 2.)), c);
        }
    }
    let p = a.center();
    if label.len() == 2 {
        s.diamond(p.x, p.y - 13., 9., c);
        s.diamond(p.x, p.y - 13., 7., INK);
        s.fill(Area(p.x - 1., p.y - 34., 2., 13.), c);
        s.fill(Area(p.x - 1., p.y - 5., 2., 13.), c);
        s.serif(
            Area(x, p.y + 10., w, 36.),
            label,
            20.,
            if entry { GOLD } else { 0x9093aa },
        );
    } else {
        s.serif(a, label, 20., MUTED);
    }
}

pub fn board(s: &mut Scene, right: bool, b: &Board, active: Option<usize>, round: u8) {
    for (i, c) in b.iter().enumerate() {
        let a = square(right, i);
        if let Some(card) = c {
            ChainCardFace {
                card: *card,
                active: active == Some(i),
                offer: false,
            }
            .draw(s, a)
        } else {
            slot(s, a, &coord(i), i == 4)
        }
    }
    let x = square(right, 0).0;
    if right {
        s.center(Area(x - 19., 518., 20., 44.), "→", 19., GOLD);
    } else {
        s.center(Area(x - 33., 518., 32., 44.), "→", 28., GOLD);
    }
    for (y, at, arrow) in [(69., 3, "↓"), (978., 5, "↑")] {
        let open = round >= at;
        s.center(
            Area(x + 636., y, 198., 32.),
            if open {
                arrow.to_string()
            } else {
                format!("{arrow}   Round {at}")
            },
            17.,
            if open { GOLD } else { MUTED },
        );
    }
}

//! In-Game Bevy Portrait Forge v2 DAW Overlay (`F` key or `Forge` dock button).
//! Styled directly from `assets/ui_tokens.json` (`arena_card_render::theme::UiTokens`),
//! driving the exact same `ForgeSession` engine that renders cards on the tabletop.

use std::time::Instant;

use arena_card_render::aura::{CachedAuraChrome, composite_aura_forge_into};
use arena_card_render::badges::{H as CARD_H, W as CARD_W};
use arena_card_render::forge::{
    DistortNode, EmitterMode, FORGE_H, FORGE_W, ForgeChain, ForgePatch, ForgeSession, PrintMode,
    WarpMode, WorldMode, color_starter_chain, color_starter_patches,
};
use arena_card_render::frame::{CachedUnitChrome, composite_unit_forge_into};
use arena_card_render::theme::{UiTokens, parse_hex_srgba};
use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    input::mouse::MouseWheel,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::UiGlobalTransform,
};

use crate::{
    board::{
        CARD_H as CARD_WORLD_H, CARD_W as CARD_WORLD_W, CardMeshes, INSPECT_SCALE, INSPECT_Z,
        REST_Z, SHADOW_Z, TableCamera, cursor_on_plane_z,
    },
    card_ui::{CardArtEngine, CardFonts},
    cards::{AURAS, AuraDef, CardColor, CardDef, TOKENS, starter_cards, token_card},
    hud::Stage,
    layout::{CAM_Z, DESIGN_H, DESIGN_W},
    materials::{CardSurfaceMaterial, ShadowMaterial},
};

fn hex_color(hex: &str, fallback: Color) -> Color {
    parse_hex_srgba(hex)
        .map(|[r, g, b, a]| Color::srgba(r, g, b, a))
        .unwrap_or(fallback)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeParam {
    Frame,
    Thorns,
    Twist,
    Decay,
    Yaw,
    Pitch,
    Horizon,
    Density,
    Backlight,
    Crush,
    Rim,
    EmitInt,
    PrintPitch,
    PrintCut,
    PrintWeight,
    ChromaSplit,
    Bloom,
    FilmDust,
    DistortA,
    DistortB,
    DistortC,
    DistortD,
}

impl ForgeParam {
    fn range(self, distort: Option<&DistortNode>) -> (f32, f32) {
        match self {
            Self::Frame => (0.55, 1.55),
            Self::Thorns => (0.0, 1.0),
            Self::Twist => (-0.75, 0.75),
            Self::Decay => (0.0, 1.0),
            Self::Yaw => (-75.0, 75.0),
            Self::Pitch => (-45.0, 45.0),
            Self::Horizon => (0.15, 0.85),
            Self::Density => (0.15, 1.45),
            Self::Backlight => (0.0, 1.2),
            Self::Crush => (0.0, 0.85),
            Self::Rim => (0.0, 1.6),
            Self::EmitInt => (0.0, 1.3),
            Self::PrintPitch => (1.0, 5.5),
            Self::PrintCut => (-0.35, 0.35),
            Self::PrintWeight => (0.45, 1.55),
            Self::ChromaSplit => (0.0, 1.0),
            Self::Bloom => (0.0, 1.0),
            Self::FilmDust => (0.0, 1.0),
            Self::DistortA => match distort {
                Some(DistortNode::ScanTear { .. }) => (2.0, 18.0),
                Some(DistortNode::EchoCascade { .. }) => (1.0, 7.0),
                Some(DistortNode::FieldWarp { .. }) => (0.0, 1.0),
                Some(DistortNode::Scatter { .. }) => (0.0, 1.0),
                None => (0.0, 1.0),
            },
            Self::DistortB => match distort {
                Some(DistortNode::ScanTear { .. }) => (0.0, 1.0),
                Some(DistortNode::EchoCascade { .. }) => (0.1, 1.2),
                Some(DistortNode::FieldWarp { .. }) => (0.3, 2.2),
                Some(DistortNode::Scatter { .. }) => (0.0, 1.0),
                None => (0.0, 1.0),
            },
            Self::DistortC => match distort {
                Some(DistortNode::ScanTear { .. }) => (0.0, 1.0),
                Some(DistortNode::EchoCascade { .. }) => (-180.0, 180.0),
                Some(DistortNode::Scatter { .. }) => (0.0, 1.0),
                _ => (0.0, 1.0),
            },
            Self::DistortD => (0.0, 1.0),
        }
    }

    fn get(self, c: &ForgeChain, d_idx: usize) -> f32 {
        match self {
            Self::Frame => c.subject.scale,
            Self::Thorns => c.subject.thorns,
            Self::Twist => c.subject.twist,
            Self::Decay => c.subject.decay,
            Self::Yaw => c.subject.yaw,
            Self::Pitch => c.subject.pitch,
            Self::Horizon => c.world.horizon,
            Self::Density => c.world.density,
            Self::Backlight => c.world.backlight,
            Self::Crush => c.light.crush,
            Self::Rim => c.light.rim,
            Self::EmitInt => c.light.emit_int,
            Self::PrintPitch => c.print.pitch,
            Self::PrintCut => c.print.cut,
            Self::PrintWeight => c.print.weight,
            Self::ChromaSplit => c.grade.split,
            Self::Bloom => c.grade.bloom,
            Self::FilmDust => c.grade.dust,
            Self::DistortA => match c.distort.get(d_idx) {
                Some(DistortNode::ScanTear { bands, .. }) => *bands,
                Some(DistortNode::EchoCascade { count, .. }) => *count,
                Some(DistortNode::FieldWarp { amount, .. }) => *amount,
                Some(DistortNode::Scatter { spread, .. }) => *spread,
                None => 0.0,
            },
            Self::DistortB => match c.distort.get(d_idx) {
                Some(DistortNode::ScanTear { shear, .. }) => *shear,
                Some(DistortNode::EchoCascade { drift, .. }) => *drift,
                Some(DistortNode::FieldWarp { scale, .. }) => *scale,
                Some(DistortNode::Scatter { edge_bias, .. }) => *edge_bias,
                None => 0.0,
            },
            Self::DistortC => match c.distort.get(d_idx) {
                Some(DistortNode::ScanTear { jagged, .. }) => *jagged,
                Some(DistortNode::EchoCascade { angle, .. }) => *angle,
                Some(DistortNode::Scatter { burn, .. }) => *burn,
                _ => 0.0,
            },
            Self::DistortD => match c.distort.get(d_idx) {
                Some(DistortNode::EchoCascade { heat, .. }) => *heat,
                _ => 0.0,
            },
        }
    }

    fn set(self, c: &mut ForgeChain, d_idx: usize, val: f32) {
        let (lo, hi) = self.range(c.distort.get(d_idx));
        let v = val.clamp(lo, hi);
        match self {
            Self::Frame => c.subject.scale = v,
            Self::Thorns => c.subject.thorns = v,
            Self::Twist => c.subject.twist = v,
            Self::Decay => c.subject.decay = v,
            Self::Yaw => c.subject.yaw = v,
            Self::Pitch => c.subject.pitch = v,
            Self::Horizon => c.world.horizon = v,
            Self::Density => c.world.density = v,
            Self::Backlight => c.world.backlight = v,
            Self::Crush => c.light.crush = v,
            Self::Rim => c.light.rim = v,
            Self::EmitInt => c.light.emit_int = v,
            Self::PrintPitch => c.print.pitch = v,
            Self::PrintCut => c.print.cut = v,
            Self::PrintWeight => c.print.weight = v,
            Self::ChromaSplit => c.grade.split = v,
            Self::Bloom => c.grade.bloom = v,
            Self::FilmDust => c.grade.dust = v,
            Self::DistortA => match c.distort.get_mut(d_idx) {
                Some(DistortNode::ScanTear { bands, .. }) => *bands = v.round(),
                Some(DistortNode::EchoCascade { count, .. }) => *count = v.round(),
                Some(DistortNode::FieldWarp { amount, .. }) => *amount = v,
                Some(DistortNode::Scatter { spread, .. }) => *spread = v,
                None => {}
            },
            Self::DistortB => match c.distort.get_mut(d_idx) {
                Some(DistortNode::ScanTear { shear, .. }) => *shear = v,
                Some(DistortNode::EchoCascade { drift, .. }) => *drift = v,
                Some(DistortNode::FieldWarp { scale, .. }) => *scale = v,
                Some(DistortNode::Scatter { edge_bias, .. }) => *edge_bias = v,
                None => {}
            },
            Self::DistortC => match c.distort.get_mut(d_idx) {
                Some(DistortNode::ScanTear { jagged, .. }) => *jagged = v,
                Some(DistortNode::EchoCascade { angle, .. }) => *angle = v.round(),
                Some(DistortNode::Scatter { burn, .. }) => *burn = v,
                _ => {}
            },
            Self::DistortD => {
                if let Some(DistortNode::EchoCascade { heat, .. }) = c.distort.get_mut(d_idx) {
                    *heat = v;
                }
            }
        }
    }

    fn format_val(self, v: f32, distort: Option<&DistortNode>) -> String {
        match self {
            Self::Frame => format!("{v:.2}×"),
            Self::Yaw | Self::Pitch => format!("{v:+.0}°"),
            Self::Twist | Self::PrintCut => format!("{:+.0}", v * 100.0),
            Self::PrintPitch => format!("{v:.1}px"),
            Self::DistortA => match distort {
                Some(DistortNode::ScanTear { .. } | DistortNode::EchoCascade { .. }) => {
                    format!("{v:.0}")
                }
                _ => format!("{:.0}%", v * 100.0),
            },
            Self::DistortB => match distort {
                Some(DistortNode::FieldWarp { .. }) => format!("{v:.1}"),
                _ => format!("{:.0}%", v * 100.0),
            },
            Self::DistortC => match distort {
                Some(DistortNode::EchoCascade { .. }) => format!("{v:.0}°"),
                _ => format!("{:.0}%", v * 100.0),
            },
            _ => {
                let (lo, hi) = self.range(distort);
                let pct = ((v - lo) / (hi - lo).max(1e-5) * 100.0).round();
                format!("{pct:.0}%")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistortKind {
    ScanTear,
    EchoCascade,
    FieldWarp,
    Scatter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleSlot {
    Subject,
    World,
    Light,
    Print,
    Grade,
    ActiveDistort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeFilter {
    Gold,
    Crimson,
    Cobalt,
    Emerald,
    Violet,
    Fusions,
    Tokens,
    Auras,
}

impl ForgeFilter {
    const ALL: [Self; 8] = [
        Self::Gold,
        Self::Crimson,
        Self::Cobalt,
        Self::Emerald,
        Self::Violet,
        Self::Fusions,
        Self::Tokens,
        Self::Auras,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Gold => "Gold",
            Self::Crimson => "Crimson",
            Self::Cobalt => "Cobalt",
            Self::Emerald => "Emerald",
            Self::Violet => "Violet",
            Self::Fusions => "Fusions",
            Self::Tokens => "Tokens",
            Self::Auras => "Auras",
        }
    }

    fn matches(self, card: &CardDef, is_token: bool) -> bool {
        if self == Self::Auras {
            return false;
        }
        if is_token {
            return self == Self::Tokens;
        }
        if card.secondary.is_some() {
            return self == Self::Fusions;
        }
        match self {
            Self::Gold => card.primary == CardColor::Gold,
            Self::Crimson => card.primary == CardColor::Crimson,
            Self::Cobalt => card.primary == CardColor::Cobalt,
            Self::Emerald => card.primary == CardColor::Emerald,
            Self::Violet => card.primary == CardColor::Violet,
            Self::Fusions | Self::Tokens | Self::Auras => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthCompareMode {
    TwoLayerDiorama,
    Mesh3dPlusBg,
    OneLayerPom,
}

#[derive(Component, Clone)]
pub enum ForgeBtn {
    Close,
    Save,
    Inspect,
    ToggleCardZoom,
    SetDepthMode(DepthCompareMode),
    StepCard(i32),
    ResetPose,
    ColorStarter,
    SetFilter(ForgeFilter),
    SelectCard(usize),
    SelectAura(usize),
    LoadPatch(usize),
    WorldMode(WorldMode),
    Emitter(EmitterMode),
    PrintMode(PrintMode),
    WarpMode(WarpMode),
    Ramp(String),
    ToggleBypass(ModuleSlot),
    AddDistort(DistortKind),
    SelectDistort(usize),
    RemoveActiveDistort,
}

#[derive(Component)]
pub struct ForgeOverlayRoot;

#[derive(Component)]
pub struct ForgeDawShell;

#[derive(Component)]
pub struct ForgeZoomBar;

#[derive(Component)]
pub struct ForgeZoomBadge;

#[derive(Component)]
pub struct Forge3dCard;

#[derive(Component)]
pub struct Forge3dShadow;

#[derive(Component)]
pub struct ForgeHeroWell;

#[derive(Component)]
pub struct ForgeStageSplit;

#[derive(Component)]
pub struct ForgeZoomCardWell;

#[derive(Component)]
pub struct ForgeLampPad;

#[derive(Component)]
pub struct ForgeLampDot;

#[derive(Component, Clone, Copy)]
pub struct ForgeSlider(pub ForgeParam);

#[derive(Component, Clone, Copy)]
pub struct ForgeSliderFill(pub ForgeParam);

#[derive(Component, Clone, Copy)]
pub struct ForgeSliderVal(pub ForgeParam);

#[derive(Component, Clone, Copy)]
pub struct ForgeSliderLabel(pub ForgeParam);

#[derive(Component, Clone, Copy)]
pub struct ForgeDistortRow(pub usize);

#[derive(Component)]
pub struct ForgeStatusText;

#[derive(Component)]
pub struct ForgeCardBadge;

#[derive(Component)]
pub struct ForgeChainText;

#[derive(Component)]
pub struct ForgeDistortTitle;

#[derive(Component)]
pub struct ForgeWarpRow;

#[derive(Component, Clone, Copy)]
pub struct ForgeBypassLed(pub ModuleSlot);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    None,
    Orbit,
    Lamp,
    Slider(ForgeParam),
}

#[derive(Resource)]
pub struct ForgeStudio {
    pub open: bool,
    pub cards: Vec<CardDef>,
    pub auras: Vec<AuraDef>,
    pub token_start: usize,
    pub filter: ForgeFilter,
    pub card_idx: usize,
    pub active_aura: Option<usize>,
    pub patches: Vec<ForgePatch>,
    pub active_patch: Option<usize>,
    pub chain: ForgeChain,
    pub active_distort: usize,
    pub inspect_normals: bool,
    pub card_zoom: bool,
    pub hover_tilt: Vec2,
    pub dirty: bool,
    pub card_chrome_dirty: bool,
    pub status_msg: String,
    pub last_render_ms: f32,
    pub last_tris: usize,
    pub last_zoom_render_t: f32,
    pub portrait_img: Handle<Image>,
    pub card_img: Handle<Image>,
    pub surface_mat: Handle<CardSurfaceMaterial>,
    pub shadow_mat: Handle<ShadowMaterial>,
    chrome: Option<CachedUnitChrome>,
    aura_chrome: Option<CachedAuraChrome>,
    session: ForgeSession,
    drag: DragMode,
    drag_start_pos: Vec2,
    drag_start_yaw: f32,
    drag_start_pitch: f32,
}

impl ForgeStudio {
    pub fn active_card(&self) -> &CardDef {
        &self.cards[self.card_idx]
    }

    pub fn active_recipe_id(&self) -> String {
        if let Some(ai) = self.active_aura {
            self.auras[ai].name.to_lowercase()
        } else {
            self.active_card().recipe_id.to_string()
        }
    }

    pub fn current_depth_mode(&self) -> Option<DepthCompareMode> {
        let s = &self.chain.subject;
        if s.fg_cutout && s.bg_plate_path.is_some() {
            Some(DepthCompareMode::TwoLayerDiorama)
        } else if s.mesh_path.is_some() && s.bg_plate_path.is_some() {
            Some(DepthCompareMode::Mesh3dPlusBg)
        } else if s.scene_plate {
            Some(DepthCompareMode::OneLayerPom)
        } else {
            None
        }
    }
}

pub fn setup_forge_ui(
    mut commands: Commands,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    meshes: Res<CardMeshes>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
) {
    let mut cards = starter_cards();
    let token_start = cards.len();
    cards.extend(TOKENS.map(token_card));
    let auras = AURAS.to_vec();
    let card_idx = cards
        .iter()
        .position(|c| c.recipe_id == "knight")
        .or_else(|| cards.iter().position(|c| c.recipe_id == "reaper"))
        .unwrap_or(0);
    let patches = color_starter_patches();
    let initial_chain = art
        .forge_chain_for(cards[card_idx].recipe_id)
        .unwrap_or_else(|| {
            let c = &cards[card_idx];
            color_starter_chain(c.primary.id(), c.secondary.map(|s| s.id()), None)
        });

    let portrait_img = images.add(Image::new(
        Extent3d {
            width: FORGE_W as u32,
            height: FORGE_H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0u8; FORGE_W * FORGE_H * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ));
    let card_img = images.add(Image::new(
        Extent3d {
            width: CARD_W as u32,
            height: CARD_H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0u8; CARD_W * CARD_H * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ));

    let tokens = &art.ui_tokens;
    let c_plate = hex_color(&tokens.surfaces.plate_bottom, Color::srgb(0.05, 0.04, 0.07));
    let c_plate_hi = hex_color(&tokens.surfaces.plate_top, Color::srgb(0.08, 0.07, 0.11));
    let c_well = hex_color(&tokens.surfaces.well, Color::srgb(0.024, 0.02, 0.032));
    let c_distort = hex_color(&tokens.surfaces.distort_top, Color::srgb(0.10, 0.06, 0.10));
    let c_ink_hi = hex_color(&tokens.inks.hi, Color::srgb(0.93, 0.91, 0.95));
    let c_ink_mid = hex_color(&tokens.inks.mid, Color::srgb(0.65, 0.62, 0.71));
    let c_ink_dim = hex_color(&tokens.inks.dim, Color::srgb(0.44, 0.40, 0.50));
    let c_brass = hex_color(&tokens.inks.brass, Color::srgb(0.72, 0.60, 0.38));
    let c_accent = hex_color(
        tokens.ramps.first().map_or("#9a5cff", |r| r.accent.as_str()),
        Color::srgb(0.60, 0.36, 1.0),
    );
    let c_line = Color::srgba(0.93, 0.91, 0.95, 0.14);
    let c_brass_dim = Color::srgba(0.72, 0.60, 0.38, 0.34);

    let session = art.make_forge_session(&initial_chain);
    let chrome = Some(art.bake_preview_chrome(&cards[card_idx]));

    // Real 3D Bevy card mesh + shadow for Forge 3D Inspect (Zoom Card / Z),
    // identical to clicking a card on the tabletop!
    let surface_mat = surface_mats.add(CardSurfaceMaterial {
        state: Vec4::new(0.0, 0.0, 1.0, 0.0),
        fx: Vec4::ZERO,
        face_texture: card_img.clone(),
    });
    let shadow_mat = shadow_mats.add(ShadowMaterial {
        params: Vec4::new(0.18, 0.30, 0.0, 0.0),
    });
    commands.spawn((
        Forge3dShadow,
        Mesh3d(meshes.shadow.clone()),
        MeshMaterial3d(shadow_mat.clone()),
        Transform::from_xyz(0.0, 0.0, SHADOW_Z),
        Visibility::Hidden,
    ));
    commands.spawn((
        Forge3dCard,
        Mesh3d(meshes.card.clone()),
        MeshMaterial3d(surface_mat.clone()),
        Transform::from_xyz(0.0, 0.0, INSPECT_Z).with_scale(Vec3::splat(INSPECT_SCALE)),
        Visibility::Hidden,
    ));

    commands.insert_resource(ForgeStudio {
        open: false,
        cards: cards.clone(),
        auras: auras.clone(),
        token_start,
        filter: ForgeFilter::Gold,
        card_idx,
        active_aura: None,
        patches: patches.clone(),
        active_patch: Some(0),
        chain: initial_chain,
        active_distort: 0,
        inspect_normals: false,
        card_zoom: false,
        hover_tilt: Vec2::ZERO,
        dirty: true,
        card_chrome_dirty: true,
        status_msg: "Click card or press Z for real 3D Inspect · F toggles Forge".into(),
        last_render_ms: 0.0,
        last_tris: 0,
        last_zoom_render_t: 0.0,
        portrait_img: portrait_img.clone(),
        card_img: card_img.clone(),
        surface_mat,
        shadow_mat,
        chrome,
        aura_chrome: None,
        session,
        drag: DragMode::None,
        drag_start_pos: Vec2::ZERO,
        drag_start_yaw: 0.0,
        drag_start_pitch: 0.0,
    });

    // Helper closures for clean DAW primitives
    let spawn_slider = |parent: &mut ChildSpawnerCommands,
                        param: ForgeParam,
                        label: &str,
                        row_marker: Option<usize>,
                        in_row: bool| {
        let node = if in_row {
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.0),
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                min_width: Val::Px(0.0),
                ..default()
            }
        } else {
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.0),
                width: Val::Percent(100.0),
                ..default()
            }
        };
        let mut e = parent.spawn(node);
        if let Some(rm) = row_marker {
            e.insert(ForgeDistortRow(rm));
        }
        e.with_children(|col| {
            col.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    ForgeSliderLabel(param),
                    Text::new(label),
                    fonts.font(&fonts.serif_bold, 11.5),
                    TextColor(c_ink_mid),
                ));
                hdr.spawn((
                    ForgeSliderVal(param),
                    Text::new("0%"),
                    fonts.font(&fonts.serif_regular, 11.5),
                    TextColor(c_brass),
                ));
            });
            col.spawn((
                Button,
                ForgeSlider(param),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(11.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(c_well),
                BorderColor::all(c_line),
            ))
            .with_children(|track| {
                track.spawn((
                    ForgeSliderFill(param),
                    Node {
                        width: Val::Percent(50.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(c_accent),
                ));
            });
        });
    };

    let spawn_pill = |parent: &mut ChildSpawnerCommands, btn: ForgeBtn, label: &str| {
        parent
            .spawn((
                Button,
                btn,
                Node {
                    padding: UiRect::axes(Val::Px(9.0), Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(c_well),
                BorderColor::all(c_line),
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new(label),
                    fonts.font(&fonts.serif_bold, 11.5),
                    TextColor(c_ink_mid),
                ));
            });
    };

    let spawn_mod_header = |parent: &mut ChildSpawnerCommands,
                            slot: ModuleSlot,
                            title: &str,
                            tag: &str,
                            title_marker: bool,
                            removable: bool| {
        parent
            .spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::bottom(Val::Px(6.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                width: Val::Percent(100.0),
                ..default()
            })
            .insert(BorderColor::all(c_line))
            .with_children(|row| {
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(7.0),
                    ..default()
                })
                .with_children(|left| {
                    left.spawn((
                        Button,
                        ForgeBtn::ToggleBypass(slot),
                        Node {
                            width: Val::Px(15.0),
                            height: Val::Px(15.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(c_well),
                        BorderColor::all(c_brass_dim),
                    ))
                    .with_children(|pwr| {
                        pwr.spawn((
                            ForgeBypassLed(slot),
                            Node {
                                width: Val::Px(7.0),
                                height: Val::Px(7.0),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(c_accent),
                        ));
                    });
                    let mut t = left.spawn((
                        Text::new(title),
                        fonts.font(&fonts.serif_bold, 15.0),
                        TextColor(c_ink_hi),
                    ));
                    if title_marker {
                        t.insert(ForgeDistortTitle);
                    }
                });
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|right| {
                    right.spawn((
                        Text::new(tag),
                        fonts.font(&fonts.serif_regular, 10.5),
                        TextColor(c_ink_dim),
                    ));
                    if removable {
                        right
                            .spawn((
                                Button,
                                ForgeBtn::RemoveActiveDistort,
                                Node {
                                    padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(c_well),
                                BorderColor::all(c_line),
                            ))
                            .with_children(|x| {
                                x.spawn((
                                    Text::new("×"),
                                    fonts.font(&fonts.serif_bold, 12.0),
                                    TextColor(c_ink_mid),
                                ));
                            });
                    }
                });
            });
    };

    // Root full-screen overlay centered inside 1920×1080 design coordinates
    commands
        .spawn((
            ForgeOverlayRoot,
            GlobalZIndex(50),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.016, 0.032, 0.90)),
            Visibility::Hidden,
        ))
        .with_children(|overlay| {
            // Floating Top Toolbar shown ONLY during real 3D Card Inspect (Zoom Card / Z)
            let knight_idx = cards.iter().position(|c| c.recipe_id == "knight");
            let captain_idx = cards.iter().position(|c| c.recipe_id == "captain");
            overlay
                .spawn((
                    ForgeZoomBar,
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        top: Val::Px(18.0),
                        align_self: AlignSelf::Center,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.04, 0.07, 0.92)),
                    BorderColor::all(c_brass_dim),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        ForgeZoomBadge,
                        Text::new("3D INSPECT · Knight"),
                        fonts.font(&fonts.serif_bold, 13.5),
                        TextColor(c_brass),
                    ));
                    spawn_pill(bar, ForgeBtn::StepCard(-1), "Prev");
                    if let Some(ki) = knight_idx {
                        spawn_pill(bar, ForgeBtn::SelectCard(ki), "Knight");
                    }
                    if let Some(ci) = captain_idx {
                        spawn_pill(bar, ForgeBtn::SelectCard(ci), "Captain");
                    }
                    spawn_pill(bar, ForgeBtn::StepCard(1), "Next");
                    spawn_pill(
                        bar,
                        ForgeBtn::SetDepthMode(DepthCompareMode::TwoLayerDiorama),
                        "A: 2-Layer Diorama",
                    );
                    spawn_pill(
                        bar,
                        ForgeBtn::SetDepthMode(DepthCompareMode::Mesh3dPlusBg),
                        "B: 3D Mesh + BG",
                    );
                    spawn_pill(
                        bar,
                        ForgeBtn::SetDepthMode(DepthCompareMode::OneLayerPom),
                        "1-Layer POM",
                    );
                    spawn_pill(bar, ForgeBtn::ToggleCardZoom, "Exit 3D (Z)");
                });

            // Main Obsidian Instrument Shell
            overlay
                .spawn((
                    ForgeDawShell,
                    Node {
                        width: Val::Px((DESIGN_W - 100.0).min(1820.0)),
                        height: Val::Px((DESIGN_H - 48.0).min(1020.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(c_plate),
                    BorderColor::all(c_brass_dim),
                ))
                .with_children(|shell| {
                    // 1) TOP BAR: Brand + Card Picker + Save/Inspect/Close
                    shell
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(10.0),
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(c_plate_hi),
                            BorderColor::all(c_line),
                        ))
                        .with_children(|top| {
                            top.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(12.0),
                                ..default()
                            })
                            .with_children(|left| {
                                left.spawn((
                                    Text::new("PORTRAIT FORGE"),
                                    fonts.font(&fonts.serif_bold, 19.0),
                                    TextColor(c_ink_hi),
                                ));
                                left.spawn((
                                    ForgeCardBadge,
                                    Text::new("Reaper · Violet"),
                                    fonts.font(&fonts.serif_regular, 13.0),
                                    TextColor(c_brass),
                                ));
                            });

                            // Color-grouped Card Browser (Filter Tabs + Filtered Cards)
                            top.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(4.0),
                                align_items: AlignItems::Center,
                                flex_grow: 1.0,
                                ..default()
                            })
                            .with_children(|picker| {
                                picker
                                    .spawn(Node {
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(4.0),
                                        flex_wrap: FlexWrap::Wrap,
                                        ..default()
                                    })
                                    .with_children(|tabs| {
                                        for f in ForgeFilter::ALL {
                                            spawn_pill(tabs, ForgeBtn::SetFilter(f), f.label());
                                        }
                                    });
                                picker
                                    .spawn(Node {
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(4.0),
                                        flex_wrap: FlexWrap::Wrap,
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        for (i, c) in cards.iter().enumerate() {
                                            spawn_pill(row, ForgeBtn::SelectCard(i), c.name);
                                        }
                                        for (i, a) in auras.iter().enumerate() {
                                            spawn_pill(row, ForgeBtn::SelectAura(i), a.name);
                                        }
                                    });
                            });

                            top.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|actions| {
                                spawn_pill(actions, ForgeBtn::ColorStarter, "Color Preset");
                                spawn_pill(actions, ForgeBtn::ToggleCardZoom, "3D Inspect (Z)");
                                spawn_pill(actions, ForgeBtn::Inspect, "Normals");
                                spawn_pill(actions, ForgeBtn::ResetPose, "Reset");
                                spawn_pill(actions, ForgeBtn::Save, "Save JSON");
                                spawn_pill(actions, ForgeBtn::Close, "Close (F)");
                            });
                        });

                    // 2) PATCH PRESET STRIP
                    shell
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(c_plate_hi),
                            BorderColor::all(c_line),
                        ))
                        .with_children(|row| {
                            row.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|pstrip| {
                                pstrip.spawn((
                                    Text::new("PATCHES"),
                                    fonts.font(&fonts.serif_bold, 11.5),
                                    TextColor(c_brass),
                                ));
                                for (i, p) in patches.iter().enumerate() {
                                    spawn_pill(pstrip, ForgeBtn::LoadPatch(i), &p.name);
                                }
                                pstrip.spawn((
                                    Text::new("  DEPTH:"),
                                    fonts.font(&fonts.serif_bold, 11.5),
                                    TextColor(c_brass),
                                ));
                                spawn_pill(
                                    pstrip,
                                    ForgeBtn::SetDepthMode(DepthCompareMode::TwoLayerDiorama),
                                    "A: 2-Layer",
                                );
                                spawn_pill(
                                    pstrip,
                                    ForgeBtn::SetDepthMode(DepthCompareMode::Mesh3dPlusBg),
                                    "B: 3D Mesh",
                                );
                                spawn_pill(
                                    pstrip,
                                    ForgeBtn::SetDepthMode(DepthCompareMode::OneLayerPom),
                                    "1-Layer POM",
                                );
                            });

                            row.spawn((
                                ForgeStatusText,
                                Text::new("Ready"),
                                fonts.font(&fonts.serif_regular, 11.5),
                                TextColor(c_ink_mid),
                            ));
                        });

                    // 3) MAIN BODY: Left Stage + Right 2x3 DAW Rack
                    shell
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            min_height: Val::Px(0.0),
                            column_gap: Val::Px(10.0),
                            ..default()
                        })
                        .with_children(|body| {
                            // LEFT STAGE COLUMN (Split Portrait+Tabletop OR Close-Up Interactive Card Zoom)
                            body.spawn(Node {
                                width: Val::Px(640.0),
                                height: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|stage| {
                                // CLOSE-UP INTERACTIVE CARD STAGE (toggled via Zoom Card / Z / clicking card preview)
                                stage
                                    .spawn((
                                        Button,
                                        ForgeZoomCardWell,
                                        Node {
                                            display: Display::None,
                                            width: Val::Percent(100.0),
                                            flex_grow: 1.0,
                                            flex_direction: FlexDirection::Column,
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            row_gap: Val::Px(8.0),
                                            padding: UiRect::all(Val::Px(10.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BackgroundColor(c_well),
                                        BorderColor::all(c_brass_dim),
                                    ))
                                    .with_children(|zoom| {
                                        zoom.spawn((
                                            ImageNode::new(card_img.clone()),
                                            Node {
                                                width: Val::Px(536.0),
                                                height: Val::Px(750.0),
                                                ..default()
                                            },
                                        ));
                                        zoom.spawn((
                                            Text::new("Hover across card for live 3D depth parallax · Press Z or click Zoom Card to exit"),
                                            fonts.font(&fonts.serif_regular, 11.5),
                                            TextColor(c_ink_mid),
                                        ));
                                    });

                                // SPLIT STAGE: Hero 516x332 canvas + Tabletop Card & Signal Chain
                                stage
                                    .spawn((
                                        ForgeStageSplit,
                                        Node {
                                            width: Val::Percent(100.0),
                                            flex_grow: 1.0,
                                            min_height: Val::Px(0.0),
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(8.0),
                                            ..default()
                                        },
                                    ))
                                    .with_children(|split| {
                                        // Hero 516x332 interactive canvas
                                        split
                                            .spawn((
                                                Button,
                                                ForgeHeroWell,
                                                Node {
                                                    width: Val::Px(640.0),
                                                    height: Val::Px(412.0),
                                                    padding: Val::Px(5.0).into(),
                                                    border: UiRect::all(Val::Px(1.0)),
                                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    flex_shrink: 0.0,
                                                    ..default()
                                                },
                                                BackgroundColor(c_well),
                                                BorderColor::all(c_brass_dim),
                                            ))
                                            .with_children(|well| {
                                                well.spawn((
                                                    ImageNode::new(portrait_img.clone()),
                                                    Node {
                                                        width: Val::Percent(100.0),
                                                        height: Val::Percent(100.0),
                                                        ..default()
                                                    },
                                                ));
                                            });

                                        // Bottom left: Live Card Frame (click to zoom!) + Signal Chain
                                        split
                                            .spawn(Node {
                                                width: Val::Percent(100.0),
                                                flex_grow: 1.0,
                                                min_height: Val::Px(0.0),
                                                column_gap: Val::Px(8.0),
                                                ..default()
                                            })
                                            .with_children(|bot| {
                                                // Real 640x896 game card preview (clickable to zoom up close!)
                                                bot.spawn((
                                                    Button,
                                                    ForgeBtn::ToggleCardZoom,
                                                    Node {
                                                        width: Val::Px(246.0),
                                                        height: Val::Percent(100.0),
                                                        padding: UiRect::all(Val::Px(6.0)),
                                                        border: UiRect::all(Val::Px(1.0)),
                                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                                        justify_content: JustifyContent::Center,
                                                        align_items: AlignItems::Center,
                                                        flex_shrink: 0.0,
                                                        ..default()
                                                    },
                                                    BackgroundColor(c_plate_hi),
                                                    BorderColor::all(c_line),
                                                ))
                                                .with_children(|slot| {
                                                    slot.spawn((
                                                        ImageNode::new(card_img.clone()),
                                                        Node {
                                                            width: Val::Px(224.0),
                                                            height: Val::Px(314.0),
                                                            ..default()
                                                        },
                                                    ));
                                                });

                                                // Signal Chain & Stackable Distort Adder
                                                bot.spawn((
                                                    Node {
                                                        flex_grow: 1.0,
                                                        height: Val::Percent(100.0),
                                                        flex_direction: FlexDirection::Column,
                                                        row_gap: Val::Px(9.0),
                                                        padding: UiRect::all(Val::Px(10.0)),
                                                        border: UiRect::all(Val::Px(1.0)),
                                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                                        ..default()
                                                    },
                                                    BackgroundColor(c_plate_hi),
                                                    BorderColor::all(c_line),
                                                ))
                                                .with_children(|sig| {
                                                    sig.spawn((
                                                        Text::new("SIGNAL CHAIN · 3D PREFIX CACHED"),
                                                        fonts.font(&fonts.serif_bold, 11.5),
                                                        TextColor(c_brass),
                                                    ));
                                            sig.spawn((
                                                ForgeChainText,
                                                Text::new(
                                                    "Subject | 3D Buf > World > Light > [Scatter] > Print > Grade",
                                                ),
                                                fonts.font(&fonts.serif_regular, 12.0),
                                                TextColor(c_ink_hi),
                                            ));

                                            sig.spawn((
                                                Text::new("SELECT DISTORT SLOT (0–3)"),
                                                fonts.font(&fonts.serif_bold, 11.0),
                                                TextColor(c_ink_dim),
                                            ));
                                            sig.spawn(Node {
                                                column_gap: Val::Px(5.0),
                                                flex_wrap: FlexWrap::Wrap,
                                                row_gap: Val::Px(5.0),
                                                ..default()
                                            })
                                            .with_children(|slots| {
                                                for idx in 0..4 {
                                                    spawn_pill(
                                                        slots,
                                                        ForgeBtn::SelectDistort(idx),
                                                        &format!("Slot {}", idx + 1),
                                                    );
                                                }
                                            });

                                            sig.spawn((
                                                Text::new("STACK + DISTORT NODE"),
                                                fonts.font(&fonts.serif_bold, 11.0),
                                                TextColor(c_ink_dim),
                                            ));
                                            sig.spawn(Node {
                                                column_gap: Val::Px(6.0),
                                                row_gap: Val::Px(6.0),
                                                flex_wrap: FlexWrap::Wrap,
                                                ..default()
                                            })
                                            .with_children(|add_row| {
                                                spawn_pill(
                                                    add_row,
                                                    ForgeBtn::AddDistort(DistortKind::ScanTear),
                                                    "+ Scan Tear",
                                                );
                                                spawn_pill(
                                                    add_row,
                                                    ForgeBtn::AddDistort(DistortKind::EchoCascade),
                                                    "+ Echo Cascade",
                                                );
                                                spawn_pill(
                                                    add_row,
                                                    ForgeBtn::AddDistort(DistortKind::FieldWarp),
                                                    "+ Field Warp",
                                                );
                                                spawn_pill(
                                                    add_row,
                                                    ForgeBtn::AddDistort(DistortKind::Scatter),
                                                    "+ Scatter",
                                                );
                                            });
                                        });
                                    });
                                    });
                            });

                            // RIGHT 2x3 DAW INSTRUMENT RACK
                            body.spawn(Node {
                                flex_grow: 1.0,
                                height: Val::Percent(100.0),
                                min_height: Val::Px(0.0),
                                display: Display::Grid,
                                grid_template_columns: vec![
                                    RepeatedGridTrack::fr(1, 1.0),
                                    RepeatedGridTrack::fr(1, 1.0),
                                ],
                                grid_template_rows: vec![
                                    RepeatedGridTrack::fr(1, 1.0),
                                    RepeatedGridTrack::fr(1, 1.0),
                                    RepeatedGridTrack::fr(1, 1.0),
                                ],
                                column_gap: Val::Px(8.0),
                                row_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|rack| {
                                // MODULE 1: SUBJECT (compact 2-column slider grid so all 3 rack rows fit cleanly!)
                                rack.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(7.0),
                                        padding: UiRect::all(Val::Px(10.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(c_plate_hi),
                                    BorderColor::all(c_line),
                                ))
                                .with_children(|m| {
                                    spawn_mod_header(
                                        m,
                                        ModuleSlot::Subject,
                                        "Subject",
                                        "3D MESH",
                                        false,
                                        false,
                                    );
                                    for pair in [
                                        [(ForgeParam::Frame, "FRAME"), (ForgeParam::Thorns, "THORNS")],
                                        [(ForgeParam::Twist, "TWIST"), (ForgeParam::Decay, "DECAY")],
                                        [(ForgeParam::Yaw, "YAW"), (ForgeParam::Pitch, "PITCH")],
                                    ] {
                                        m.spawn(Node {
                                            flex_direction: FlexDirection::Row,
                                            column_gap: Val::Px(12.0),
                                            width: Val::Percent(100.0),
                                            ..default()
                                        })
                                        .with_children(|r| {
                                            spawn_slider(r, pair[0].0, pair[0].1, None, true);
                                            spawn_slider(r, pair[1].0, pair[1].1, None, true);
                                        });
                                    }
                                });

                                // MODULE 2: WORLD
                                rack.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(8.0),
                                        padding: UiRect::all(Val::Px(11.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(c_plate_hi),
                                    BorderColor::all(c_line),
                                ))
                                .with_children(|m| {
                                    spawn_mod_header(
                                        m,
                                        ModuleSlot::World,
                                        "World",
                                        "BACKDROP",
                                        false,
                                        false,
                                    );
                                    m.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        row_gap: Val::Px(5.0),
                                        flex_wrap: FlexWrap::Wrap,
                                        ..default()
                                    })
                                    .with_children(|modes| {
                                        spawn_pill(
                                            modes,
                                            ForgeBtn::WorldMode(WorldMode::EclipseSea),
                                            "Eclipse",
                                        );
                                        spawn_pill(
                                            modes,
                                            ForgeBtn::WorldMode(WorldMode::PhosphorDrift),
                                            "Mist",
                                        );
                                        spawn_pill(
                                            modes,
                                            ForgeBtn::WorldMode(WorldMode::Cathedral),
                                            "Cathedral",
                                        );
                                        spawn_pill(
                                            modes,
                                            ForgeBtn::WorldMode(WorldMode::Vortex),
                                            "Vortex",
                                        );
                                        spawn_pill(
                                            modes,
                                            ForgeBtn::WorldMode(WorldMode::Void),
                                            "Void",
                                        );
                                    });
                                    spawn_slider(m, ForgeParam::Horizon, "HORIZON", None, false);
                                    spawn_slider(m, ForgeParam::Density, "DENSITY", None, false);
                                    spawn_slider(m, ForgeParam::Backlight, "BACKLIGHT", None, false);
                                });

                                // MODULE 3: LIGHT (Interactive 2D Lamp Pad + Sliders + Emitters)
                                rack.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(8.0),
                                        padding: UiRect::all(Val::Px(11.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(c_plate_hi),
                                    BorderColor::all(c_line),
                                ))
                                .with_children(|m| {
                                    spawn_mod_header(
                                        m,
                                        ModuleSlot::Light,
                                        "Light",
                                        "CHIAROSCURO",
                                        false,
                                        false,
                                    );
                                    m.spawn(Node {
                                        column_gap: Val::Px(10.0),
                                        align_items: AlignItems::Center,
                                        width: Val::Percent(100.0),
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        // 2D Lamp Orb Pad
                                        row.spawn((
                                            Button,
                                            ForgeLampPad,
                                            Node {
                                                width: Val::Px(104.0),
                                                height: Val::Px(104.0),
                                                border: UiRect::all(Val::Px(1.0)),
                                                border_radius: BorderRadius::all(Val::Px(52.0)),
                                                flex_shrink: 0.0,
                                                ..default()
                                            },
                                            BackgroundColor(c_well),
                                            BorderColor::all(c_brass_dim),
                                        ))
                                        .with_children(|pad| {
                                            pad.spawn((
                                                ForgeLampDot,
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    left: Val::Px(46.0),
                                                    top: Val::Px(46.0),
                                                    width: Val::Px(12.0),
                                                    height: Val::Px(12.0),
                                                    border: UiRect::all(Val::Px(2.0)),
                                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(c_accent),
                                                BorderColor::all(c_ink_hi),
                                            ));
                                        });

                                        row.spawn(Node {
                                            flex_grow: 1.0,
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(7.0),
                                            ..default()
                                        })
                                        .with_children(|col| {
                                            spawn_slider(col, ForgeParam::Crush, "BLACK CRUSH", None, false);
                                            spawn_slider(col, ForgeParam::Rim, "RIM EDGE", None, false);
                                            spawn_slider(col, ForgeParam::EmitInt, "EMIT INT", None, false);
                                        });
                                    });

                                    m.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        flex_wrap: FlexWrap::Wrap,
                                        ..default()
                                    })
                                    .with_children(|em| {
                                        spawn_pill(em, ForgeBtn::Emitter(EmitterMode::Eyes), "Soul Eyes");
                                        spawn_pill(em, ForgeBtn::Emitter(EmitterMode::Godray), "God Ray");
                                        spawn_pill(em, ForgeBtn::Emitter(EmitterMode::Blade), "Blade");
                                        spawn_pill(em, ForgeBtn::Emitter(EmitterMode::Off), "Off");
                                    });
                                });

                                // MODULE 4: PRINT
                                rack.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(8.0),
                                        padding: UiRect::all(Val::Px(11.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(c_plate_hi),
                                    BorderColor::all(c_line),
                                ))
                                .with_children(|m| {
                                    spawn_mod_header(
                                        m,
                                        ModuleSlot::Print,
                                        "Print",
                                        "SURFACE INK",
                                        false,
                                        false,
                                    );
                                    m.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        row_gap: Val::Px(5.0),
                                        flex_wrap: FlexWrap::Wrap,
                                        ..default()
                                    })
                                    .with_children(|modes| {
                                        spawn_pill(modes, ForgeBtn::PrintMode(PrintMode::Stipple), "Stipple");
                                        spawn_pill(modes, ForgeBtn::PrintMode(PrintMode::Dither), "1-Bit Dither");
                                        spawn_pill(modes, ForgeBtn::PrintMode(PrintMode::Halftone), "Halftone");
                                        spawn_pill(modes, ForgeBtn::PrintMode(PrintMode::Contour), "Contour");
                                        spawn_pill(modes, ForgeBtn::PrintMode(PrintMode::Mezzotint), "Mezzotint");
                                        spawn_pill(modes, ForgeBtn::PrintMode(PrintMode::Filaments), "Filaments");
                                    });
                                    spawn_slider(m, ForgeParam::PrintPitch, "PITCH", None, false);
                                    spawn_slider(m, ForgeParam::PrintCut, "INK CUT", None, false);
                                    spawn_slider(m, ForgeParam::PrintWeight, "WEIGHT", None, false);
                                });

                                // MODULE 5: GRADE (6 Visual Risograph Ramp Swatches + Analog Sliders)
                                rack.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(8.0),
                                        padding: UiRect::all(Val::Px(11.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(c_plate_hi),
                                    BorderColor::all(c_line),
                                ))
                                .with_children(|m| {
                                    spawn_mod_header(
                                        m,
                                        ModuleSlot::Grade,
                                        "Grade",
                                        "RISOGRAPH",
                                        false,
                                        false,
                                    );
                                    m.spawn(Node {
                                        display: Display::Grid,
                                        grid_template_columns: vec![
                                            RepeatedGridTrack::fr(1, 1.0),
                                            RepeatedGridTrack::fr(1, 1.0),
                                            RepeatedGridTrack::fr(1, 1.0),
                                            RepeatedGridTrack::fr(1, 1.0),
                                        ],
                                        column_gap: Val::Px(5.0),
                                        row_gap: Val::Px(5.0),
                                        width: Val::Percent(100.0),
                                        ..default()
                                    })
                                    .with_children(|rg| {
                                        for ramp in &tokens.ramps {
                                            rg.spawn((
                                                Button,
                                                ForgeBtn::Ramp(ramp.id.clone()),
                                                Node {
                                                    flex_direction: FlexDirection::Column,
                                                    row_gap: Val::Px(3.0),
                                                    padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                                                    border: UiRect::all(Val::Px(1.0)),
                                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(c_well),
                                                BorderColor::all(c_line),
                                            ))
                                            .with_children(|rb| {
                                                // Multi-stop swatch strip
                                                rb.spawn(Node {
                                                    width: Val::Percent(100.0),
                                                    height: Val::Px(6.0),
                                                    ..default()
                                                })
                                                .with_children(|bar| {
                                                    for &(_, [r, g, b]) in &ramp.stops {
                                                        bar.spawn((
                                                            Node {
                                                                flex_grow: 1.0,
                                                                height: Val::Percent(100.0),
                                                                ..default()
                                                            },
                                                            BackgroundColor(Color::srgb(
                                                                r as f32 / 255.0,
                                                                g as f32 / 255.0,
                                                                b as f32 / 255.0,
                                                            )),
                                                        ));
                                                    }
                                                });
                                                rb.spawn((
                                                    Text::new(&ramp.name),
                                                    fonts.font(&fonts.serif_regular, 10.5),
                                                    TextColor(c_ink_mid),
                                                ));
                                            });
                                        }
                                    });
                                    m.spawn(Node {
                                        flex_direction: FlexDirection::Row,
                                        column_gap: Val::Px(10.0),
                                        width: Val::Percent(100.0),
                                        ..default()
                                    })
                                    .with_children(|gsliders| {
                                        spawn_slider(gsliders, ForgeParam::ChromaSplit, "SPLIT", None, true);
                                        spawn_slider(gsliders, ForgeParam::Bloom, "BLOOM", None, true);
                                        spawn_slider(gsliders, ForgeParam::FilmDust, "DUST", None, true);
                                    });
                                });

                                // MODULE 6: ACTIVE DISTORT MODULE
                                rack.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(8.0),
                                        padding: UiRect::all(Val::Px(11.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(c_distort),
                                    BorderColor::all(Color::srgba(1.0, 0.30, 0.49, 0.38)),
                                ))
                                .with_children(|m| {
                                    spawn_mod_header(
                                        m,
                                        ModuleSlot::ActiveDistort,
                                        "Scatter",
                                        "DISTORT",
                                        true,
                                        true,
                                    );
                                    m.spawn((
                                        ForgeWarpRow,
                                        Node {
                                            column_gap: Val::Px(5.0),
                                            display: Display::None,
                                            ..default()
                                        },
                                    ))
                                    .with_children(|wr| {
                                        spawn_pill(wr, ForgeBtn::WarpMode(WarpMode::Curl), "Curl Melt");
                                        spawn_pill(wr, ForgeBtn::WarpMode(WarpMode::Swirl), "Swirl");
                                        spawn_pill(wr, ForgeBtn::WarpMode(WarpMode::Ripple), "Ripple");
                                    });
                                    spawn_slider(m, ForgeParam::DistortA, "SPREAD", Some(0), false);
                                    spawn_slider(m, ForgeParam::DistortB, "EDGE BIAS", Some(1), false);
                                    spawn_slider(m, ForgeParam::DistortC, "BURN", Some(2), false);
                                    spawn_slider(m, ForgeParam::DistortD, "HEAT SHIFT", Some(3), false);
                                });
                            });
                        });
                });
        });
}

fn node_uv(
    cursor_logical: Vec2,
    scale_factor: f32,
    gt: &UiGlobalTransform,
    comp: &ComputedNode,
) -> Option<Vec2> {
    let size = comp.size();
    if size.x <= 1.0 || size.y <= 1.0 {
        return None;
    }
    let pos_phys = cursor_logical * scale_factor;
    let center = gt.translation;
    let min = center - size * 0.5;
    let uv = (pos_phys - min) / size;
    Some(uv)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn handle_forge_input(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    mut forge: ResMut<ForgeStudio>,
    mut art: ResMut<CardArtEngine>,
    btns: Query<(&Interaction, &ForgeBtn), Changed<Interaction>>,
    hero_q: Query<(&Interaction, &UiGlobalTransform, &ComputedNode), With<ForgeHeroWell>>,
    lamp_q: Query<(&Interaction, &UiGlobalTransform, &ComputedNode), With<ForgeLampPad>>,
    sliders_q: Query<(&Interaction, &ForgeSlider, &UiGlobalTransform, &ComputedNode)>,
) {
    if keys.just_pressed(KeyCode::KeyF) {
        if forge.open {
            let id = forge.active_card().recipe_id.to_string();
            if art.forge_catalog.cards.contains_key(&id) {
                let c = forge.chain.clone();
                art.set_forge_chain_live(&id, c);
            }
            forge.card_zoom = false;
            forge.hover_tilt = Vec2::ZERO;
            forge.open = false;
        } else {
            forge.open = true;
            forge.dirty = true;
        }
    }
    if forge.open && keys.just_pressed(KeyCode::KeyZ) {
        forge.card_zoom = !forge.card_zoom;
        forge.hover_tilt = Vec2::ZERO;
        forge.dirty = true;
    }
    if forge.open && keys.just_pressed(KeyCode::Escape) {
        if forge.card_zoom {
            forge.card_zoom = false;
            forge.hover_tilt = Vec2::ZERO;
            forge.dirty = true;
        } else {
            let id = forge.active_card().recipe_id.to_string();
            if art.forge_catalog.cards.contains_key(&id) {
                let c = forge.chain.clone();
                art.set_forge_chain_live(&id, c);
            }
            forge.open = false;
        }
    }
    if !forge.open {
        forge.drag = DragMode::None;
        return;
    }

    // 1) Discrete button presses
    for (interaction, btn) in &btns {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match btn {
            ForgeBtn::Close => {
                if let Some(ai) = forge.active_aura {
                    let id = forge.auras[ai].name.to_lowercase();
                    if art.forge_catalog.auras.contains_key(&id) {
                        let c = forge.chain.clone();
                        art.set_forge_aura_live(&id, c);
                    }
                } else {
                    let id = forge.active_card().recipe_id.to_string();
                    if art.forge_catalog.cards.contains_key(&id) {
                        let c = forge.chain.clone();
                        art.set_forge_chain_live(&id, c);
                    }
                }
                forge.open = false;
            }
            ForgeBtn::Inspect => {
                forge.inspect_normals = !forge.inspect_normals;
                forge.dirty = true;
            }
            ForgeBtn::ToggleCardZoom => {
                forge.card_zoom = !forge.card_zoom;
                forge.hover_tilt = Vec2::ZERO;
                forge.dirty = true;
            }
            ForgeBtn::SetDepthMode(mode) => {
                let id = forge.active_recipe_id();
                let bg_rel = format!("plates/{id}_bg.png");
                let fg_rel = format!("plates/{id}_fg.png");
                let glb_rel = format!("models/{id}.glb");
                let pom_rel = format!("plates/{id}.png");
                match *mode {
                    DepthCompareMode::TwoLayerDiorama => {
                        if art.has_asset_file(&bg_rel) && art.has_asset_file(&fg_rel) {
                            forge.chain.subject.mesh_path = None;
                            forge.chain.subject.bg_plate_path = Some(bg_rel);
                            forge.chain.subject.plate_path = Some(fg_rel);
                            forge.chain.subject.fg_cutout = true;
                            forge.chain.subject.scene_plate = false;
                            forge.chain.subject.yaw = 0.0;
                            forge.chain.subject.pitch = 0.0;
                            forge.chain.subject.scale = 1.0;
                            forge.chain.subject.pan_x = 0.0;
                            forge.chain.subject.pan_y = 0.0;
                            forge.chain.world.backlight = 0.0;
                            forge.chain.light.crush = if id == "knight" { 0.22 } else { 0.18 };
                            forge.chain.light.rim = if id == "knight" { 0.75 } else { 0.90 };
                            forge.session = art.make_forge_session(&forge.chain);
                            forge.dirty = true;
                            forge.status_msg = format!("Option A (2-Layer Diorama) active on {id}");
                        } else {
                            forge.status_msg = format!("No 2-layer assets yet for {id} (try Knight or Captain)");
                        }
                    }
                    DepthCompareMode::Mesh3dPlusBg => {
                        if art.has_asset_file(&glb_rel) {
                            forge.chain.subject.mesh_path = Some(glb_rel);
                            forge.chain.subject.plate_path = None;
                            forge.chain.subject.bg_plate_path =
                                art.has_asset_file(&bg_rel).then_some(bg_rel);
                            forge.chain.subject.fg_cutout = false;
                            forge.chain.subject.scene_plate = false;
                            forge.chain.subject.yaw = 0.0;
                            forge.chain.subject.pitch = 0.0;
                            if id == "knight" {
                                forge.chain.subject.scale = 1.08;
                                forge.chain.subject.pan_x = 0.56;
                                forge.chain.subject.pan_y = 0.14;
                                // Backlit monolith: pitch-black front silhouette + golden sun rim from behind
                                forge.chain.world.backlight = 1.05;
                                forge.chain.light.lx = 0.08;
                                forge.chain.light.ly = 0.22;
                                forge.chain.light.crush = 0.68;
                                forge.chain.light.rim = 1.45;
                            } else if id == "captain" {
                                forge.chain.subject.scale = 1.42;
                                forge.chain.subject.pan_x = -0.32;
                                forge.chain.subject.pan_y = 0.36;
                                // Side-lit golden armor: dark ink shadow left, sharp warm firelight right
                                forge.chain.world.backlight = 0.55;
                                forge.chain.light.lx = 0.88;
                                forge.chain.light.ly = 0.45;
                                forge.chain.light.crush = 0.34;
                                forge.chain.light.rim = 1.25;
                            } else {
                                forge.chain.subject.scale = 1.0;
                                forge.chain.subject.pan_x = 0.0;
                                forge.chain.subject.pan_y = 0.0;
                            }
                            forge.session = art.make_forge_session(&forge.chain);
                            forge.dirty = true;
                            forge.status_msg = format!("Option B (Real 3D .glb + Clean BG) active on {id}");
                        } else {
                            forge.status_msg = format!("No 3D .glb yet for {id} (try Knight or Captain)");
                        }
                    }
                    DepthCompareMode::OneLayerPom => {
                        if art.has_asset_file(&pom_rel) {
                            forge.chain.subject.mesh_path = None;
                            forge.chain.subject.bg_plate_path = None;
                            forge.chain.subject.plate_path = Some(pom_rel);
                            forge.chain.subject.fg_cutout = false;
                            forge.chain.subject.scene_plate = true;
                            forge.chain.subject.yaw = 0.0;
                            forge.chain.subject.pitch = 0.0;
                            forge.chain.subject.scale = 1.0;
                            forge.chain.subject.pan_x = 0.0;
                            forge.chain.subject.pan_y = 0.0;
                            forge.chain.world.backlight = 0.0;
                            forge.chain.light.crush = if id == "knight" { 0.22 } else { 0.18 };
                            forge.chain.light.rim = if id == "knight" { 0.75 } else { 0.90 };
                            forge.session = art.make_forge_session(&forge.chain);
                            forge.dirty = true;
                            forge.status_msg = format!("1-Layer POM baseline active on {id}");
                        } else {
                            forge.status_msg = format!("No 1-layer scene plate for {id}");
                        }
                    }
                }
            }
            ForgeBtn::StepCard(delta) => {
                let matches: Vec<usize> = forge
                    .cards
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| forge.filter.matches(c, *i >= forge.token_start))
                    .map(|(i, _)| i)
                    .collect();
                if !matches.is_empty() {
                    let cur = matches.iter().position(|&i| i == forge.card_idx).unwrap_or(0);
                    let len = matches.len() as i32;
                    let next_pos = ((cur as i32 + *delta).rem_euclid(len)) as usize;
                    let next_idx = matches[next_pos];
                    forge.card_idx = next_idx;
                    forge.active_aura = None;
                    let c = forge.cards[next_idx].clone();
                    if let Some(existing) = art.forge_chain_for(c.recipe_id) {
                        forge.chain = existing;
                    } else {
                        let mut starter = color_starter_chain(
                            c.primary.id(),
                            c.secondary.map(|s| s.id()),
                            None,
                        );
                        let (mesh_p, plate_p) = art.discover_subject_paths(c.recipe_id);
                        starter.subject.mesh_path = mesh_p;
                        starter.subject.scene_plate = plate_p.is_some();
                        starter.subject.plate_path = plate_p;
                        forge.chain = starter;
                    }
                    forge.active_patch = None;
                    forge.session = art.make_forge_session(&forge.chain);
                    forge.active_distort = 0;
                    forge.card_chrome_dirty = true;
                    forge.dirty = true;
                    forge.status_msg = format!("Inspecting {}", c.name);
                }
            }
            ForgeBtn::ResetPose => {
                if forge.chain.subject.scene_plate {
                    forge.chain.subject.yaw = 0.0;
                    forge.chain.subject.pitch = 0.0;
                    forge.chain.subject.scale = 1.0;
                } else {
                    let pose = forge
                        .active_patch
                        .and_then(|i| forge.patches.get(i))
                        .map(|p| (p.chain.subject.yaw, p.chain.subject.pitch, p.chain.subject.scale));
                    if let Some((yaw, pitch, scale)) = pose {
                        forge.chain.subject.yaw = yaw;
                        forge.chain.subject.pitch = pitch;
                        forge.chain.subject.scale = scale;
                    } else {
                        forge.chain.subject.yaw = 10.0;
                        forge.chain.subject.pitch = 4.0;
                        forge.chain.subject.scale = 1.02;
                    }
                }
                forge.dirty = true;
            }
            ForgeBtn::Save => {
                let chain = forge.chain.clone();
                if let Some(ai) = forge.active_aura {
                    let name = forge.auras[ai].name;
                    let id = name.to_lowercase();
                    match art.save_forge_aura(&id, chain) {
                        Ok(_) => {
                            forge.status_msg = format!(
                                "Saved Aura {name} → assets/cards/forge_recipes.json"
                            );
                        }
                        Err(e) => {
                            forge.status_msg = format!("Save error: {e}");
                        }
                    }
                } else {
                    let id = forge.active_card().recipe_id.to_string();
                    let name = forge.active_card().name;
                    match art.save_forge_chain(&id, chain) {
                        Ok(_) => {
                            forge.status_msg = format!(
                                "Saved {name} → assets/cards/forge_recipes.json (live on board)"
                            );
                        }
                        Err(e) => {
                            forge.status_msg = format!("Save error: {e}");
                        }
                    }
                }
            }
            ForgeBtn::ColorStarter => {
                let (prim_id, sec_id, name) = if let Some(ai) = forge.active_aura {
                    let a = forge.auras[ai];
                    (a.color.id(), None, a.name)
                } else {
                    let c = forge.active_card();
                    (c.primary.id(), c.secondary.map(|s| s.id()), c.name)
                };
                let mut starter = color_starter_chain(prim_id, sec_id, None);
                starter.subject.mesh_path = forge.chain.subject.mesh_path.clone();
                starter.subject.plate_path = forge.chain.subject.plate_path.clone();
                starter.subject.bg_plate_path = forge.chain.subject.bg_plate_path.clone();
                starter.subject.scene_plate = forge.chain.subject.scene_plate;
                starter.subject.fg_cutout = forge.chain.subject.fg_cutout;
                forge.chain = starter;
                forge.active_patch = None;
                forge.active_distort = 0;
                forge.dirty = true;
                forge.status_msg = format!("Applied {prim_id} color starter to {name}");
            }
            ForgeBtn::SetFilter(f) => {
                forge.filter = *f;
            }
            ForgeBtn::SelectCard(idx) => {
                if *idx < forge.cards.len() {
                    forge.card_idx = *idx;
                    forge.active_aura = None;
                    let c = forge.cards[*idx].clone();
                    if let Some(existing) = art.forge_chain_for(c.recipe_id) {
                        forge.chain = existing;
                        forge.active_patch = None;
                    } else {
                        let mut starter = color_starter_chain(
                            c.primary.id(),
                            c.secondary.map(|s| s.id()),
                            None,
                        );
                        let (mesh_p, plate_p) = art.discover_subject_paths(c.recipe_id);
                        starter.subject.mesh_path = mesh_p;
                        starter.subject.scene_plate = plate_p.is_some();
                        starter.subject.plate_path = plate_p;
                        forge.chain = starter;
                        forge.active_patch = None;
                    }
                    forge.session = art.make_forge_session(&forge.chain);
                    forge.active_distort = 0;
                    forge.card_chrome_dirty = true;
                    forge.dirty = true;
                    let src = if forge.chain.subject.mesh_path.is_some() {
                        "GLB mesh"
                    } else if forge.chain.subject.plate_path.is_some() {
                        if forge.chain.subject.scene_plate {
                            "2.5D scene plate"
                        } else {
                            "2.5D relief plate"
                        }
                    } else {
                        "draft (no mesh/plate yet)"
                    };
                    forge.status_msg = format!("Editing {} ({src})", c.name);
                }
            }
            ForgeBtn::SelectAura(idx) => {
                if *idx < forge.auras.len() {
                    forge.active_aura = Some(*idx);
                    let a = forge.auras[*idx];
                    let id = a.name.to_lowercase();
                    if let Some(existing) = art.forge_aura_chain_for(&id) {
                        forge.chain = existing;
                    } else {
                        let mut starter = color_starter_chain(a.color.id(), None, None);
                        let (mesh_p, plate_p) = art.discover_subject_paths(&id);
                        starter.subject.mesh_path = mesh_p;
                        starter.subject.scene_plate = plate_p.is_some();
                        starter.subject.plate_path = plate_p;
                        forge.chain = starter;
                    }
                    forge.active_patch = None;
                    forge.session = art.make_forge_session(&forge.chain);
                    forge.active_distort = 0;
                    forge.card_chrome_dirty = true;
                    forge.dirty = true;
                    let src = if forge.chain.subject.plate_path.is_some() {
                        "2.5D scene plate"
                    } else {
                        "draft (no plate yet)"
                    };
                    forge.status_msg = format!("Editing Aura {} ({src})", a.name);
                }
            }
            ForgeBtn::LoadPatch(idx) => {
                if let Some(p) = forge.patches.get(*idx).cloned() {
                    let prev_mesh = forge.chain.subject.mesh_path.clone();
                    let prev_plate = forge.chain.subject.plate_path.clone();
                    let prev_bg = forge.chain.subject.bg_plate_path.clone();
                    let prev_scene = forge.chain.subject.scene_plate;
                    let prev_fg = forge.chain.subject.fg_cutout;
                    forge.chain = p.chain;
                    forge.chain.subject.mesh_path = prev_mesh;
                    forge.chain.subject.plate_path = prev_plate;
                    forge.chain.subject.bg_plate_path = prev_bg;
                    forge.chain.subject.scene_plate = prev_scene;
                    forge.chain.subject.fg_cutout = prev_fg;
                    forge.active_patch = Some(*idx);
                    forge.active_distort = 0;
                    forge.dirty = true;
                    forge.status_msg = format!("Loaded patch · {}", p.name);
                }
            }
            ForgeBtn::WorldMode(m) => {
                forge.chain.world.mode = *m;
                forge.active_patch = None;
                forge.dirty = true;
            }
            ForgeBtn::Emitter(e) => {
                forge.chain.light.emitter = *e;
                forge.active_patch = None;
                forge.dirty = true;
            }
            ForgeBtn::PrintMode(pm) => {
                forge.chain.print.mode = *pm;
                forge.active_patch = None;
                forge.dirty = true;
            }
            ForgeBtn::WarpMode(wm) => {
                let idx = forge.active_distort;
                if let Some(DistortNode::FieldWarp { mode, .. }) = forge.chain.distort.get_mut(idx)
                {
                    *mode = *wm;
                    forge.dirty = true;
                }
            }
            ForgeBtn::Ramp(id) => {
                forge.chain.grade.ramp = id.clone();
                forge.active_patch = None;
                forge.dirty = true;
            }
            ForgeBtn::ToggleBypass(slot) => {
                match slot {
                    ModuleSlot::Subject => forge.chain.subject.bypass = !forge.chain.subject.bypass,
                    ModuleSlot::World => forge.chain.world.bypass = !forge.chain.world.bypass,
                    ModuleSlot::Light => forge.chain.light.bypass = !forge.chain.light.bypass,
                    ModuleSlot::Print => forge.chain.print.bypass = !forge.chain.print.bypass,
                    ModuleSlot::Grade => forge.chain.grade.bypass = !forge.chain.grade.bypass,
                    ModuleSlot::ActiveDistort => {
                        let idx = forge.active_distort;
                        if let Some(d) = forge.chain.distort.get_mut(idx) {
                            match d {
                                DistortNode::ScanTear { bypass, .. }
                                | DistortNode::EchoCascade { bypass, .. }
                                | DistortNode::FieldWarp { bypass, .. }
                                | DistortNode::Scatter { bypass, .. } => *bypass = !*bypass,
                            }
                        }
                    }
                }
                forge.dirty = true;
            }
            ForgeBtn::AddDistort(kind) => {
                let node = match kind {
                    DistortKind::ScanTear => DistortNode::ScanTear {
                        bands: 6.0,
                        shear: 0.54,
                        jagged: 0.56,
                        bypass: false,
                    },
                    DistortKind::EchoCascade => DistortNode::EchoCascade {
                        count: 4.0,
                        drift: 0.56,
                        angle: 48.0,
                        scale_step: 0.22,
                        heat: 0.88,
                        bypass: false,
                    },
                    DistortKind::FieldWarp => DistortNode::FieldWarp {
                        mode: WarpMode::Curl,
                        amount: 0.26,
                        scale: 1.0,
                        bypass: false,
                    },
                    DistortKind::Scatter => DistortNode::Scatter {
                        spread: 0.24,
                        edge_bias: 0.84,
                        burn: 0.36,
                        bypass: false,
                    },
                };
                forge.chain.distort.push(node);
                forge.active_distort = forge.chain.distort.len().saturating_sub(1);
                forge.active_patch = None;
                forge.dirty = true;
            }
            ForgeBtn::SelectDistort(idx) => {
                if *idx < forge.chain.distort.len() {
                    forge.active_distort = *idx;
                }
            }
            ForgeBtn::RemoveActiveDistort => {
                let idx = forge.active_distort;
                if idx < forge.chain.distort.len() {
                    forge.chain.distort.remove(idx);
                    forge.active_distort = forge.active_distort.min(forge.chain.distort.len().saturating_sub(1));
                    forge.dirty = true;
                }
            }
        }
    }

    // 2) Continuous direct manipulation: portrait orbit, lamp pad, drag sliders
    let Ok(window) = windows.single() else {
        return;
    };
    let sf = window.scale_factor();
    let cursor = window.cursor_position();

    if mouse.just_released(MouseButton::Left) {
        forge.drag = DragMode::None;
    }

    if mouse.just_pressed(MouseButton::Left)
        && let Some(cpos) = cursor
    {
        if let Ok((inter, _, _)) = hero_q.single()
            && *inter == Interaction::Pressed
        {
            forge.drag = DragMode::Orbit;
            forge.drag_start_pos = cpos;
            forge.drag_start_yaw = forge.chain.subject.yaw;
            forge.drag_start_pitch = forge.chain.subject.pitch;
        } else if let Ok((inter, _, _)) = lamp_q.single()
            && *inter == Interaction::Pressed
        {
            forge.drag = DragMode::Lamp;
        } else {
            for (inter, slider, _, _) in &sliders_q {
                if *inter == Interaction::Pressed {
                    forge.drag = DragMode::Slider(slider.0);
                    break;
                }
            }
        }
    }

    if mouse.pressed(MouseButton::Left)
        && let Some(cpos) = cursor
    {
        match forge.drag {
            DragMode::None => {}
            DragMode::Orbit => {
                let d = cpos - forge.drag_start_pos;
                let ny = (forge.drag_start_yaw + d.x * 0.40).clamp(-75.0, 75.0);
                let np = (forge.drag_start_pitch + d.y * 0.30).clamp(-45.0, 45.0);
                if (ny - forge.chain.subject.yaw).abs() > 0.05
                    || (np - forge.chain.subject.pitch).abs() > 0.05
                {
                    forge.chain.subject.yaw = ny;
                    forge.chain.subject.pitch = np;
                    forge.dirty = true;
                }
            }
            DragMode::Lamp => {
                if let Ok((_, gt, comp)) = lamp_q.single()
                    && let Some(uv) = node_uv(cpos, sf, gt, comp)
                {
                    let mut nx = (uv.x - 0.5) * 2.15;
                    let mut ny = -(uv.y - 0.5) * 2.15;
                    let l = nx.hypot(ny);
                    if l > 1.08 {
                        nx = nx / l * 1.08;
                        ny = ny / l * 1.08;
                    }
                    if (nx - forge.chain.light.lx).abs() > 0.002
                        || (ny - forge.chain.light.ly).abs() > 0.002
                    {
                        forge.chain.light.lx = nx;
                        forge.chain.light.ly = ny;
                        forge.dirty = true;
                    }
                }
            }
            DragMode::Slider(param) => {
                for (_, slider, gt, comp) in &sliders_q {
                    if slider.0 == param
                        && let Some(uv) = node_uv(cpos, sf, gt, comp)
                    {
                        let d_idx = forge.active_distort;
                        let prev = param.get(&forge.chain, d_idx);
                        let (lo, hi) = param.range(forge.chain.distort.get(d_idx));
                        let val = lo + uv.x.clamp(0.0, 1.0) * (hi - lo);
                        param.set(&mut forge.chain, d_idx, val);
                        let after = param.get(&forge.chain, d_idx);
                        if (after - prev).abs() > 1e-4 {
                            forge.dirty = true;
                        }
                        break;
                    }
                }
            }
        }
    }

    // Real 3D Card Inspect hover-tilt: exact same plane-raycast & tilt curve as clicking
    // a card on the tabletop (`board.rs`), tilting BOTH the 3D Bevy card mesh and its inner portrait!
    if forge.card_zoom {
        let dt = time.delta_secs().clamp(0.0005, 0.05);
        let elapsed = time.elapsed_secs();
        let tilt_smooth = 1.0 - (-20.0 * dt).exp();
        let mut target_tilt = Vec2::ZERO;
        if let (Ok(win), Ok((cam, gt))) = (windows.single(), cam_q.single())
            && let Some(pt) = cursor_on_plane_z(cam, gt, win, INSPECT_Z)
        {
            let half = Vec2::new(CARD_WORLD_W, CARD_WORLD_H) * 0.5 * INSPECT_SCALE;
            let rel = pt / half;
            if rel.x.abs() <= 1.35 && rel.y.abs() <= 1.35 {
                target_tilt = rel.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
            }
        }
        let next_tilt = forge.hover_tilt.lerp(target_tilt, tilt_smooth);
        let moved = (next_tilt - forge.hover_tilt).length() > 0.004;
        forge.hover_tilt = if next_tilt.length() < 0.006 && target_tilt == Vec2::ZERO {
            Vec2::ZERO
        } else {
            next_tilt
        };
        if moved && (elapsed - forge.last_zoom_render_t) >= (1.0 / 30.0) {
            forge.last_zoom_render_t = elapsed;
            forge.dirty = true;
        }
    } else if forge.hover_tilt != Vec2::ZERO {
        forge.hover_tilt = Vec2::ZERO;
        forge.dirty = true;
    }

    // Scroll wheel zoom on Hero well
    for ev in wheel.read() {
        if let Ok((inter, _, _)) = hero_q.single()
            && *inter != Interaction::None
        {
            let factor = if ev.y > 0.0 { 1.05 } else { 0.95 };
            forge.chain.subject.scale = (forge.chain.subject.scale * factor).clamp(0.55, 1.55);
            forge.dirty = true;
        }
    }
}

#[derive(SystemParam)]
pub struct ForgeUiNodes<'w, 's> {
    root_q: Query<'w, 's, Entity, With<ForgeOverlayRoot>>,
    daw_shell_q: Query<'w, 's, Entity, With<ForgeDawShell>>,
    zoom_bar_q: Query<'w, 's, Entity, With<ForgeZoomBar>>,
    zoom_badge_q: Query<'w, 's, Entity, With<ForgeZoomBadge>>,
    badge_q: Query<'w, 's, Entity, With<ForgeCardBadge>>,
    status_q: Query<'w, 's, Entity, With<ForgeStatusText>>,
    chain_q: Query<'w, 's, Entity, With<ForgeChainText>>,
    dtitle_q: Query<'w, 's, Entity, With<ForgeDistortTitle>>,
    warp_row_q: Query<'w, 's, Entity, With<ForgeWarpRow>>,
    lamp_dot_q: Query<'w, 's, Entity, With<ForgeLampDot>>,
    fills_q: Query<'w, 's, (Entity, &'static ForgeSliderFill)>,
    vals_q: Query<'w, 's, (Entity, &'static ForgeSliderVal)>,
    lbls_q: Query<'w, 's, (Entity, &'static ForgeSliderLabel)>,
    drows_q: Query<'w, 's, (Entity, &'static ForgeDistortRow)>,
    leds_q: Query<'w, 's, (Entity, &'static ForgeBypassLed)>,
    btns_q: Query<'w, 's, (Entity, &'static ForgeBtn)>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_forge_ui(
    time: Res<Time>,
    mut forge: ResMut<ForgeStudio>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut root_vis: Query<
        &mut Visibility,
        (
            With<ForgeOverlayRoot>,
            Without<Stage>,
            Without<Forge3dCard>,
            Without<Forge3dShadow>,
        ),
    >,
    mut stage_vis: Query<
        &mut Visibility,
        (
            With<Stage>,
            Without<ForgeOverlayRoot>,
            Without<Forge3dCard>,
            Without<Forge3dShadow>,
        ),
    >,
    mut card3d_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<Forge3dCard>,
            Without<Forge3dShadow>,
            Without<ForgeOverlayRoot>,
            Without<Stage>,
        ),
    >,
    mut shadow3d_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<Forge3dShadow>,
            Without<Forge3dCard>,
            Without<ForgeOverlayRoot>,
            Without<Stage>,
        ),
    >,
    mut texts: Query<&mut Text>,
    mut nodes: Query<&mut Node>,
    mut bgs: Query<&mut BackgroundColor>,
    mut borders: Query<&mut BorderColor>,
    ui: ForgeUiNodes,
) {
    let show_3d = forge.open && forge.card_zoom;

    if let Ok(mut vis) = root_vis.single_mut() {
        let want = if forge.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
    }
    if let Ok(mut svis) = stage_vis.single_mut() {
        let want = if show_3d {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        if *svis != want {
            *svis = want;
        }
    }
    if let Ok((mut tf, mut vis)) = card3d_q.single_mut() {
        let want = if show_3d {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        if show_3d {
            let elapsed = time.elapsed_secs();
            let idle = (elapsed * 1.4).sin() * 0.03;
            let max_angle = 0.24;
            tf.translation = Vec3::new(0.0, 0.0, INSPECT_Z + idle);
            tf.rotation = Quat::from_euler(
                EulerRot::YXZ,
                forge.hover_tilt.x * max_angle,
                -forge.hover_tilt.y * max_angle,
                0.0,
            );
            tf.scale = Vec3::splat(INSPECT_SCALE);
            let is_dual = forge.active_aura.is_none() && forge.active_card().is_combined();
            if let Some(mat) = surface_mats.get_mut(&forge.surface_mat) {
                mat.state = Vec4::new(
                    forge.hover_tilt.x,
                    forge.hover_tilt.y,
                    1.0,
                    if is_dual { 1.0 } else { 0.0 },
                );
                mat.fx = Vec4::ZERO;
            }
        }
    }
    if let Ok((mut stf, mut svis)) = shadow3d_q.single_mut() {
        let want = if show_3d {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *svis != want {
            *svis = want;
        }
        if show_3d {
            let lift = (INSPECT_Z - REST_Z).max(0.0);
            let proj = (CAM_Z - SHADOW_Z) / (CAM_Z - INSPECT_Z).max(1.0);
            let offset = Vec2::new(0.05, -0.09) * (1.0 + lift * 0.55);
            stf.translation = offset.extend(SHADOW_Z + 0.02);
            stf.scale = Vec3::splat((INSPECT_SCALE * proj * (1.0 + lift * 0.04)).max(0.0001));
            if let Some(smat) = shadow_mats.get_mut(&forge.shadow_mat) {
                let softness = (0.07 + lift * 0.035).min(0.24);
                let opacity = (0.62 - lift * 0.07).clamp(0.18, 0.62);
                smat.params = Vec4::new(softness, opacity, 0.0, 0.0);
            }
        }
    }

    if !forge.open {
        return;
    }

    if forge.card_chrome_dirty {
        if let Some(ai) = forge.active_aura {
            let def = forge.auras[ai];
            let achrome = art.bake_aura_preview_chrome(&def);
            if let Some(img) = images.get_mut(&forge.card_img)
                && let Some(data) = img.data.as_mut()
                && data.len() == achrome.base_rgba.len()
            {
                data.copy_from_slice(&achrome.base_rgba);
            }
            forge.aura_chrome = Some(achrome);
            forge.chrome = None;
        } else {
            let def = forge.active_card().clone();
            let chrome = art.bake_preview_chrome(&def);
            if let Some(img) = images.get_mut(&forge.card_img)
                && let Some(data) = img.data.as_mut()
                && data.len() == chrome.base_rgba.len()
            {
                data.copy_from_slice(&chrome.base_rgba);
            }
            forge.chrome = Some(chrome);
            forge.aura_chrome = None;
        }
        forge.card_chrome_dirty = false;
        forge.dirty = true;
    }

    // Switch overlay between full obsidian DAW shell and transparent real-3D Bevy Card Inspect
    if let Ok(e) = ui.root_q.single()
        && let Ok(mut bg) = bgs.get_mut(e)
    {
        bg.0 = if show_3d {
            Color::NONE
        } else {
            Color::srgba(0.02, 0.016, 0.032, 0.90)
        };
    }
    if let Ok(e) = ui.daw_shell_q.single()
        && let Ok(mut n) = nodes.get_mut(e)
    {
        let want = if show_3d { Display::None } else { Display::Flex };
        if n.display != want {
            n.display = want;
        }
    }
    if let Ok(e) = ui.zoom_bar_q.single()
        && let Ok(mut n) = nodes.get_mut(e)
    {
        let want = if show_3d { Display::Flex } else { Display::None };
        if n.display != want {
            n.display = want;
        }
    }

    // Re-render portrait + preview card aperture (zero tabletop rebake until Save/Close!).
    if forge.dirty {
        let t0 = Instant::now();
        let mut chain = forge.chain.clone();
        if forge.hover_tilt.length_squared() > 0.0004 {
            let (yg, pg) = if chain.subject.mesh_path.is_some() {
                (11.0, 7.0)
            } else {
                (9.5, 6.5)
            };
            chain.subject.yaw = (chain.subject.yaw + forge.hover_tilt.x * yg).clamp(-75.0, 75.0);
            chain.subject.pitch = (chain.subject.pitch + forge.hover_tilt.y * pg).clamp(-45.0, 45.0);
            chain.light.lx = (chain.light.lx + forge.hover_tilt.x * 0.18).clamp(-1.05, 1.05);
            chain.light.ly = (chain.light.ly - forge.hover_tilt.y * 0.14).clamp(-1.05, 1.05);
        }
        let inspect = forge.inspect_normals;
        let (rgba, tris) = if inspect {
            (
                forge.session.render_normals_rgba(&chain, 0.0).to_vec(),
                forge.last_tris,
            )
        } else {
            let (slice, stats) = forge.session.render_rgba(&chain, 0.0);
            (slice.to_vec(), stats.tri_count)
        };
        forge.last_render_ms = t0.elapsed().as_secs_f32() * 1000.0;
        forge.last_tris = tris;
        forge.dirty = false;

        if let Some(img) = images.get_mut(&forge.portrait_img)
            && let Some(data) = img.data.as_mut()
            && data.len() == rgba.len()
        {
            data.copy_from_slice(&rgba);
        }
        if let Some(achrome) = forge.aura_chrome.as_ref()
            && let Some(img) = images.get_mut(&forge.card_img)
            && let Some(data) = img.data.as_mut()
            && data.len() == achrome.base_rgba.len()
        {
            let _ = composite_aura_forge_into(data, achrome, &rgba);
        } else if let Some(chrome) = forge.chrome.as_ref()
            && let Some(img) = images.get_mut(&forge.card_img)
            && let Some(data) = img.data.as_mut()
            && data.len() == chrome.base_rgba.len()
        {
            let _ = composite_unit_forge_into(data, chrome, &rgba);
        }
    }

    // Active ramp accent color from UiTokens
    let tokens: &UiTokens = &art.ui_tokens;
    let ramp = tokens
        .ramp(&forge.chain.grade.ramp)
        .or_else(|| tokens.ramps.first());
    let c_accent = ramp
        .map(|r| hex_color(&r.accent, Color::srgb(0.60, 0.36, 1.0)))
        .unwrap_or(Color::srgb(0.60, 0.36, 1.0));
    let c_accent_hi = ramp
        .map(|r| hex_color(&r.accent_hi, Color::srgb(0.86, 1.0, 0.58)))
        .unwrap_or(Color::srgb(0.86, 1.0, 0.58));
    let c_well = hex_color(&tokens.surfaces.well, Color::srgb(0.024, 0.02, 0.032));
    let c_line = Color::srgba(0.93, 0.91, 0.95, 0.14);

    // Header badge & status telemetry
    let (item_name, color_id, is_saved) = if let Some(ai) = forge.active_aura {
        let a = forge.auras[ai];
        (a.name, a.color.id(), art.forge_aura_chain_for(&a.name.to_lowercase()).is_some())
    } else {
        let c = forge.active_card();
        (c.name, c.primary.id(), art.forge_chain_for(c.recipe_id).is_some())
    };
    let saved_tag = if is_saved { "Saved" } else { "Draft" };
    let src_info = if forge.session.has_relief_plate() {
        if forge.chain.subject.fg_cutout {
            "2-layer diorama".to_string()
        } else if forge.chain.subject.scene_plate {
            "1-layer POM".to_string()
        } else {
            "2.5D plate".to_string()
        }
    } else if forge.session.has_bg_plate() {
        format!("3D {} tris + BG", forge.last_tris)
    } else {
        format!("{} tris", forge.last_tris)
    };
    if let Ok(ze) = ui.zoom_badge_q.single()
        && let Ok(mut zt) = texts.get_mut(ze)
    {
        let znext = format!("3D INSPECT · {} ({})", item_name, src_info);
        if zt.0 != znext {
            zt.0 = znext;
        }
    }
    if let Ok(e) = ui.badge_q.single()
        && let Ok(mut t) = texts.get_mut(e)
    {
        let next = format!(
            "{} · {} [{}] · {}/{} forged · {:.1}ms ({})",
            item_name,
            color_id,
            saved_tag,
            art.forge_saved_count(),
            forge.cards.len() + forge.auras.len(),
            forge.last_render_ms,
            src_info
        );
        if t.0 != next {
            t.0 = next;
        }
    }
    if let Ok(e) = ui.status_q.single()
        && let Ok(mut t) = texts.get_mut(e)
        && t.0 != forge.status_msg
    {
        t.0 = forge.status_msg.clone();
    }

    // Signal chain readout
    if let Ok(e) = ui.chain_q.single()
        && let Ok(mut t) = texts.get_mut(e)
    {
        let mut parts = vec!["Subject | 3D Buf".to_string(), "World".into(), "Light".into()];
        for (i, d) in forge.chain.distort.iter().enumerate() {
            let nm = match d {
                DistortNode::ScanTear { .. } => "Scan Tear",
                DistortNode::EchoCascade { .. } => "Echo",
                DistortNode::FieldWarp { .. } => "Warp",
                DistortNode::Scatter { .. } => "Scatter",
            };
            if i == forge.active_distort {
                parts.push(format!("[{nm}]"));
            } else {
                parts.push(nm.into());
            }
        }
        parts.push("Print".into());
        parts.push("Grade".into());
        let s = parts.join(" > ");
        if t.0 != s {
            t.0 = s;
        }
    }

    // Active Distort module title & labels
    let active_d = forge.chain.distort.get(forge.active_distort);
    if let Ok(e) = ui.dtitle_q.single()
        && let Ok(mut t) = texts.get_mut(e)
    {
        let title = match active_d {
            Some(DistortNode::ScanTear { .. }) => "Scan Tear",
            Some(DistortNode::EchoCascade { .. }) => "Echo Cascade",
            Some(DistortNode::FieldWarp { .. }) => "Field Warp",
            Some(DistortNode::Scatter { .. }) => "Scatter",
            None => "No Distort Active",
        };
        if t.0 != title {
            t.0 = title.to_string();
        }
    }
    if let Ok(e) = ui.warp_row_q.single()
        && let Ok(mut n) = nodes.get_mut(e)
    {
        n.display = if matches!(active_d, Some(DistortNode::FieldWarp { .. })) {
            Display::Flex
        } else {
            Display::None
        };
    }

    let (d_labels, d_count): ([&str; 4], usize) = match active_d {
        Some(DistortNode::ScanTear { .. }) => (["BANDS", "SHEAR", "JAGGED", ""], 3),
        Some(DistortNode::EchoCascade { .. }) => (["ECHOES", "DRIFT", "ANGLE", "HEAT SHIFT"], 4),
        Some(DistortNode::FieldWarp { .. }) => (["AMOUNT", "SCALE", "", ""], 2),
        Some(DistortNode::Scatter { .. }) => (["SPREAD", "EDGE BIAS", "BURN", ""], 3),
        None => (["", "", "", ""], 0),
    };
    for (e, row) in &ui.drows_q {
        if let Ok(mut n) = nodes.get_mut(e) {
            n.display = if row.0 < d_count {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
    for (e, lbl) in &ui.lbls_q {
        let want = match lbl.0 {
            ForgeParam::DistortA => Some(d_labels[0]),
            ForgeParam::DistortB => Some(d_labels[1]),
            ForgeParam::DistortC => Some(d_labels[2]),
            ForgeParam::DistortD => Some(d_labels[3]),
            _ => None,
        };
        if let Some(w) = want
            && let Ok(mut t) = texts.get_mut(e)
            && t.0 != w
        {
            t.0 = w.to_string();
        }
    }

    // Lamp orb reticle position
    if let Ok(e) = ui.lamp_dot_q.single() {
        if let Ok(mut n) = nodes.get_mut(e) {
            let x = (52.0 + forge.chain.light.lx * 42.0 - 6.0).clamp(4.0, 88.0);
            let y = (52.0 - forge.chain.light.ly * 42.0 - 6.0).clamp(4.0, 88.0);
            n.left = Val::Px(x);
            n.top = Val::Px(y);
        }
        if let Ok(mut bg) = bgs.get_mut(e) {
            bg.0 = c_accent_hi;
        }
    }

    // Slider fills & value readouts
    let d_idx = forge.active_distort;
    for (e, fill) in &ui.fills_q {
        let v = fill.0.get(&forge.chain, d_idx);
        let (lo, hi) = fill.0.range(active_d);
        let pct = ((v - lo) / (hi - lo).max(1e-5)).clamp(0.0, 1.0) * 100.0;
        if let Ok(mut n) = nodes.get_mut(e) {
            n.width = Val::Percent(pct);
        }
        if let Ok(mut bg) = bgs.get_mut(e) {
            bg.0 = c_accent;
        }
    }
    for (e, val) in &ui.vals_q {
        let v = val.0.get(&forge.chain, d_idx);
        let s = val.0.format_val(v, active_d);
        if let Ok(mut t) = texts.get_mut(e)
            && t.0 != s
        {
            t.0 = s;
        }
    }

    // Bypass LEDs
    for (e, led) in &ui.leds_q {
        let bypassed = match led.0 {
            ModuleSlot::Subject => forge.chain.subject.bypass,
            ModuleSlot::World => forge.chain.world.bypass,
            ModuleSlot::Light => forge.chain.light.bypass,
            ModuleSlot::Print => forge.chain.print.bypass,
            ModuleSlot::Grade => forge.chain.grade.bypass,
            ModuleSlot::ActiveDistort => match active_d {
                Some(
                    DistortNode::ScanTear { bypass, .. }
                    | DistortNode::EchoCascade { bypass, .. }
                    | DistortNode::FieldWarp { bypass, .. }
                    | DistortNode::Scatter { bypass, .. },
                ) => *bypass,
                None => true,
            },
        };
        if let Ok(mut bg) = bgs.get_mut(e) {
            bg.0 = if bypassed {
                Color::srgb(0.24, 0.22, 0.28)
            } else {
                c_accent_hi
            };
        }
    }

    // Active button borders / fills + filtered card/aura visibility
    for (e, btn) in &ui.btns_q {
        if let ForgeBtn::SelectCard(i) = btn
            && let Some(card) = forge.cards.get(*i)
            && let Ok(mut n) = nodes.get_mut(e)
        {
            let show = show_3d || forge.filter.matches(card, *i >= forge.token_start);
            let want = if show { Display::Flex } else { Display::None };
            if n.display != want {
                n.display = want;
            }
        } else if let ForgeBtn::SelectAura(_) = btn
            && let Ok(mut n) = nodes.get_mut(e)
        {
            let want = if forge.filter == ForgeFilter::Auras {
                Display::Flex
            } else {
                Display::None
            };
            if n.display != want {
                n.display = want;
            }
        }
        let active_depth = forge.current_depth_mode();
        let active = match btn {
            ForgeBtn::SetFilter(f) => *f == forge.filter,
            ForgeBtn::SelectCard(i) => forge.active_aura.is_none() && *i == forge.card_idx,
            ForgeBtn::SelectAura(i) => forge.active_aura == Some(*i),
            ForgeBtn::LoadPatch(i) => forge.active_patch == Some(*i),
            ForgeBtn::WorldMode(m) => forge.chain.world.mode == *m,
            ForgeBtn::Emitter(em) => forge.chain.light.emitter == *em,
            ForgeBtn::PrintMode(pm) => forge.chain.print.mode == *pm,
            ForgeBtn::WarpMode(wm) => matches!(active_d, Some(DistortNode::FieldWarp { mode, .. }) if mode == wm),
            ForgeBtn::Ramp(id) => forge.chain.grade.ramp == *id,
            ForgeBtn::Inspect => forge.inspect_normals,
            ForgeBtn::ToggleCardZoom => forge.card_zoom,
            ForgeBtn::SetDepthMode(dm) => active_depth == Some(*dm),
            ForgeBtn::SelectDistort(i) => *i == forge.active_distort && *i < forge.chain.distort.len(),
            _ => false,
        };
        if let Ok(mut b) = borders.get_mut(e) {
            let saved_card = match btn {
                ForgeBtn::SelectCard(i) => forge
                    .cards
                    .get(*i)
                    .is_some_and(|c| art.forge_chain_for(c.recipe_id).is_some()),
                ForgeBtn::SelectAura(i) => forge
                    .auras
                    .get(*i)
                    .is_some_and(|a| art.forge_aura_chain_for(&a.name.to_lowercase()).is_some()),
                _ => false,
            };
            *b = BorderColor::all(if active {
                c_accent
            } else if saved_card {
                hex_color(&tokens.inks.brass, Color::srgb(0.72, 0.60, 0.38))
            } else {
                c_line
            });
        }
        if let Ok(mut bg) = bgs.get_mut(e) {
            bg.0 = if active {
                c_accent.with_alpha(0.22)
            } else {
                c_well
            };
        }
    }
}

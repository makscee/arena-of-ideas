//! 3D tabletop renderer: `Camera3d` + `OverlayTableCamera`, persistent `Mesh3d` card
//! reconciliation, dynamic `ShadowMaterial` drop shadows, live cursor X/Y tilt & GPU 2.5D
//! portrait depth parallax, 3D deal flips, lifted 3D drag ghost, interactive 3D zoom card,
//! 3D board chain-flow connectors, and typed 3D directional battle beams.

use super::{
    card_tex::{CARD_DESIGN_H, CARD_DESIGN_W, CardTexCache, portrait_uv_rect},
    motion::{Motion, animate_notes},
    *,
};
use crate::{
    layout::{CAM_Z, DESIGN_H, DESIGN_W, PX_PER_UNIT, fit_fov, fit_scale, to_world_at},
    materials::{CardSurfaceMaterial, ShadowMaterial},
};
use bevy::camera::visibility::RenderLayers;
use std::f32::consts::PI;

const DESK_Z: f32 = -1.20;
const CONNECTOR_Z: f32 = 0.08;
const SHADOW_Z: f32 = -0.18;
const REST_Z: f32 = 0.0;
const HOVER_Z: f32 = 0.58;
const BEAM_Z: f32 = 1.15;
const DRAG_GHOST_Z: f32 = 2.05;
const ZOOM_CARD_Z: f32 = 3.20;

const CARD_WORLD_W: f32 = CARD_DESIGN_W / PX_PER_UNIT;
const CARD_WORLD_H: f32 = CARD_DESIGN_H / PX_PER_UNIT;

#[derive(Component)]
pub(crate) struct MainTableCamera;

#[derive(Component)]
pub(crate) struct OverlayTableCamera;

/// Letterboxed 1920×1080 2D HUD root aligned 1:1 with the 3D `Camera3d` design plane.
#[derive(Component)]
pub(crate) struct CoreHudRoot;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CardSlotKey {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl CardSlotKey {
    pub(crate) fn from_area(area: Area) -> Self {
        Self {
            x: area.0.round() as i32,
            y: area.1.round() as i32,
            w: area.2.round() as i32,
            h: area.3.round() as i32,
        }
    }
}

struct Card3dSlot {
    area: Area,
    card: Card,
    active: bool,
    card_entity: Entity,
    shadow_entity: Entity,
    surface_mat: Handle<CardSurfaceMaterial>,
    shadow_mat: Handle<ShadowMaterial>,
    front_face: Handle<Image>,
    front_depth: Handle<Image>,
    portrait_rect: Vec4,
    showing_back: bool,
    on_overlay: bool,
    tilt: Vec2,
    hover: f32,
    lift: f32,
    fx: CardFx,
}

struct OverlayCardRig {
    card_entity: Entity,
    shadow_entity: Entity,
    surface_mat: Handle<CardSurfaceMaterial>,
    shadow_mat: Handle<ShadowMaterial>,
    current: Option<Card>,
    tilt: Vec2,
    prev_pos: Option<Vec2>,
    velocity: Vec2,
}

#[derive(Resource)]
pub(crate) struct Table3dAssets {
    card_mesh: Handle<Mesh>,
    shadow_mesh: Handle<Mesh>,
    quad_mesh: Handle<Mesh>,
}

impl Table3dAssets {
    #[cfg(test)]
    pub(crate) fn for_test(meshes: &mut Assets<Mesh>) -> Self {
        Self {
            card_mesh: meshes.add(Rectangle::new(CARD_WORLD_W, CARD_WORLD_H)),
            shadow_mesh: meshes.add(Rectangle::new(CARD_WORLD_W * 1.24, CARD_WORLD_H * 1.24)),
            quad_mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        }
    }
}

#[derive(Resource)]
pub(crate) struct Table3dState {
    pub(crate) hud_root: Entity,
    slots: HashMap<CardSlotKey, Card3dSlot>,
    hovered_slot: Option<CardSlotKey>,
    drag_rig: OverlayCardRig,
    zoom_rig: OverlayCardRig,
    drag_spec: Option<DragGhost>,
    zoom_spec: Option<ZoomCard>,
    connectors: Vec<BoardConnector>,
    beams: Vec<Beam>,
    fx_entities: Vec<Entity>,
    fx_mats: Vec<Handle<StandardMaterial>>,
}

impl Table3dState {
    #[cfg(test)]
    pub(crate) fn for_test(
        commands: &mut Commands,
        assets: &Table3dAssets,
        surface_mats: &mut Assets<CardSurfaceMaterial>,
        shadow_mats: &mut Assets<ShadowMaterial>,
        tex_cache: &CardTexCache,
    ) -> Self {
        let hud_root = commands.spawn_empty().id();
        let drag_rig = spawn_overlay_rig(
            commands,
            assets,
            surface_mats,
            shadow_mats,
            tex_cache,
            DRAG_GHOST_Z,
        );
        let zoom_rig = spawn_overlay_rig(
            commands,
            assets,
            surface_mats,
            shadow_mats,
            tex_cache,
            ZOOM_CARD_Z,
        );
        Self {
            hud_root,
            slots: HashMap::new(),
            hovered_slot: None,
            drag_rig,
            zoom_rig,
            drag_spec: None,
            zoom_spec: None,
            connectors: Vec::new(),
            beams: Vec::new(),
            fx_entities: Vec::new(),
            fx_mats: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    #[cfg(test)]
    pub(crate) fn slot_entity(&self, area: Area) -> Option<Entity> {
        self.slots
            .get(&CardSlotKey::from_area(area))
            .map(|s| s.card_entity)
    }
}

fn spawn_overlay_rig(
    commands: &mut Commands,
    assets: &Table3dAssets,
    surface_mats: &mut Assets<CardSurfaceMaterial>,
    shadow_mats: &mut Assets<ShadowMaterial>,
    tex_cache: &CardTexCache,
    z: f32,
) -> OverlayCardRig {
    let surface_mat = surface_mats.add(CardSurfaceMaterial {
        state: Vec4::ZERO,
        fx: Vec4::ZERO,
        portrait_rect: Vec4::ZERO,
        face_texture: tex_cache.card_back.clone(),
        depth_texture: tex_cache.flat_depth.clone(),
    });
    let shadow_mat = shadow_mats.add(ShadowMaterial {
        params: Vec4::new(0.16, 0.44, 0.0, 0.0),
    });
    let shadow_entity = commands
        .spawn((
            RenderLayers::layer(1),
            Mesh3d(assets.shadow_mesh.clone()),
            MeshMaterial3d(shadow_mat.clone()),
            Transform::from_xyz(0.0, 0.0, z - 0.35),
            Visibility::Hidden,
        ))
        .id();
    let card_entity = commands
        .spawn((
            RenderLayers::layer(1),
            Mesh3d(assets.card_mesh.clone()),
            MeshMaterial3d(surface_mat.clone()),
            Transform::from_xyz(0.0, 0.0, z),
            Visibility::Hidden,
        ))
        .id();
    OverlayCardRig {
        card_entity,
        shadow_entity,
        surface_mat,
        shadow_mat,
        current: None,
        tilt: Vec2::ZERO,
        prev_pos: None,
        velocity: Vec2::ZERO,
    }
}

pub(crate) fn setup_table3d(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
) {
    let art = Art::load(&asset_server);
    let tex_cache = CardTexCache::load(&mut images);

    let card_mesh = meshes.add(Rectangle::new(CARD_WORLD_W, CARD_WORLD_H));
    let shadow_mesh = meshes.add(Rectangle::new(CARD_WORLD_W * 1.24, CARD_WORLD_H * 1.24));
    let quad_mesh = meshes.add(Rectangle::new(1.0, 1.0));

    // Main 3D camera aligned to the 1920×1080 design plane at z = 0 (also renders 2D HUD).
    commands.spawn((
        MainTableCamera,
        IsDefaultUiCamera,
        RenderLayers::layer(0),
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: fit_fov(Vec2::new(DESIGN_W, DESIGN_H)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Overlay 3D camera (order 1, preserves color buffer) for lifted 3D Drag Ghost & 3D Zoom Card
    // so they glide crisply ABOVE the 2D HUD chrome and dark zoom backdrop scrim.
    commands.spawn((
        OverlayTableCamera,
        RenderLayers::layer(1),
        Camera3d::default(),
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: fit_fov(Vec2::new(DESIGN_W, DESIGN_H)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // 3D Firmament sky backdrop quad behind the card plane (exact 1920×1080 design stage).
    let desk_scale = (CAM_Z - DESK_Z) / CAM_Z;
    let desk_mesh = meshes.add(Rectangle::new(
        (DESIGN_W / PX_PER_UNIT) * desk_scale,
        (DESIGN_H / PX_PER_UNIT) * desk_scale,
    ));
    let desk_mat = std_mats.add(StandardMaterial {
        base_color_texture: Some(art.sky.clone()),
        unlit: true,
        ..default()
    });
    commands.spawn((
        RenderLayers::layer(0),
        Mesh3d(desk_mesh),
        MeshMaterial3d(desk_mat),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    // Persistent letterboxed 1920×1080 2D HUD root (transparent background so 3D cards shine through).
    let hud_root = commands
        .spawn((
            CoreHudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: px(0.0),
                top: px(0.0),
                width: px(DESIGN_W),
                height: px(DESIGN_H),
                ..default()
            },
        ))
        .id();

    let assets = Table3dAssets {
        card_mesh,
        shadow_mesh,
        quad_mesh,
    };
    let drag_rig = spawn_overlay_rig(
        &mut commands,
        &assets,
        &mut surface_mats,
        &mut shadow_mats,
        &tex_cache,
        DRAG_GHOST_Z,
    );
    let zoom_rig = spawn_overlay_rig(
        &mut commands,
        &assets,
        &mut surface_mats,
        &mut shadow_mats,
        &tex_cache,
        ZOOM_CARD_Z,
    );

    commands.insert_resource(art);
    commands.insert_resource(tex_cache);
    commands.insert_resource(assets);
    commands.insert_resource(Table3dState {
        hud_root,
        slots: HashMap::new(),
        hovered_slot: None,
        drag_rig,
        zoom_rig,
        drag_spec: None,
        zoom_spec: None,
        connectors: Vec::new(),
        beams: Vec::new(),
        fx_entities: Vec::new(),
        fx_mats: Vec::new(),
    });
}

type TableCameraFilter = Or<(With<MainTableCamera>, With<OverlayTableCamera>)>;

/// Keeps `UiScale`, both `Camera3d` FOVs, and `CoreHudRoot` letterboxing pixel-aligned at
/// 1600×900, 1920×1080, and 16:10 Retina resolutions.
pub(crate) fn fit_table_stage(
    window: Single<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut cameras: Query<&mut Projection, TableCameraFilter>,
    mut hud_root: Single<&mut Node, With<CoreHudRoot>>,
) {
    let size = window.size();
    if size.min_element() < 1.0 {
        return;
    }
    let scale = fit_scale(size);
    if (ui_scale.0 - scale).abs() > 1e-4 {
        ui_scale.0 = scale;
    }
    let fov = fit_fov(size);
    for mut proj in &mut cameras {
        if let Projection::Perspective(lens) = &mut *proj
            && (lens.fov - fov).abs() > 1e-4
        {
            lens.fov = fov;
        }
    }
    let left = (size.x / scale - DESIGN_W) * 0.5;
    let top = (size.y / scale - DESIGN_H) * 0.5;
    hud_root.left = px(left);
    hud_root.top = px(top);
    hud_root.width = px(DESIGN_W);
    hud_root.height = px(DESIGN_H);
}

/// Reconciles persistent 3D card + shadow entities against `scene.cards`, plus updates
/// declarative `drag_ghost`, `zoom_card`, `board_connectors`, and `beams`.
/// Never despawns unchanged cards on hover or cursor movement!
#[allow(clippy::too_many_arguments)]
pub(crate) fn reconcile_table3d(
    commands: &mut Commands,
    scene: &Scene,
    assets: &Table3dAssets,
    tex_cache: &mut CardTexCache,
    images: &mut Assets<Image>,
    surface_mats: &mut Assets<CardSurfaceMaterial>,
    shadow_mats: &mut Assets<ShadowMaterial>,
    state: &mut Table3dState,
) {
    // 1. Reconcile persistent 3D card slots by stable `(x, y, w, h)` key.
    let mut active_keys: Vec<CardSlotKey> = Vec::with_capacity(scene.cards.len());
    for sc in &scene.cards {
        let key = CardSlotKey::from_area(sc.area);
        active_keys.push(key);
        let fx = scene.card_fx_for(sc.area);

        if let Some(slot) = state.slots.get_mut(&key) {
            slot.area = sc.area;
            slot.fx = fx;
            if slot.card != sc.card || slot.active != sc.active {
                let face = tex_cache.face_handle(sc.card, sc.active, images);
                let depth = tex_cache.depth_handle(sc.card.id, images);
                let rect = portrait_uv_rect(sc.card);
                slot.card = sc.card;
                slot.active = sc.active;
                slot.front_face = face.clone();
                slot.front_depth = depth.clone();
                slot.portrait_rect = rect;
                if !slot.showing_back
                    && let Some(mat) = surface_mats.get_mut(&slot.surface_mat)
                {
                    mat.face_texture = face;
                    mat.depth_texture = depth;
                    mat.portrait_rect = rect;
                }
            }
        } else {
            let face = tex_cache.face_handle(sc.card, sc.active, images);
            let depth = tex_cache.depth_handle(sc.card.id, images);
            let rect = portrait_uv_rect(sc.card);
            let surface_mat = surface_mats.add(CardSurfaceMaterial {
                state: Vec4::ZERO,
                fx: Vec4::new(
                    fx.hit_flash,
                    if sc.active { 1.0 } else { 0.0 },
                    fx.glow,
                    fx.dim,
                ),
                portrait_rect: rect,
                face_texture: face.clone(),
                depth_texture: depth.clone(),
            });
            // ShadowMaterial.params.y MUST be > 0.0 (0.0 silently hides shadows).
            let shadow_mat = shadow_mats.add(ShadowMaterial {
                params: Vec4::new(0.09, 0.58, 0.0, 0.0),
            });
            let pos = to_world_at(sc.area.center(), REST_Z);
            let scale_x = sc.area.2 / CARD_DESIGN_W;
            let scale_y = sc.area.3 / CARD_DESIGN_H;
            let shadow_entity = commands
                .spawn((
                    RenderLayers::layer(0),
                    Mesh3d(assets.shadow_mesh.clone()),
                    MeshMaterial3d(shadow_mat.clone()),
                    Transform::from_xyz(pos.x + 0.04, pos.y - 0.07, SHADOW_Z)
                        .with_scale(Vec3::new(scale_x, scale_y, 1.0)),
                ))
                .id();
            let card_entity = commands
                .spawn((
                    RenderLayers::layer(0),
                    Mesh3d(assets.card_mesh.clone()),
                    MeshMaterial3d(surface_mat.clone()),
                    Transform::from_xyz(pos.x, pos.y, REST_Z)
                        .with_scale(Vec3::new(scale_x, scale_y, 1.0)),
                ))
                .id();
            state.slots.insert(
                key,
                Card3dSlot {
                    area: sc.area,
                    card: sc.card,
                    active: sc.active,
                    card_entity,
                    shadow_entity,
                    surface_mat,
                    shadow_mat,
                    front_face: face,
                    front_depth: depth,
                    portrait_rect: rect,
                    showing_back: false,
                    on_overlay: false,
                    tilt: Vec2::ZERO,
                    hover: 0.0,
                    lift: 0.0,
                    fx,
                },
            );
        }
    }

    // Despawn only slots that are no longer present in `scene.cards`.
    state.slots.retain(|key, slot| {
        if active_keys.contains(key) {
            true
        } else {
            commands.entity(slot.card_entity).despawn();
            commands.entity(slot.shadow_entity).despawn();
            false
        }
    });

    state.hovered_slot = scene.hovered_card.map(CardSlotKey::from_area);

    // 2. Sync Drag Ghost rig texture
    state.drag_spec = scene.drag_ghost.clone();
    if let Some(ghost) = &scene.drag_ghost {
        if state.drag_rig.current != Some(ghost.card) {
            let face = tex_cache.face_handle(ghost.card, true, images);
            let depth = tex_cache.depth_handle(ghost.card.id, images);
            let rect = portrait_uv_rect(ghost.card);
            if let Some(mat) = surface_mats.get_mut(&state.drag_rig.surface_mat) {
                mat.face_texture = face;
                mat.depth_texture = depth;
                mat.portrait_rect = rect;
            }
            state.drag_rig.current = Some(ghost.card);
        }
    } else {
        state.drag_rig.prev_pos = None;
        state.drag_rig.velocity = Vec2::ZERO;
    }

    // 3. Sync Interactive 3D Zoom Card rig texture
    state.zoom_spec = scene.zoom_card.clone();
    if let Some(zoom) = &scene.zoom_card
        && state.zoom_rig.current != Some(zoom.card)
    {
        let face = tex_cache.face_handle(zoom.card, false, images);
        let depth = tex_cache.depth_handle(zoom.card.id, images);
        let rect = portrait_uv_rect(zoom.card);
        if let Some(mat) = surface_mats.get_mut(&state.zoom_rig.surface_mat) {
            mat.face_texture = face;
            mat.depth_texture = depth;
            mat.portrait_rect = rect;
        }
        state.zoom_rig.current = Some(zoom.card);
    }

    // 4. Store declarative connectors & beams for per-frame 3D animation
    state.connectors = scene.board_connectors.clone();
    state.beams = scene.beams.clone();
}

/// Per-frame 3D animation system:
/// - Smooth cursor X/Y 3D tilt, Z-lift, shadow separation, GPU 2.5D POM parallax & metallic sheen
/// - True single-sided 3D deal flips (`0° → +90°` swap `-90° → 0°`)
/// - Lifted 3D drag ghost with velocity-driven tilt & shadow
/// - Interactive 3D zoom card with full cursor tilt & depth parallax
/// - Animated 3D board chain connectors & typed 3D battle beams
#[allow(clippy::too_many_arguments)]
pub(crate) fn animate_table3d(
    mut commands: Commands,
    time: Res<Time>,
    window: Single<&Window>,
    motion: Res<Motion>,
    assets: Res<Table3dAssets>,
    tex_cache: Res<CardTexCache>,
    mut state: ResMut<Table3dState>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    notes: Query<(&motion::RisingNote, &mut UiTransform)>,
) {
    // Animate rising 2D HUD motion notes alongside 3D tabletop motion.
    let now = time.elapsed_secs();
    animate_notes(now, notes);

    let dt = time.delta_secs().clamp(0.001, 0.05);
    let lerp_k = 1.0 - (-dt * 15.0).exp();
    let cursor = window
        .cursor_position()
        .map(|p| crate::chains::app::design_point(window.size(), p));

    let hovered_key = state.hovered_slot;
    let suppress_table_hover = state.zoom_spec.is_some() || state.drag_spec.is_some();

    // 1. Animate all persistent 3D tabletop cards & shadows
    for (&key, slot) in &mut state.slots {
        let age = (now - motion.start).max(0.0);
        let beat = motion.beat_for(slot.area);
        let pose = beat.map_or_else(Default::default, |b| b.pose3d(age));
        let in_motion = beat.is_some_and(|b| age < b.duration());

        let is_hovered = !suppress_table_hover && !in_motion && hovered_key == Some(key);
        let want_overlay = in_motion && matches!(beat, Some(motion::Beat::Slide(_)));
        if slot.on_overlay != want_overlay {
            slot.on_overlay = want_overlay;
            let layer = RenderLayers::layer(usize::from(want_overlay));
            commands.entity(slot.card_entity).insert(layer.clone());
            commands.entity(slot.shadow_entity).insert(layer);
        }
        let target_hover = if is_hovered { 1.0 } else { 0.0 };
        let target_tilt = if is_hovered {
            if let Some(p) = cursor {
                let rel = (p - slot.area.center()) / (slot.area.size() * 0.5);
                Vec2::new(rel.x.clamp(-1.0, 1.0), rel.y.clamp(-1.0, 1.0))
            } else {
                // Crisp inspection angle when hovered via keyboard/walk pointer without OS cursor.
                Vec2::new(0.58, -0.36)
            }
        } else if in_motion {
            Vec2::new(
                (pose.rot_y / 0.45).clamp(-1.0, 1.0),
                (pose.rot_x / 0.35).clamp(-1.0, 1.0),
            )
        } else {
            Vec2::ZERO
        };

        let fx = slot.fx;
        let target_lift = (if is_hovered { HOVER_Z } else { 0.0 }) + pose.lift_z + fx.z_lift;

        // Smooth interpolation (snaps cleanly on initial walk frames too).
        slot.hover += (target_hover - slot.hover) * lerp_k;
        slot.tilt += (target_tilt - slot.tilt) * lerp_k;
        slot.lift += (target_lift - slot.lift) * lerp_k;

        // Micro-shake from `CardFx.shake`
        let shake_px = if fx.shake > 0.01 {
            Vec2::new(
                (now * 58.0 + slot.area.0).sin() * fx.shake,
                (now * 71.0 + slot.area.1).cos() * fx.shake * 0.65,
            )
        } else {
            Vec2::ZERO
        };

        let z = REST_Z + slot.lift;
        let design_center = slot.area.center() + pose.offset_px + fx.lunge + shake_px;
        let world_xy = to_world_at(design_center, z);

        // Perspective compensation keeps visual size exact while lifting toward camera!
        let persp = (CAM_Z - z) / CAM_Z;
        let fx_scale = if fx.scale > 0.01 { fx.scale } else { 1.0 };
        let hover_scale = 1.0 + slot.hover * 0.055;
        let vis_scale = pose.scale * hover_scale * fx_scale * persp;
        let base_sx = slot.area.2 / CARD_DESIGN_W;
        let base_sy = slot.area.3 / CARD_DESIGN_H;

        let yaw = pose.rot_y + slot.tilt.x * 0.28 * slot.hover;
        let pitch = pose.rot_x + slot.tilt.y * 0.21 * slot.hover - slot.hover * 0.045;
        let roll = pose.rot_z;
        let rot = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(pitch)
            * Quat::from_rotation_z(roll);

        if let Ok(mut tr) = transforms.get_mut(slot.card_entity) {
            tr.translation = Vec3::new(world_xy.x, world_xy.y, z);
            tr.rotation = rot;
            tr.scale = Vec3::new(base_sx * vis_scale, base_sy * vis_scale, 1.0);
        }

        // Dynamic lifted drop shadow underneath the card (`params.y > 0.0` ALWAYS).
        let shadow_xy = to_world_at(design_center, SHADOW_Z);
        let shadow_off = Vec2::new(0.045 + slot.lift * 0.13, -0.075 - slot.lift * 0.21);
        let flip_narrow = pose.rot_y.cos().abs().max(0.12);
        let shadow_grow = 1.0 + slot.lift * 0.08;
        if let Ok(mut str) = transforms.get_mut(slot.shadow_entity) {
            str.translation = Vec3::new(shadow_xy.x + shadow_off.x, shadow_xy.y + shadow_off.y, SHADOW_Z);
            str.rotation = Quat::from_rotation_z(roll);
            str.scale = Vec3::new(
                base_sx * shadow_grow * flip_narrow * pose.scale,
                base_sy * shadow_grow * pose.scale,
                1.0,
            );
        }
        if let Some(smat) = shadow_mats.get_mut(&slot.shadow_mat) {
            let softness = (0.09 + slot.lift * 0.09).clamp(0.06, 0.24);
            let opacity = (0.58 - slot.lift * 0.10).clamp(0.28, 0.68);
            smat.params = Vec4::new(softness, opacity, 0.0, 0.0);
        }

        // Update CardSurfaceMaterial (edge-on back/front swap for 3D deal flip + live POM tilt).
        if let Some(mat) = surface_mats.get_mut(&slot.surface_mat) {
            if slot.showing_back != pose.show_back {
                slot.showing_back = pose.show_back;
                if pose.show_back {
                    mat.face_texture = tex_cache.card_back.clone();
                    mat.depth_texture = tex_cache.flat_depth.clone();
                    mat.portrait_rect = Vec4::ZERO;
                } else {
                    mat.face_texture = slot.front_face.clone();
                    mat.depth_texture = slot.front_depth.clone();
                    mat.portrait_rect = slot.portrait_rect;
                }
            }
            mat.state = Vec4::new(slot.tilt.x, slot.tilt.y, slot.hover, 0.0);
            mat.fx = Vec4::new(
                (fx.hit_flash + pose.flash).clamp(0.0, 1.0),
                if slot.active { 1.0 } else { 0.0 },
                fx.glow,
                fx.dim,
            );
        }
    }

    // 2. Animate Lifted 3D Drag Ghost on Layer 1
    if let Some(ghost) = state.drag_spec.clone() {
        let rig = &mut state.drag_rig;
        let prev = rig.prev_pos.unwrap_or(ghost.pos);
        let delta = ghost.pos - prev;
        rig.prev_pos = Some(ghost.pos);
        // Smooth velocity in design px/frame so both real mouse drag and walk steps show tactile tilt.
        if delta.length_squared() > 0.25 {
            rig.velocity = rig.velocity.lerp(delta, 0.55);
        } else {
            rig.velocity *= 0.84;
        }
        // Subtle resting carry pitch + velocity-driven yaw/pitch tilt.
        let target_tilt = Vec2::new(
            (rig.velocity.x / 55.0).clamp(-1.0, 1.0)
                + if rig.velocity.length_squared() < 1.0 { 0.28 } else { 0.0 },
            (rig.velocity.y / 55.0).clamp(-1.0, 1.0) - 0.22,
        );
        rig.tilt = rig.tilt.lerp(target_tilt, 0.35);

        let pos = to_world_at(ghost.pos, DRAG_GHOST_Z);
        let persp = (CAM_Z - DRAG_GHOST_Z) / CAM_Z;
        let drag_scale = 1.04 * persp;
        let rot = Quat::from_rotation_y(rig.tilt.x * 0.32)
            * Quat::from_rotation_x(rig.tilt.y * 0.24)
            * Quat::from_rotation_z(-rig.tilt.x * 0.06);

        if let Ok(mut tr) = transforms.get_mut(rig.card_entity) {
            tr.translation = Vec3::new(pos.x, pos.y, DRAG_GHOST_Z);
            tr.rotation = rot;
            tr.scale = Vec3::splat(drag_scale);
        }
        let shadow_z = DRAG_GHOST_Z - 0.45;
        let spos = to_world_at(ghost.pos + Vec2::new(22.0, 34.0), shadow_z);
        if let Ok(mut str) = transforms.get_mut(rig.shadow_entity) {
            str.translation = Vec3::new(spos.x, spos.y, shadow_z);
            str.rotation = Quat::from_rotation_z(-rig.tilt.x * 0.05);
            str.scale = Vec3::splat(1.12 * (CAM_Z - shadow_z) / CAM_Z);
        }
        if let Some(smat) = shadow_mats.get_mut(&rig.shadow_mat) {
            smat.params = Vec4::new(0.19, 0.46, 0.0, 0.0);
        }
        if let Some(mat) = surface_mats.get_mut(&rig.surface_mat) {
            mat.state = Vec4::new(rig.tilt.x, rig.tilt.y, 1.0, 0.0);
            mat.fx = Vec4::new(0.0, 1.0, if ghost.valid { 0.65 } else { 0.0 }, 0.0);
        }
        for e in [rig.card_entity, rig.shadow_entity] {
            if let Ok(mut vis) = visibilities.get_mut(e) {
                *vis = Visibility::Visible;
            }
        }
    } else {
        for e in [state.drag_rig.card_entity, state.drag_rig.shadow_entity] {
            if let Ok(mut vis) = visibilities.get_mut(e) {
                *vis = Visibility::Hidden;
            }
        }
    }

    // 3. Animate Interactive 3D Zoom Card on Layer 1
    if let Some(zoom) = state.zoom_spec.clone() {
        let rig = &mut state.zoom_rig;
        let center = zoom.center.unwrap_or(Vec2::new(DESIGN_W * 0.5, 520.0));
        let scale = zoom.scale.unwrap_or(1.85);
        let half = Vec2::new(CARD_DESIGN_W, CARD_DESIGN_H) * (scale * 0.5);
        let target_tilt = if let Some(p) = cursor {
            let rel = (p - center) / half;
            Vec2::new(rel.x.clamp(-1.0, 1.0), rel.y.clamp(-1.0, 1.0))
        } else {
            Vec2::new(0.32, -0.22)
        };
        rig.tilt += (target_tilt - rig.tilt) * lerp_k;

        let pos = to_world_at(center, ZOOM_CARD_Z);
        let persp = (CAM_Z - ZOOM_CARD_Z) / CAM_Z;
        let rot = Quat::from_rotation_y(rig.tilt.x * 0.30)
            * Quat::from_rotation_x(rig.tilt.y * 0.22);

        if let Ok(mut tr) = transforms.get_mut(rig.card_entity) {
            tr.translation = Vec3::new(pos.x, pos.y, ZOOM_CARD_Z);
            tr.rotation = rot;
            tr.scale = Vec3::splat(scale * persp);
        }
        let shadow_z = ZOOM_CARD_Z - 0.55;
        let spos = to_world_at(center + Vec2::new(18.0, 32.0), shadow_z);
        if let Ok(mut str) = transforms.get_mut(rig.shadow_entity) {
            str.translation = Vec3::new(spos.x, spos.y, shadow_z);
            str.rotation = Quat::IDENTITY;
            str.scale = Vec3::splat(scale * 1.08 * (CAM_Z - shadow_z) / CAM_Z);
        }
        if let Some(smat) = shadow_mats.get_mut(&rig.shadow_mat) {
            smat.params = Vec4::new(0.20, 0.56, 0.0, 0.0);
        }
        if let Some(mat) = surface_mats.get_mut(&rig.surface_mat) {
            mat.state = Vec4::new(rig.tilt.x, rig.tilt.y, 1.0, 0.0);
            mat.fx = Vec4::new(0.0, 0.5, 0.0, 0.0);
        }
        for e in [rig.card_entity, rig.shadow_entity] {
            if let Ok(mut vis) = visibilities.get_mut(e) {
                *vis = Visibility::Visible;
            }
        }
    } else {
        for e in [state.zoom_rig.card_entity, state.zoom_rig.shadow_entity] {
            if let Ok(mut vis) = visibilities.get_mut(e) {
                *vis = Visibility::Hidden;
            }
        }
    }

    // 4. Rebuild transient 3D board connectors & directional battle beams
    for e in state.fx_entities.drain(..) {
        commands.entity(e).despawn();
    }
    for h in state.fx_mats.drain(..) {
        std_mats.remove(&h);
    }

    let motion_beams = motion.active_beams(now);
    let connectors = state.connectors.clone();
    let scene_beams = state.beams.clone();

    for conn in &connectors {
        spawn_connector_3d(
            &mut commands,
            &assets,
            &mut std_mats,
            &mut state,
            conn,
            now,
        );
    }
    for beam in scene_beams.iter().chain(motion_beams.iter()) {
        spawn_beam_3d(&mut commands, &assets, &mut std_mats, &mut state, beam);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_fx_quad(
    commands: &mut Commands,
    assets: &Table3dAssets,
    std_mats: &mut Assets<StandardMaterial>,
    state: &mut Table3dState,
    p0: Vec2,
    p1: Vec2,
    width_px: f32,
    z: f32,
    col: Color,
) {
    let dir = p1 - p0;
    let len = dir.length();
    if len < 1.0 {
        return;
    }
    let mid = (p0 + p1) * 0.5;
    let w_mid = to_world_at(mid, z);
    let persp = (CAM_Z - z) / CAM_Z;
    // Note: design Y points down while world Y points up → negate Y for angle.
    let angle = (-dir.y).atan2(dir.x);
    let mat = std_mats.add(StandardMaterial {
        base_color: col,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let e = commands
        .spawn((
            RenderLayers::layer(0),
            Mesh3d(assets.quad_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(w_mid.x, w_mid.y, z)
                .with_rotation(Quat::from_rotation_z(angle))
                .with_scale(Vec3::new(
                    (len / PX_PER_UNIT) * persp,
                    (width_px / PX_PER_UNIT) * persp,
                    1.0,
                )),
        ))
        .id();
    state.fx_entities.push(e);
    state.fx_mats.push(mat);
}

#[allow(clippy::too_many_arguments)]
fn spawn_fx_diamond(
    commands: &mut Commands,
    assets: &Table3dAssets,
    std_mats: &mut Assets<StandardMaterial>,
    state: &mut Table3dState,
    at: Vec2,
    size_px: f32,
    z: f32,
    col: Color,
) {
    let w_at = to_world_at(at, z);
    let persp = (CAM_Z - z) / CAM_Z;
    let mat = std_mats.add(StandardMaterial {
        base_color: col,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let e = commands
        .spawn((
            RenderLayers::layer(0),
            Mesh3d(assets.quad_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(w_at.x, w_at.y, z)
                .with_rotation(Quat::from_rotation_z(PI * 0.25))
                .with_scale(Vec3::splat((size_px / PX_PER_UNIT) * persp)),
        ))
        .id();
    state.fx_entities.push(e);
    state.fx_mats.push(mat);
}

fn quad_bezier(a: Vec2, ctrl: Vec2, b: Vec2, t: f32) -> Vec2 {
    let u = 1.0 - t;
    a * (u * u) + ctrl * (2.0 * u * t) + b * (t * t)
}

fn spawn_connector_3d(
    commands: &mut Commands,
    assets: &Table3dAssets,
    std_mats: &mut Assets<StandardMaterial>,
    state: &mut Table3dState,
    conn: &BoardConnector,
    now: f32,
) {
    let delta = conn.to - conn.from;
    let len = delta.length();
    if len < 4.0 {
        return;
    }
    let dir = delta / len;
    let perp = Vec2::new(-dir.y, dir.x);
    let lane_off = match conn.chain {
        2 => 10.0,
        3 => -10.0,
        _ => 0.0,
    };
    let a = conn.from + perp * lane_off;
    let b = conn.to + perp * lane_off;
    let arch = if conn.arched { 44.0 } else { 10.0 };
    let ctrl = (a + b) * 0.5 + perp * arch;

    let base_col = color(conn.color);
    let segments = if conn.arched { 10 } else { 6 };
    for i in 0..segments {
        let t0 = i as f32 / segments as f32;
        let t1 = (i + 1) as f32 / segments as f32;
        let p0 = quad_bezier(a, ctrl, b, t0);
        let p1 = quad_bezier(a, ctrl, b, t1);
        // Soft glow + crisp core
        spawn_fx_quad(
            commands,
            assets,
            std_mats,
            state,
            p0,
            p1,
            9.0,
            CONNECTOR_Z,
            base_col.with_alpha(0.24),
        );
        spawn_fx_quad(
            commands,
            assets,
            std_mats,
            state,
            p0,
            p1,
            3.5,
            CONNECTOR_Z + 0.01,
            base_col.with_alpha(0.88),
        );
    }

    // Directional chevron arrowhead near destination
    let tip = quad_bezier(a, ctrl, b, 0.88);
    let pre = quad_bezier(a, ctrl, b, 0.78);
    let head_dir = (tip - pre).normalize_or(dir);
    let head_perp = Vec2::new(-head_dir.y, head_dir.x);
    for side in [-1.0, 1.0] {
        let wing = tip - head_dir * 13.0 + head_perp * (side * 8.0);
        spawn_fx_quad(
            commands,
            assets,
            std_mats,
            state,
            wing,
            tip,
            3.6,
            CONNECTOR_Z + 0.02,
            base_col.with_alpha(0.95),
        );
    }

    // Animated travelling pulse bead along the connector
    if conn.pulse > 0.01 {
        let phase = (now * 1.15 + conn.chain as f32 * 0.27).fract();
        let p = quad_bezier(a, ctrl, b, phase);
        spawn_fx_diamond(
            commands,
            assets,
            std_mats,
            state,
            p,
            10.5 * conn.pulse.clamp(0.4, 1.2),
            CONNECTOR_Z + 0.03,
            base_col.with_alpha(0.96),
        );
    }
}

fn spawn_beam_3d(
    commands: &mut Commands,
    assets: &Table3dAssets,
    std_mats: &mut Assets<StandardMaterial>,
    state: &mut Table3dState,
    beam: &Beam,
) {
    let t = beam.progress.clamp(0.0, 1.0);
    if t <= 0.005 {
        return;
    }
    let delta = beam.to - beam.from;
    let len = delta.length();
    if len < 4.0 {
        return;
    }
    let arch_h = match beam.kind {
        BeamKind::Handoff => 26.0,
        BeamKind::Damage | BeamKind::BreakShield => 58.0,
        BeamKind::SettlementScore => 92.0,
        BeamKind::SettlementShield => 66.0,
        BeamKind::Curse => -42.0,
        BeamKind::Buff | BeamKind::Steal => 48.0,
    };
    let ctrl = (beam.from + beam.to) * 0.5 - Vec2::Y * arch_h;
    let rgb_hex = beam.color.unwrap_or_else(|| beam.kind.default_color());
    let base_col = color(rgb_hex);
    let fade = (1.0 - ((t - 0.78) / 0.22).clamp(0.0, 1.0)).max(0.15);
    let head = t.min(1.0);
    let tail = (t - 0.55).max(0.0);

    let steps = 10;
    let core_w = match beam.kind {
        BeamKind::Damage | BeamKind::SettlementScore => 7.0,
        BeamKind::SettlementShield | BeamKind::BreakShield => 6.0,
        _ => 4.6,
    };
    for i in 0..steps {
        let u0 = tail + (head - tail) * (i as f32 / steps as f32);
        let u1 = tail + (head - tail) * ((i + 1) as f32 / steps as f32);
        let frac = (i + 1) as f32 / steps as f32;
        let p0 = quad_bezier(beam.from, ctrl, beam.to, u0);
        let p1 = quad_bezier(beam.from, ctrl, beam.to, u1);
        spawn_fx_quad(
            commands,
            assets,
            std_mats,
            state,
            p0,
            p1,
            core_w * 2.5 * frac,
            BEAM_Z,
            base_col.with_alpha(0.28 * frac * fade),
        );
        spawn_fx_quad(
            commands,
            assets,
            std_mats,
            state,
            p0,
            p1,
            core_w * frac,
            BEAM_Z + 0.02,
            base_col.with_alpha(0.95 * frac * fade),
        );
    }

    // Glowing projectile head + arrowhead chevron
    let tip = quad_bezier(beam.from, ctrl, beam.to, head);
    let pre = quad_bezier(beam.from, ctrl, beam.to, (head - 0.08).max(0.0));
    let hdir = (tip - pre).normalize_or(delta / len);
    let hperp = Vec2::new(-hdir.y, hdir.x);
    for side in [-1.0, 1.0] {
        let wing = tip - hdir * 16.0 + hperp * (side * 10.0);
        spawn_fx_quad(
            commands,
            assets,
            std_mats,
            state,
            wing,
            tip,
            core_w * 0.85,
            BEAM_Z + 0.04,
            Color::srgba(1.0, 0.96, 0.86, 0.95 * fade),
        );
    }
    spawn_fx_diamond(
        commands,
        assets,
        std_mats,
        state,
        tip,
        core_w * 2.6,
        BEAM_Z + 0.05,
        Color::srgba(1.0, 0.96, 0.86, 0.95 * fade),
    );
}

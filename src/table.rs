use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

use crate::{
    card_ui::{CARD_TEX_H, CARD_TEX_W, CardFonts, spawn_card_face_texture},
    cards::starter_cards,
    materials::{
        CardFrameMaterial, CardSurfaceMaterial, DeskMaterial, PortraitMaterial, ShadowMaterial,
    },
};

/// Physical card dimensions in 3D world units (exact 5:7 ratio).
pub const CARD_W: f32 = 2.50;
pub const CARD_H: f32 = 3.50;

/// Z-plane layout with guaranteed clearance for maximum 3D tilt:
/// Card diagonal half-length is ~2.15; at 0.22 rad tilt, max corner dip is ~0.47.
/// Keeping the desk at -0.80 guarantees tilted edges never clip behind the backdrop.
const CAM_Z: f32 = 15.2;
const DESK_Z: f32 = -0.80;
const SHADOW_Z: f32 = -0.78;
const REST_Z: f32 = 0.0;
const HOVER_Z: f32 = 0.48;
const DRAG_Z: f32 = 1.15;

#[derive(Component)]
pub struct TableCamera;

#[derive(Component)]
pub struct FpsText;

#[derive(Component)]
pub struct CardEntity {
    pub index: usize,
    pub home_pos: Vec2,
    pub target_pos: Vec2,
    pub current_pos: Vec2,
    pub current_z: f32,
    pub rest_layer: f32,
    pub current_scale: f32,
    pub tilt: Vec2,
    pub energy: f32,
    pub smooth_velocity: Vec2,
    pub is_dual: bool,
    pub surface_mat: Handle<CardSurfaceMaterial>,
    pub portrait_mat: Handle<PortraitMaterial>,
    pub shadow_entity: Entity,
    pub shadow_mat: Handle<ShadowMaterial>,
}

#[derive(Resource, Default)]
pub struct TableInteraction {
    pub hovered: Option<Entity>,
    pub inspected: Option<Entity>,
    pub dragging: Option<DragState>,
    pub next_layer: u32,
}

pub struct DragState {
    pub entity: Entity,
    pub grab_offset: Vec2,
    pub start_cursor: Vec2,
    pub moved_far: bool,
}

pub fn setup_table(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut frame_mats: ResMut<Assets<CardFrameMaterial>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut portrait_mats: ResMut<Assets<PortraitMaterial>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
) {
    let fonts = CardFonts {
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
    };
    commands.insert_resource(fonts.clone());

    // Perspective 3D camera looking straight down onto the dark studio desk (XY plane, +Z toward viewer).
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 32.0_f32.to_radians(),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        TableCamera,
    ));

    // Matte dark charcoal-walnut desk surface (recessed behind REST_Z so tilted edges never clip)
    let desk_mesh = meshes.add(Rectangle::new(38.0, 26.0));
    let desk_mat = desk_mats.add(DeskMaterial { params: Vec4::ZERO });
    commands.spawn((
        Mesh3d(desk_mesh),
        MeshMaterial3d(desk_mat),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    // Shared card meshes
    let card_mesh = meshes.add(Rectangle::new(CARD_W, CARD_H));
    let shadow_mesh = meshes.add(Rectangle::new(CARD_W * 1.28, CARD_H * 1.22));

    // Recessed portrait quad sized slightly wider than the chamfered aperture (540x354 in 640x896)
    // so tilting never reveals a gap behind the beveled window cutout.
    let port_w = CARD_W * (556.0 / CARD_TEX_W as f32);
    let port_h = CARD_H * (372.0 / CARD_TEX_H as f32);
    let port_mesh = meshes.add(Rectangle::new(port_w, port_h));
    // Portrait center is y = 313 in top-down 896px space -> local +Y in world space
    let port_center_y = CARD_H * (0.5 - 313.0 / CARD_TEX_H as f32);

    let cards = starter_cards();
    let cols = 3;
    let spacing_x = 3.02;
    let spacing_y = 3.92;

    for (i, def) in cards.iter().enumerate() {
        let col = (i % cols) as f32 - 1.0;
        let row = (i / cols) as f32;
        let home = Vec2::new(col * spacing_x, (0.5 - row) * spacing_y + 0.06);

        let face_tex = spawn_card_face_texture(
            &mut commands,
            &mut images,
            &mut frame_mats,
            &fonts,
            def,
            -20 - (i as isize),
        );

        let surface_mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if def.is_combined() { 1.0 } else { 0.0 }),
            face_texture: face_tex,
        });

        let shader_handle: Handle<Shader> = asset_server.load(def.shader_path);
        let portrait_mat = portrait_mats.add(PortraitMaterial {
            params: Vec4::ZERO,
            shader: shader_handle,
        });

        let shadow_mat = shadow_mats.add(ShadowMaterial {
            params: Vec4::new(0.08, 0.58, 0.0, 0.0),
        });
        let shadow_entity = commands
            .spawn((
                Mesh3d(shadow_mesh.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_xyz(home.x + 0.05, home.y - 0.08, SHADOW_Z),
            ))
            .id();

        let rest_layer = (i as f32) * 0.003;
        commands
            .spawn((
                Mesh3d(card_mesh.clone()),
                MeshMaterial3d(surface_mat.clone()),
                Transform::from_xyz(home.x, home.y, REST_Z + rest_layer),
                CardEntity {
                    index: i,
                    home_pos: home,
                    target_pos: home,
                    current_pos: home,
                    current_z: REST_Z + rest_layer,
                    rest_layer,
                    current_scale: 1.0,
                    tilt: Vec2::ZERO,
                    energy: 0.0,
                    smooth_velocity: Vec2::ZERO,
                    is_dual: def.is_combined(),
                    surface_mat,
                    portrait_mat: portrait_mat.clone(),
                    shadow_entity,
                    shadow_mat,
                },
            ))
            .with_children(|card| {
                // Live WGSL shader recessed 0.02 units behind the beveled aperture for real 3D parallax!
                card.spawn((
                    Mesh3d(port_mesh.clone()),
                    MeshMaterial3d(portrait_mat),
                    Transform::from_xyz(0.0, port_center_y, -0.022),
                ));
            });
    }

    // Subtle FPS & frame-time counter (top-left)
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(16.0),
            ..default()
        },
        children![(
            Text::new("-- FPS"),
            TextFont {
                font: fonts.serif_bold.clone(),
                font_size: 15.0,
                ..default()
            },
            TextColor(Color::srgba(0.86, 0.81, 0.72, 0.72)),
            FpsText,
        )],
    ));

    // Minimal, unobtrusive bottom hint bar (rendered on main window camera)
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            Text::new("Hover to tilt   ·   Drag to move   ·   Click or 1–6 to inspect   ·   R to tidy   ·   Edit assets/shaders/portraits/*.wgsl live"),
            TextFont {
                font: fonts.serif_regular.clone(),
                font_size: 14.0,
                ..default()
            },
            TextColor(Color::srgba(0.82, 0.77, 0.68, 0.48)),
        )],
    ));
}

fn cursor_on_plane_z(
    camera: &Camera,
    cam_gt: &GlobalTransform,
    window: &Window,
    plane_z: f32,
) -> Option<Vec2> {
    let cursor = window.cursor_position()?;
    let ray = camera.viewport_to_world(cam_gt, cursor).ok()?;
    if ray.direction.z.abs() < 1e-5 {
        return None;
    }
    let t = (plane_z - ray.origin.z) / ray.direction.z;
    if t <= 0.0 {
        return None;
    }
    let hit = ray.origin + *ray.direction * t;
    Some(hit.truncate())
}

pub fn handle_table_input(
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<TableInteraction>,
    mut cards: Query<(Entity, &mut CardEntity)>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((camera, cam_gt)) = cam_q.single() else {
        return;
    };

    // Keyboard shortcuts: Esc closes inspect, R resets positions, 1..6 inspect specific card
    if keys.just_pressed(KeyCode::Escape) {
        state.inspected = None;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        state.inspected = None;
        state.dragging = None;
        for (_, mut card) in &mut cards {
            card.target_pos = card.home_pos;
        }
    }
    let num_keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ];
    for (idx, key) in num_keys.iter().enumerate() {
        if keys.just_pressed(*key) {
            for (entity, card) in &cards {
                if card.index == idx {
                    state.inspected = if state.inspected == Some(entity) {
                        None
                    } else {
                        Some(entity)
                    };
                    break;
                }
            }
        }
    }

    // Hit-test topmost card under cursor (intersect each card at its actual Z plane)
    let mut hit_entity: Option<(Entity, f32, Vec2)> = None;
    for (entity, card) in &cards {
        let Some(pt) = cursor_on_plane_z(camera, cam_gt, window, card.current_z) else {
            continue;
        };
        let half = Vec2::new(CARD_W * 0.5, CARD_H * 0.5) * card.current_scale;
        let delta = (pt - card.current_pos).abs();
        if delta.x <= half.x && delta.y <= half.y {
            if hit_entity.is_none_or(|(_, best_z, _)| card.current_z > best_z) {
                hit_entity = Some((entity, card.current_z, pt));
            }
        }
    }
    state.hovered = hit_entity.map(|(e, _, _)| e);

    // Mouse press: start potential drag or close inspect on empty desk
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(inspected) = state.inspected {
            if state.hovered != Some(inspected) {
                state.inspected = None;
                return;
            }
        }
        if let Some((entity, _, hit_pt)) = hit_entity {
            if state.inspected == Some(entity) {
                // Clicking the inspected card again returns it to the desk
                state.inspected = None;
            } else if let Ok((_, mut card)) = cards.get_mut(entity) {
                state.next_layer += 1;
                card.rest_layer = (state.next_layer as f32) * 0.003;
                state.dragging = Some(DragState {
                    entity,
                    grab_offset: card.current_pos - hit_pt,
                    start_cursor: hit_pt,
                    moved_far: false,
                });
            }
        }
    }

    // Active drag update: project cursor onto the card's actual current Z plane
    // so the grabbed point stays pixel-locked under the cursor at every Z height.
    if let Some(ref mut drag) = state.dragging {
        if let Ok((_, mut card)) = cards.get_mut(drag.entity) {
            if let Some(drag_pt) = cursor_on_plane_z(camera, cam_gt, window, card.current_z) {
                if (drag_pt - drag.start_cursor).length() > 0.08 {
                    drag.moved_far = true;
                }
                if drag.moved_far {
                    card.target_pos = drag_pt + drag.grab_offset;
                }
            }
        }
        if mouse.just_released(MouseButton::Left) {
            let finished = state.dragging.take().unwrap();
            if !finished.moved_far {
                // Short click -> inspect zoom!
                state.inspected = Some(finished.entity);
            }
        }
    }
}

pub fn animate_cards(
    time: Res<Time>,
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    state: Res<TableInteraction>,
    mut cards: Query<(Entity, &mut CardEntity, &mut Transform)>,
    mut shadows: Query<&mut Transform, Without<CardEntity>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut portrait_mats: ResMut<Assets<PortraitMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
) {
    let dt = time.delta_secs().clamp(0.0005, 0.05);
    let elapsed = time.elapsed_secs();
    let pos_smooth = 1.0 - (-24.0 * dt).exp();
    let z_smooth = 1.0 - (-26.0 * dt).exp();
    let tilt_smooth = 1.0 - (-20.0 * dt).exp();
    let vel_smooth = 1.0 - (-18.0 * dt).exp();

    let cursor_ray = windows.single().ok().and_then(|w| {
        let (cam, gt) = cam_q.single().ok()?;
        Some((w, cam, gt))
    });

    for (entity, mut card, mut tf) in &mut cards {
        let is_inspected = state.inspected == Some(entity);
        let is_dragged = state
            .dragging
            .as_ref()
            .is_some_and(|d| d.entity == entity && d.moved_far);
        let is_hovered = state.hovered == Some(entity);

        let goal_pos = if is_inspected {
            Vec2::ZERO
        } else {
            card.target_pos
        };
        let goal_z = if is_inspected {
            5.6
        } else if is_dragged {
            DRAG_Z
        } else if is_hovered {
            HOVER_Z
        } else {
            REST_Z + card.rest_layer
        };
        let goal_scale = if is_inspected {
            1.15
        } else if is_dragged {
            1.05
        } else if is_hovered {
            1.03
        } else {
            1.0
        };

        let prev_pos = card.current_pos;
        if is_dragged {
            // Instant 1:1 tracking while dragging for zero rubber-band lag
            card.current_pos = goal_pos;
        } else {
            card.current_pos = card.current_pos.lerp(goal_pos, pos_smooth);
        }
        let raw_vel = (card.current_pos - prev_pos) / dt;
        card.smooth_velocity = card.smooth_velocity.lerp(raw_vel, vel_smooth);
        card.current_z += (goal_z - card.current_z) * z_smooth;
        card.current_scale += (goal_scale - card.current_scale) * z_smooth;

        // Compute normalized tilt (-1..1) from cursor position on card or drag inertia
        let mut goal_tilt = Vec2::ZERO;
        if is_dragged {
            goal_tilt = Vec2::new(
                (card.smooth_velocity.x * 0.032).clamp(-0.85, 0.85),
                (card.smooth_velocity.y * 0.032).clamp(-0.85, 0.85),
            );
        } else if is_hovered || is_inspected {
            if let Some((w, cam, gt)) = cursor_ray {
                if let Some(pt) = cursor_on_plane_z(cam, gt, w, card.current_z) {
                    let half = Vec2::new(CARD_W * 0.5, CARD_H * 0.5) * card.current_scale;
                    let rel = (pt - card.current_pos) / half;
                    if rel.x.abs() <= 1.35 && rel.y.abs() <= 1.35 {
                        goal_tilt = Vec2::new(rel.x.clamp(-1.0, 1.0), rel.y.clamp(-1.0, 1.0));
                    }
                }
            }
        }
        card.tilt = card.tilt.lerp(goal_tilt, tilt_smooth);

        let goal_energy = if is_inspected || is_dragged {
            1.0
        } else if is_hovered {
            0.80
        } else {
            0.0
        };
        card.energy += (goal_energy - card.energy) * (1.0 - (-12.0 * dt).exp());

        // True 3D perspective tilt + gentle idle breathing micro-float on inspected card
        let max_angle = if is_inspected { 0.24 } else { 0.21 };
        let yaw = card.tilt.x * max_angle;
        let pitch = -card.tilt.y * max_angle;
        let idle_z_lift = if is_inspected {
            (elapsed * 1.4).sin() * 0.03
        } else {
            0.0
        };

        tf.translation = Vec3::new(
            card.current_pos.x,
            card.current_pos.y,
            card.current_z + idle_z_lift,
        );
        tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
        tf.scale = Vec3::splat(card.current_scale);

        // Update surface sheen uniforms
        if let Some(mat) = surface_mats.get_mut(&card.surface_mat) {
            mat.state = Vec4::new(
                card.tilt.x,
                card.tilt.y,
                card.energy,
                if card.is_dual { 1.0 } else { 0.0 },
            );
        }

        // Update live WGSL portrait shader uniforms
        if let Some(pmat) = portrait_mats.get_mut(&card.portrait_mat) {
            pmat.params = Vec4::new(elapsed, card.energy, card.tilt.x, card.tilt.y);
        }

        // Project shadow accurately onto SHADOW_Z along the camera ray so it stays grounded
        // right beneath the card even near desk corners.
        let lift = (card.current_z - REST_Z).max(0.0);
        let proj = (CAM_Z - SHADOW_Z) / (CAM_Z - card.current_z).max(1.0);
        if let Ok(mut stf) = shadows.get_mut(card.shadow_entity) {
            let offset_scale = 1.0 + lift * 0.55;
            let s_xy = card.current_pos * proj + Vec2::new(0.05, -0.08) * offset_scale;
            stf.translation = Vec3::new(s_xy.x, s_xy.y, SHADOW_Z + (card.index as f32) * 0.0005);
            stf.scale = Vec3::splat(card.current_scale * proj * (1.0 + lift * 0.04));
        }
        if let Some(smat) = shadow_mats.get_mut(&card.shadow_mat) {
            let softness = (0.07 + lift * 0.035).min(0.24);
            let opacity = (0.62 - lift * 0.07).clamp(0.18, 0.62);
            smat.params = Vec4::new(softness, opacity, 0.0, 0.0);
        }
    }
}

pub fn update_fps_text(
    diagnostics: Res<DiagnosticsStore>,
    mut q: Query<&mut Text, With<FpsText>>,
) {
    let Ok(mut text) = q.single_mut() else {
        return;
    };
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed());
    let ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed());
    if let (Some(fps), Some(ms)) = (fps, ms) {
        text.0 = format!("{fps:.0} FPS · {ms:.1} ms");
    }
}

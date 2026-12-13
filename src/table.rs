//! Shared 3D tabletop infrastructure extracted from the legacy board module:
//! card dimensions, depth layers, shared meshes, camera marker, and ray-plane picking.

use bevy::prelude::*;

use crate::layout::{LANE_W, PX_PER_UNIT};

/// Blackletter card aspect ratio (`240:298` = `1:1.2417`, matching `640×796` Wave 2 faces).
pub const CARD_ASPECT_W: f32 = 240.0;
pub const CARD_ASPECT_H: f32 = 298.0;

/// Card size in world units: Blackletter 240:298 aspect ratio.
pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * CARD_ASPECT_H / CARD_ASPECT_W;

/// Depths: the desk sits well behind the rest plane so tilted cards never clip into it.
pub(crate) const DESK_Z: f32 = -0.80;
pub(crate) const SOCKET_Z: f32 = -0.792;
pub(crate) const SHADOW_Z: f32 = -0.784;
pub(crate) const REST_Z: f32 = 0.0;
pub(crate) const INSPECT_Z: f32 = 5.0;
pub(crate) const INSPECT_SCALE: f32 = 1.9;

#[derive(Component)]
pub struct TableCamera;

/// Marker component for the grid tabletop HUD root (toggled when Portrait Forge opens).
#[derive(Component)]
pub struct GridStage;

/// Shared meshes needed to put a 3D card and its dynamic drop shadow on the table.
#[derive(Resource, Clone)]
pub struct CardMeshes {
    pub card: Handle<Mesh>,
    pub shadow: Handle<Mesh>,
}

/// Projects the primary window cursor onto a world plane at `z = plane_z`.
pub(crate) fn cursor_on_plane_z(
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
    Some((ray.origin + *ray.direction * t).truncate())
}

//! Portrait Forge preview geometry and cursor picking.

use bevy::prelude::*;

use crate::layout::{CARD_WIDTH_PX, PX_PER_UNIT};

/// Blackletter card aspect ratio (`240:298` = `1:1.2417`, matching `640×796` Wave 2 faces).
pub const CARD_ASPECT_W: f32 = 240.0;
pub const CARD_ASPECT_H: f32 = 298.0;

/// Card size in world units: Blackletter 240:298 aspect ratio.
pub const CARD_W: f32 = CARD_WIDTH_PX / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * CARD_ASPECT_H / CARD_ASPECT_W;

pub(crate) const SHADOW_Z: f32 = -0.784;
pub(crate) const REST_Z: f32 = 0.0;
pub(crate) const INSPECT_Z: f32 = 5.0;
pub(crate) const INSPECT_SCALE: f32 = 1.9;

#[derive(Component)]
pub struct TableCamera;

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

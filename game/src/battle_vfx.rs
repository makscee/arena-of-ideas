//! Pooled GPU-shaded Bevy 2D curved ribbons (`curve.wgsl`) for faithful 2024
//! Magic Missile, status application, and strike damage trails.
use crate::{
    field::{Field, Lineup},
    lab::Lab,
    playback::{Duel, StrikeTuning},
    sandbox::Sandbox,
};
use arena::{
    director::srgb_to_linear,
    timeline::{ActiveCurve, CurveStyle},
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

const CURVE_SHADER: Handle<Shader> =
    bevy::asset::uuid_handle!("9f5c24a8-19e7-4b64-a311-50e1c67b2024");

const MAX_CURVES: usize = 48;
const SEGMENTS: usize = 32;

pub struct BattleVfxPlugin;

impl Plugin for BattleVfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<BattleCurveMaterial>::default())
            .add_systems(Startup, setup_curve_pool)
            .add_systems(Update, sync_curves);
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct BattleCurveMaterial {
    #[uniform(0)]
    pub color: Vec4,
    #[uniform(1)]
    pub params: Vec4, // x=aa, y=alpha, z=tail_soft, w=head_soft
}

impl Material2d for BattleCurveMaterial {
    fn fragment_shader() -> ShaderRef {
        CURVE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component)]
struct CurveSlot {
    index: usize,
    core: bool,
}

fn empty_ribbon_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0_f32; 2]; 3]);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
    mesh
}

fn setup_curve_pool(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BattleCurveMaterial>>,
) {
    shaders
        .insert(
            CURVE_SHADER.id(),
            Shader::from_wgsl(include_str!("curve.wgsl"), "curve.wgsl"),
        )
        .unwrap();

    for index in 0..MAX_CURVES {
        for (core, z) in [(false, 4.0 + index as f32 * 0.02), (true, 4.5 + index as f32 * 0.02)] {
            let mesh = meshes.add(empty_ribbon_mesh());
            let mat = materials.add(BattleCurveMaterial {
                color: Vec4::ONE,
                params: Vec4::new(0.5, 0.0, 0.06, 0.04),
            });
            commands.spawn((
                CurveSlot { index, core },
                Mesh2d(mesh),
                MeshMaterial2d(mat),
                Transform::from_xyz(0.0, 0.0, z),
                Visibility::Hidden,
            ));
        }
    }
}

/// Build the 2024 cubic Bezier ribbon mesh (`[[0, (0, arch), delta+(0, arch), delta]]`)
/// directly in Bevy Y-up world coordinates so the GPU fragment shader handles smoothstep AA.
#[allow(clippy::too_many_arguments)]
fn write_ribbon_mesh(
    mesh: &mut Mesh,
    from: Vec2,
    to: Vec2,
    radius: f32,
    arch: f32,
    tail_u: f32,
    head_u: f32,
    width: f32,
    is_handoff: bool,
) -> bool {
    let span = head_u - tail_u;
    if width <= 0.001 || span <= 0.002 {
        return false;
    }
    let delta = to - from;
    if delta.length_squared() < 1.0 {
        return false;
    }
    let fallback_dir = delta.normalize_or(Vec2::X);
    // Horizontal (desktop) beams arch upward (+Y); steep vertical/diagonal (stacked phone)
    // beams bow perpendicular to the shot line so twin multi-effect arcs separate cleanly.
    let verticality = (delta.y.abs() / delta.length().max(1.0)).clamp(0.0, 1.0);
    let perp = {
        let n = Vec2::new(-fallback_dir.y, fallback_dir.x);
        // Keep a consistent bow direction (prefer upward/outward) so parallel lanes stay ordered.
        if n.x < 0.0 { -n } else { n }
    };
    let bow_dir = Vec2::Y.lerp(perp, ((verticality - 0.35) / 0.45).clamp(0.0, 1.0)).normalize_or(Vec2::Y);
    let lift = bow_dir * (arch * radius);

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity((SEGMENTS + 1) * 2);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity((SEGMENTS + 1) * 2);
    let mut indices: Vec<u32> = Vec::with_capacity(SEGMENTS * 6);

    for i in 0..=SEGMENTS {
        let k = i as f32 / SEGMENTS as f32;
        let u = tail_u + k * span;
        let p = from + delta * (u * u * (3.0 - 2.0 * u)) + lift * (3.0 * u * (1.0 - u));
        let tangent = delta * (6.0 * u * (1.0 - u)) + lift * (3.0 - 6.0 * u);
        let dir = if tangent.length_squared() > 1e-4 {
            tangent.normalize()
        } else {
            fallback_dir
        };
        let normal = Vec2::new(-dir.y, dir.x);
        // 2024 dilation taper for missiles/statuses; directional spearhead flare for causal handoffs.
        let taper = if is_handoff {
            let body = 0.25 + 0.65 * k.powf(0.75);
            let flare = if k > 0.78 {
                let f = ((k - 0.78) / 0.22).clamp(0.0, 1.0);
                // Crisp directional chevron diamond near the leading tip.
                if f < 0.45 {
                    1.0 + 0.75 * (f / 0.45)
                } else {
                    1.75 * (1.0 - (f - 0.45) / 0.55).max(0.12)
                }
            } else {
                1.0
            };
            body * flare
        } else {
            k.powf(0.85)
        };
        let half_w = 0.05 * radius * width * taper;
        let p_lo = p - normal * half_w;
        let p_hi = p + normal * half_w;
        positions.push([p_lo.x, p_lo.y, 0.0]);
        positions.push([p_hi.x, p_hi.y, 0.0]);
        uvs.push([k, -1.0]);
        uvs.push([k, 1.0]);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            indices.extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        }
    }

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    true
}

fn screen_to_world(p: Vec2, window_size: Vec2) -> Vec2 {
    Vec2::new(p.x - window_size.x * 0.5, window_size.y * 0.5 - p.y)
}

#[allow(clippy::too_many_arguments)]
fn sync_curves(
    lab: Res<Lab>,
    duel: Res<Duel>,
    tuning: Res<StrikeTuning>,
    lineup: Res<Lineup>,
    sandbox: Res<Sandbox>,
    window: Single<&Window>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BattleCurveMaterial>>,
    mut query: Query<(
        &CurveSlot,
        &Mesh2d,
        &MeshMaterial2d<BattleCurveMaterial>,
        &mut Visibility,
    )>,
) {
    if lab.open {
        for (_, _, _, mut vis) in &mut query {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    let size = window.size();
    let stage = Field::stage_size(size, tuning.open || sandbox.edit);
    let display = Lineup(duel.display_counts(lineup.0, &tuning));
    let field = Field::new(stage, &display).with_zoom(duel.camera_zoom(&tuning));
    let active: Vec<ActiveCurve> = duel.active_curves(&tuning);

    if active.is_empty() {
        for (_, _, _, mut vis) in &mut query {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    for (slot, mesh_handle, mat_handle, mut vis) in &mut query {
        let Some(curve) = active.get(slot.index) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (width, alpha, aa, rgb) = if slot.core {
            (
                curve.core_width,
                curve.core_alpha,
                curve.core_aa,
                [1.0_f32, 1.0, 1.0],
            )
        } else {
            (
                curve.width,
                curve.alpha,
                curve.aa,
                srgb_to_linear(curve.color),
            )
        };
        if width <= 0.01 || alpha <= 0.01 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let from_screen = field.slot_anchor(curve.from, &duel, &tuning);
        let to_screen = field.slot_anchor(curve.to, &duel, &tuning);
        let from = screen_to_world(from_screen, size);
        let to = screen_to_world(to_screen, size);

        // On stacked phone layouts, reduce arch slightly while keeping multi-effect fan-out readable.
        let arch = if field.is_stacked() {
            curve.arch * 0.65
        } else {
            curve.arch
        };

        let Some(mesh) = meshes.get_mut(&mesh_handle.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if !write_ribbon_mesh(
            mesh,
            from,
            to,
            field.radius(),
            arch,
            curve.tail_u,
            curve.head_u,
            width,
            curve.style == CurveStyle::ChainHandoff,
        ) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }

        if let Some(mat) = materials.get_mut(&mat_handle.0) {
            mat.color = Vec4::new(rgb[0], rgb[1], rgb[2], 1.0);
            mat.params = Vec4::new(aa, alpha, 0.08, 0.05);
        }
        vis.set_if_neq(Visibility::Visible);
    }
}

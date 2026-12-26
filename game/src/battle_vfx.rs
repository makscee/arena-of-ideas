//! Pooled GPU-shaded Bevy 2D curved ribbons (`curve.wgsl`) for faithful 2024
//! Magic Missile, status application, and strike damage trails.
use crate::{
    field::{Field, Lineup},
    lab::Lab,
    playback::{Duel, StrikeTuning},
    sandbox::Sandbox,
};
use arena::battle_curves::{BattleCurveMaterial, CurveSlot, setup_curve_pool, sync_ribbons};
use bevy::{prelude::*, sprite_render::Material2dPlugin};

pub struct BattleVfxPlugin;

impl Plugin for BattleVfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<BattleCurveMaterial>::default())
            .add_systems(Startup, setup_curve_pool)
            .add_systems(Update, sync_curves);
    }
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
    let active = duel.active_curves(&tuning);

    sync_ribbons(
        size,
        &field,
        &active,
        |slot| field.slot_anchor(slot, &duel, &tuning),
        &mut meshes,
        &mut materials,
        &mut query,
    );
}

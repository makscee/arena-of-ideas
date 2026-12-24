mod audio;
mod battle_vfx;
mod chains_battle_hud;
mod chains_ui;
mod expression;
mod field;
mod keyboard;
mod lab;
mod online;
mod playback;
mod run_ui;
mod sandbox;
mod tag;
mod unit_visual;

use arena::{
    director::srgb_to_linear,
    duel,
    tier_one::Slot,
};
use audio::AudioEngine;
use bevy::{
    camera::visibility::RenderLayers,
    mesh::MeshVertexBufferLayoutRef,
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPlugin},
};
use bevy_egui::{
    EguiContext, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext,
};
use field::{Body, CAPACITY, Field, Lineup, MAX_RENDER_SLOTS};
use lab::Lab;
use playback::{Duel, StrikeTuning};
use sandbox::Sandbox;
use std::collections::BTreeSet;
use unit_visual::rarity_linear;

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("bf8b197e-55e2-4893-9eb3-cc80b7253db6");

fn gallery_shader_handle(index: u16) -> Handle<Shader> {
    Handle::Uuid(
        bevy::asset::uuid::Uuid::from_u128(
            0x4152_454E_415F_4845_524F_0000_0000_0000 | (index as u128),
        ),
        std::marker::PhantomData,
    )
}

fn main() {
    let mut app = App::new();
    let (duel, lineup) = sandbox::opening_battle();
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(duel)
        .init_resource::<Sandbox>()
        .init_resource::<run_ui::Session>()
        .init_resource::<chains_ui::ChainsSession>()
        .init_resource::<StrikeTuning>()
        .init_resource::<AudioEngine>()
        .init_resource::<Lab>()
        .init_resource::<BattleVisualLayers>()
        .insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .insert_resource(lineup)
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arena of Ideas".into(),
                    resolution: (1280, 760).into(),
                    canvas: Some("#arena".into()),
                    fit_canvas_to_parent: true,
                    ..default()
                }),
                ..default()
            }),
            Material2dPlugin::<Spirit>::default(),
            Material2dPlugin::<GalleryMaterial>::default(),
            battle_vfx::BattleVfxPlugin,
            EguiPlugin {
                bindless_mode_array_size: None,
                ..default()
            },
        ));

    keyboard::install(&mut app);
    app.add_systems(Startup, setup)
        .add_systems(
            EguiPrimaryContextPass,
            (lab::editor, field::overlay, sync_gallery).chain(),
        )
        .add_systems(Update, (input, draw, sync_shader).chain());

    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Update, hot_reload_battle_config);

    #[cfg(target_arch = "wasm32")]
    app.add_systems(Update, web_inspect::sync_web_inspect.before(input));

    app.run();
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct SpiritKey(Option<u16>);

impl From<&Spirit> for SpiritKey {
    fn from(material: &Spirit) -> Self {
        Self(material.hero)
    }
}

// Separate from gallery pipelines, which have different uniforms.
fn battle_shader_handle(index: u16) -> Handle<Shader> {
    gallery_shader_handle(0x8000 | index)
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(SpiritKey)]
struct Spirit {
    hero: Option<u16>,
    #[uniform(0)]
    tint_and_facing: Vec4,
    #[uniform(2)]
    focus: Vec4,
    #[uniform(3)]
    strike: Vec4,
    #[uniform(4)]
    frame_color: Vec4,
    #[uniform(5)]
    status_a: Vec4,
    #[uniform(6)]
    status_b: Vec4,
    #[uniform(7)]
    accent: Vec4,
    #[uniform(1)]
    knobs: [Vec4; expression::SLOTS / 4],
}

impl Material2d for Spirit {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(idx) = key.bind_group_data.0
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader = battle_shader_handle(idx);
            fragment.shader_defs.push("BATTLE_HERO".into());
        }
        Ok(())
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct GalleryKey(u16);

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(GalleryKey)]
struct GalleryMaterial {
    #[uniform(0)]
    tint_and_facing: Vec4,
    #[uniform(1)]
    focus: Vec4,
    #[uniform(2)]
    frame_color: Vec4,
    #[uniform(3)]
    clip_rect: Vec4,
    #[uniform(4)]
    occlude_rect: Vec4,
    hero_index: u16,
}

impl From<&GalleryMaterial> for GalleryKey {
    fn from(material: &GalleryMaterial) -> Self {
        GalleryKey(material.hero_index)
    }
}

impl Material2d for GalleryMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Default
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader = gallery_shader_handle(key.bind_group_data.0);
        }
        Ok(())
    }
}

#[derive(Component, Clone, Copy)]
struct GalleryTile(usize);

#[derive(Component, Clone, Copy)]
struct FusionLayer(usize);

#[derive(Resource)]
struct BattleQuad(Handle<Mesh>);

#[derive(Resource, Default)]
struct BattleVisualLayers(usize);

const INITIAL_FUSION_LAYERS: usize = 80;

#[derive(Component)]
struct MainCamera;

fn ensure_battle_shader(shaders: &mut Assets<Shader>, visual_name: &str) -> Option<u16> {
    let idx = run_ui::visual_index_opt(visual_name)? as u16;
    let handle = battle_shader_handle(idx);
    if !shaders.contains(handle.id()) {
        let form = lab::compile_hero_form(run_ui::visual(idx as usize), None)
            .expect("validated hero expression");
        let source = include_str!("spirit.wgsl").replace("// LAB_FUNCTIONS", &form);
        shaders
            .insert(
                handle.id(),
                Shader::from_wgsl(source, format!("battle_{visual_name}.wgsl")),
            )
            .unwrap();
    }
    Some(idx)
}

fn hero_battle_visuals(
    shaders: &mut Assets<Shader>,
    hero: &arena::fusion::FusedUnit,
) -> Vec<u16> {
    hero.bases
        .iter()
        .filter_map(|name| ensure_battle_shader(shaders, name))
        .collect()
}

impl Body {
    /// Map this art-pool entity (`self.rank`) to its stable lineup slot:
    /// - `rank < CAPACITY`: starting unit slot matching `unit.art == rank`
    /// - `rank >= CAPACITY`: combat-summoned slot `lineup[side] + (rank - CAPACITY)`
    fn lineup_slot(
        self,
        duel: &Duel,
        lineup: &Lineup,
        tuning: &StrikeTuning,
        lab: bool,
    ) -> Option<usize> {
        if lab {
            return (self.rank == 0).then_some(0);
        }
        if self.rank < CAPACITY {
            duel.teams[self.side][..lineup.0[self.side]]
                .iter()
                .position(|unit| unit.art == self.rank)
        } else {
            let slot_idx = lineup.0[self.side] + (self.rank - CAPACITY);
            let total = duel.slot_count(self.side, lineup.0[self.side], tuning);
            (slot_idx < total).then_some(slot_idx)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_shader(
    mut commands: Commands,
    lab: Res<Lab>,
    duel: Res<Duel>,
    tuning: Res<StrikeTuning>,
    lineup: Res<Lineup>,
    quad: Res<BattleQuad>,
    mut layer_count: ResMut<BattleVisualLayers>,
    mut reserves: Local<String>,
    mut last: Local<Option<expression::Program>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
    bodies: Query<(&Body, &Transform, &Visibility, &MeshMaterial2d<Spirit>)>,
    mut fusion_layers: Query<
        (&FusionLayer, &mut Transform, &mut Visibility, &MeshMaterial2d<Spirit>),
        Without<Body>,
    >,
) {
    struct LayerSpec {
        transform: Transform,
        material: Spirit,
    }

    let program = &lab.program;
    let common_ring = rarity_linear(0);
    let status_alpha = duel.config.units.status_ring_alpha;
    let battle_frame_w = 0.501 + 0.499 * status_alpha.clamp(0.0, 1.0);
    let mut pending_layers: Vec<LayerSpec> = Vec::new();

    for (body, body_pose, body_vis, handle) in &bodies {
        if let Some(material) = materials.get_mut(&handle.0) {
            material.focus.x = 0.;
            material.focus.y = lab.clock;
            material.focus.z = -1.;
            let slot_idx = body.lineup_slot(&duel, &lineup, &tuning, lab.open);
            let hero = (!lab.open)
                .then(|| {
                    slot_idx.and_then(|i| duel.unit_hero_at(Slot(body.side, i), &tuning))
                })
                .flatten();
            let visuals: Vec<u16> = hero
                .as_ref()
                .map(|h| hero_battle_visuals(&mut shaders, h))
                .unwrap_or_default();
            material.hero = visuals.first().copied();
            let ring = if let Some(hero) = hero {
                unit_visual::fused_tier(&hero)
                    .map(unit_visual::tier_linear)
                    .unwrap_or(common_ring)
            } else if body.rank == 0 {
                lab.side_rarity_linear(body.side)
            } else {
                common_ring
            };
            // Encode `frame_color.w = 0.5 + 0.5 * status_ring_alpha` (> 0.5 enables frame + rings).
            // For fused units (`visuals.len() > 1`), draw frame/rings/badges only on the topmost
            // layer so every composed base visual renders cleanly inside the unit frame.
            let frame_w = if lab.open {
                1.0
            } else if visuals.len() > 1 {
                0.0
            } else {
                battle_frame_w
            };
            material.frame_color = Vec4::new(ring[0], ring[1], ring[2], frame_w);

            if lab.open {
                material.strike = Vec4::new(0., 0., 0., 1.);
                material.status_a = Vec4::ZERO;
                material.status_b = Vec4::ZERO;
                material.accent = Vec4::ZERO;
            } else if let Some(idx) = slot_idx {
                let s = duel.unit_sample(body.side, idx, lineup.0, &tuning);
                let st = s.state.status;
                let rgb = srgb_to_linear(s.accent_color);
                material.strike = Vec4::new(s.flash, s.dissolve, s.survive_pulse, s.alpha);
                let mut status_mask: u32 = 0;
                for (bit, active) in [
                    st.strength > 0,
                    st.weakness > 0,
                    st.vitality > 0,
                    st.decay > 0,
                    st.shield > 0,
                    st.expose > 0,
                    st.blessing > 0,
                    st.growth > 0,
                    st.thorns > 0,
                    st.petrify > 0,
                    st.siphon_hp > 0,
                    st.siphoned_out > 0,
                    st.plague > 0,
                    st.doom > 0,
                    st.feast > 0,
                    st.rebirth > 0,
                ]
                .into_iter()
                .enumerate()
                {
                    if active {
                        status_mask |= 1u32 << bit;
                    }
                }
                material.status_a = Vec4::new(status_mask as f32, 0.0, 0.0, 0.0);
                material.status_b = Vec4::new(0.0, 0.0, s.cast_glow, s.pain_flash);
                material.accent = Vec4::new(rgb[0], rgb[1], rgb[2], s.buff_ring);
            } else {
                material.strike = Vec4::new(0., 0., 0., 0.);
                material.status_a = Vec4::ZERO;
                material.status_b = Vec4::ZERO;
                material.accent = Vec4::ZERO;
            }

            if !lab.open && *body_vis == Visibility::Visible && visuals.len() > 1 {
                let base_mat = material.clone();
                let extra_count = visuals.len() - 1;
                for (i, &hero_idx) in visuals[1..].iter().enumerate() {
                    let is_top = i + 1 == extra_count;
                    let mut layer_mat = base_mat.clone();
                    layer_mat.hero = Some(hero_idx);
                    layer_mat.frame_color.w = if is_top { battle_frame_w } else { 0.0 };
                    let mut tf = *body_pose;
                    tf.translation.z = (i + 1) as f32 * 0.001;
                    pending_layers.push(LayerSpec {
                        transform: tf,
                        material: layer_mat,
                    });
                }
            }
        }
    }

    layer_count.0 = pending_layers.len();
    let mut existing_count = 0usize;
    for (layer, mut pose, mut vis, mat_handle) in &mut fusion_layers {
        existing_count = existing_count.max(layer.0 + 1);
        if let Some(spec) = pending_layers.get(layer.0) {
            *pose = spec.transform;
            vis.set_if_neq(Visibility::Visible);
            if let Some(mat) = materials.get_mut(&mat_handle.0) {
                *mat = spec.material.clone();
            }
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
    for (idx, spec) in pending_layers.into_iter().enumerate().skip(existing_count) {
        commands.spawn((
            FusionLayer(idx),
            spec.transform,
            Visibility::Visible,
            RenderLayers::layer(0),
            Mesh2d(quad.0.clone()),
            MeshMaterial2d(materials.add(spec.material)),
        ));
    }
    if last.as_ref().is_none_or(|old| old.code != program.code) {
        if reserves.is_empty() {
            *reserves = lab::reserve_forms();
        }
        let source = include_str!("spirit.wgsl")
            .replace("// LAB_FUNCTIONS", &program.code)
            .replace("// RESERVE_FUNCTIONS", &reserves);
        shaders
            .insert(SHADER.id(), Shader::from_wgsl(source, "spirit.wgsl"))
            .unwrap();
    }
    if last.as_ref().is_none_or(|old| old.values != program.values) {
        for (_, material) in materials.iter_mut() {
            for (i, &v) in program.values.iter().enumerate() {
                material.knobs[i / 4][i % 4] = v;
            }
        }
    }
    if last.as_ref() != Some(program) {
        *last = Some(program.clone());
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_gallery(
    mut lab: ResMut<Lab>,
    mut compiled: Local<BTreeSet<usize>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<GalleryMaterial>>,
    mut tiles: Query<(
        &GalleryTile,
        &MeshMaterial2d<GalleryMaterial>,
        &mut Transform,
        &mut Visibility,
        &mut RenderLayers,
    )>,
) {
    if lab.gallery_state.visible_tiles.is_empty() {
        for (_, _, _, mut vis, _) in &mut tiles {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    let visible = lab.gallery_state.visible_tiles.clone();
    let dirty: Vec<usize> = lab.dirty_gallery_heroes.iter().copied().collect();
    for idx in dirty {
        if compiled.contains(&idx) {
            let visual = lab::VISUALS[idx];
            if let Ok(wgsl) = lab::compile_gallery_wgsl(visual, lab.hero_source(visual)) {
                let handle = gallery_shader_handle(idx as u16);
                let _ = shaders.insert(
                    handle.id(),
                    Shader::from_wgsl(wgsl, format!("gallery_{}.wgsl", visual.name)),
                );
            }
        }
        lab.dirty_gallery_heroes.remove(&idx);
    }

    // Assign render instances by visible position so two offers of the
    // same hero can share one shader without sharing a transform.
    for (tile_id, mat_handle, mut pose, mut vis, mut layers) in &mut tiles {
        let Some(&layout) = visible.get(tile_id.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let idx = layout.hero_index;
        let visual = run_ui::visual(idx);
        if !compiled.contains(&idx) {
            if let Ok(wgsl) = lab::compile_gallery_wgsl(visual, lab.hero_source(visual)) {
                let handle = gallery_shader_handle(idx as u16);
                let _ = shaders.insert(
                    handle.id(),
                    Shader::from_wgsl(wgsl, format!("gallery_{}.wgsl", visual.name)),
                );
                compiled.insert(idx);
            } else {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            }
        }
        vis.set_if_neq(Visibility::Visible);
        let desired_layer = if layout.overlay {
            RenderLayers::layer(1)
        } else {
            RenderLayers::layer(0)
        };
        if *layers != desired_layer {
            *layers = desired_layer;
        }
        let size = layout.screen;
        pose.translation =
            ((layout.center - size * 0.5) * Vec2::new(1., -1.)).extend(tile_id.0 as f32 * 0.001);
        pose.rotation = Quat::IDENTITY;
        pose.scale = Vec3::new(4. * layout.radius, 4. * layout.radius, 1.0);
        if let Some(material) = materials.get_mut(&mat_handle.0) {
            material.hero_index = idx as u16;
            let [r, g, b] = lab::visual_linear(visual.srgb);
            material.tint_and_facing = Vec4::new(r, g, b, layout.alpha);
            let [r, g, b] = rarity_linear(visual.rarity);
            material.frame_color = Vec4::new(r, g, b, if layout.art_only { 0.0 } else { 1.0 });
            material.focus.y = lab.clock;
            material.focus.z = if layout.art_only {
                if idx == lab::VISUALS.len() { 1.0 } else { 2.0 }
            } else {
                -1.0
            };
            let clip = layout.clip;
            material.clip_rect = Vec4::new(
                clip.left() - size.x * 0.5,
                size.y * 0.5 - clip.bottom(),
                clip.right() - size.x * 0.5,
                size.y * 0.5 - clip.top(),
            );
            material.occlude_rect = if let Some(occ) = layout.occlude {
                Vec4::new(
                    occ.left() - size.x * 0.5,
                    size.y * 0.5 - occ.bottom(),
                    occ.right() - size.x * 0.5,
                    size.y * 0.5 - occ.top(),
                )
            } else {
                Vec4::ZERO
            };
        }
    }
}

const TINTS: [[[f32; 3]; CAPACITY]; 2] = [
    [
        [0.025, 0.77, 0.96],
        [0.44, 0.25, 1.],
        [0.04, 0.84, 0.52],
        [0.12, 0.46, 1.],
        [0.54, 0.84, 1.],
    ],
    [
        [1., 0.21, 0.06],
        [1., 0.55, 0.07],
        [1., 0.14, 0.47],
        [1., 0.32, 0.05],
        [0.84, 0.17, 0.48],
    ],
];

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
    mut gallery_materials: ResMut<Assets<GalleryMaterial>>,
    mut audio: ResMut<AudioEngine>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    audio.unlock();
    #[cfg(target_arch = "wasm32")]
    let _ = &mut audio;
    commands.spawn((
        MainCamera,
        Camera2d,
        Msaa::Off,
        EguiContext::default(),
        PrimaryEguiContext,
        RenderLayers::layer(0),
    ));
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Msaa::Off,
        RenderLayers::layer(1),
    ));
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    commands.insert_resource(BattleQuad(quad.clone()));
    let common_ring = rarity_linear(0);
    for (side, team) in TINTS.into_iter().enumerate() {
        let facing = if side == 0 { 1. } else { -1. };
        for rank in 0..MAX_RENDER_SLOTS {
            let [r, g, b] = team[rank % CAPACITY];
            let form = if rank >= CAPACITY {
                // Summoned combat tokens use clean reserve geometric forms.
                1 + ((rank - CAPACITY) % (CAPACITY - 1))
            } else if side == 0 || rank == 0 {
                rank
            } else {
                CAPACITY - rank
            };
            commands.spawn((
                Body { side, rank },
                Mesh2d(quad.clone()),
                MeshMaterial2d(materials.add(Spirit {
                    hero: None,
                    tint_and_facing: Vec4::new(r, g, b, facing),
                    focus: Vec4::new(0., 0., 0., form as f32),
                    strike: Vec4::new(0., 0., 0., 1.),
                    frame_color: Vec4::new(common_ring[0], common_ring[1], common_ring[2], 1.0),
                    status_a: Vec4::ZERO,
                    status_b: Vec4::ZERO,
                    accent: Vec4::ZERO,
                    knobs: [Vec4::ZERO; expression::SLOTS / 4],
                })),
            ));
        }
    }
    for idx in 0..INITIAL_FUSION_LAYERS {
        commands.spawn((
            FusionLayer(idx),
            Visibility::Hidden,
            RenderLayers::layer(0),
            Mesh2d(quad.clone()),
            MeshMaterial2d(materials.add(Spirit {
                hero: None,
                tint_and_facing: Vec4::new(1., 1., 1., 1.),
                focus: Vec4::new(0., 0., -1., 0.),
                strike: Vec4::new(0., 0., 0., 0.),
                frame_color: Vec4::new(common_ring[0], common_ring[1], common_ring[2], 0.0),
                status_a: Vec4::ZERO,
                status_b: Vec4::ZERO,
                accent: Vec4::ZERO,
                knobs: [Vec4::ZERO; expression::SLOTS / 4],
            })),
        ));
    }
    let tile_count = lab::VISUALS.len().max(128);
    for idx in 0..tile_count {
        let visual = lab::VISUALS[idx % lab::VISUALS.len()];
        let tint = lab::visual_linear(visual.srgb);
        let ring = rarity_linear(visual.rarity);
        commands.spawn((
            GalleryTile(idx),
            Visibility::Hidden,
            RenderLayers::layer(0),
            Mesh2d(quad.clone()),
            MeshMaterial2d(gallery_materials.add(GalleryMaterial {
                tint_and_facing: Vec4::new(tint[0], tint[1], tint[2], 1.0),
                focus: Vec4::new(0., 0., -1., 0.),
                frame_color: Vec4::new(ring[0], ring[1], ring[2], 1.0),
                clip_rect: Vec4::ZERO,
                occlude_rect: Vec4::ZERO,
                hero_index: (idx % lab::VISUALS.len()) as u16,
            })),
        ));
    }
}

fn input(
    mut duel: ResMut<Duel>,
    tuning: Res<StrikeTuning>,
    mut audio: ResMut<AudioEngine>,
    lineup: Res<Lineup>,
    time: Res<Time>,
    lab: Res<Lab>,
    session: Res<run_ui::Session>,
    mut music_poll: Local<f32>,
) {
    *music_poll += time.delta_secs();
    let force_poll = if *music_poll >= 0.5 {
        *music_poll = 0.0;
        true
    } else {
        false
    };
    audio.sync_music(
        tuning.muted,
        tuning.music_muted,
        tuning.volume,
        tuning.music_volume,
        force_poll,
    );
    if lab.open {
        return;
    }
    let had_result = duel.result();
    let cues = duel.advance(time.delta_secs(), &tuning, lineup.0);
    for cue in cues {
        if cue == audio::Cue::Windup {
            audio.stop_for_replay();
        }
        audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
    }
    // Emit battle outcome jingle once when playback finishes naturally (in sandbox or tower run).
    if had_result.is_none()
        && let Some(outcome) = duel.result()
    {
        let cue = match (session.active_fight(), outcome) {
            (Some(arena::run::Fight::Boss | arena::run::Fight::Champion), arena::run::ResultKind::Win) => {
                audio::Cue::WinGame
            }
            (_, arena::run::ResultKind::Win) => audio::Cue::Victory,
            (_, arena::run::ResultKind::Loss) => audio::Cue::Defeat,
            (_, arena::run::ResultKind::Draw | arena::run::ResultKind::Stalled) => audio::Cue::Draw,
        };
        audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
    }
}

fn draw(
    duel: Res<Duel>,
    tuning: Res<StrikeTuning>,
    window: Single<&Window>,
    lab: Res<Lab>,
    (lineup, sandbox, session, chains): (
        Res<Lineup>,
        Res<Sandbox>,
        Res<run_ui::Session>,
        Res<chains_ui::ChainsSession>,
    ),
    mut camera: Single<&mut Transform, (With<MainCamera>, Without<Body>)>,
    mut bodies: Query<(&Body, &mut Transform, &mut Visibility)>,
) {
    let size = window.size();
    if session.in_shop() || chains.in_shop() || (lab.open && lab.gallery) {
        camera.translation.y = 0.0;
        for (_, _, mut visibility) in &mut bodies {
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let field = if !lab.open {
        let display = Lineup(duel.display_counts(lineup.0, &tuning));
        Field::new(
            Field::stage_size(size, tuning.open || sandbox.edit),
            &display,
        )
    } else if size.x >= lab::WIDE {
        Field::lab(Vec2::new(size.x - lab::PANEL, size.y))
    } else {
        Field::lab(Vec2::new(size.x, size.y * (1. - lab::BOTTOM)))
    };
    let shake_y = if lab.open {
        0.0
    } else {
        duel.impact_fx(&tuning).shake_y
    };
    camera.translation.y = shake_y;
    for (&body, mut pose, mut visibility) in &mut bodies {
        let Some(slot_idx) = body.lineup_slot(&duel, &lineup, &tuning, lab.open) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let unit = if lab.open {
            field.lab_pose(Body {
                side: body.side,
                rank: slot_idx,
            })
        } else {
            field
                .slot_pose(Slot(body.side, slot_idx), &duel, &tuning, false)
                .map(|(p, _)| p)
        };
        let Some(unit) = unit else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        pose.translation = ((unit.center - size * 0.5) * Vec2::new(1., -1.)).extend(0.);
        pose.rotation = Quat::from_rotation_z(unit.rotation);
        // The shader quad spans 4 contact radii, accommodating art, status rings and stat badges.
        pose.scale = Vec3::new(
            4. * unit.radius * unit.stretch.x,
            4. * unit.radius * unit.stretch.y,
            1.0,
        );
    }
}

/// Native desktop hot-reload for `game/assets/animations/battle.json`.
/// Edit the JSON file externally and watch the battle update live without recompiling!
#[cfg(not(target_arch = "wasm32"))]
fn hot_reload_battle_config(
    time: Res<Time>,
    mut duel: ResMut<Duel>,
    tuning: Res<StrikeTuning>,
    mut elapsed: Local<f32>,
    mut last_mtime: Local<Option<std::time::SystemTime>>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 0.35 {
        return;
    }
    *elapsed = 0.0;
    let path = std::path::Path::new("game/assets/animations/battle.json");
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    let Ok(mtime) = meta.modified() else {
        return;
    };
    if *last_mtime == Some(mtime) {
        return;
    }
    *last_mtime = Some(mtime);
    if let Ok(text) = std::fs::read_to_string(path)
        && let Ok(cfg) = arena::director::BattleConfig::from_json(&text)
    {
        duel.config = cfg;
        duel.sync_timeline(&tuning);
    }
}

/// Deterministic JS inspection bridge for Playwright beat filmstrips & automated visual checks.
#[cfg(target_arch = "wasm32")]
mod web_inspect {
    use super::*;
    use crate::playback::StrikePreset;
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use wasm_bindgen::prelude::*;

    enum Cmd {
        LoadPreset(usize),
        LoadSummonDemo,
        LoadChainPreset(String),
        OpenFuse(bool),
        SeekTime(f32),
        SeekFraction(f32),
        SetTuning(String),
        SetHud(bool),
        SetConfig(String),
        EnterRun,
        RunScenario(String),
        OnlineSync(String),
        OnlineOpenReplay(String),
        OnlineError(String),
        ChainsSync(String),
        ChainsOpenReplay(String),
        ChainsError(String),
    }

    static QUEUE: Mutex<VecDeque<Cmd>> = Mutex::new(VecDeque::new());
    static SNAPSHOT: Mutex<String> = Mutex::new(String::new());

    #[wasm_bindgen]
    pub fn arena_inspect_load_preset(index: usize) {
        QUEUE.lock().unwrap().push_back(Cmd::LoadPreset(index));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_load_summon_demo() {
        QUEUE.lock().unwrap().push_back(Cmd::LoadSummonDemo);
    }

    #[wasm_bindgen]
    pub fn arena_inspect_load_chain_preset(slug: String) {
        QUEUE.lock().unwrap().push_back(Cmd::LoadChainPreset(slug));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_open_fuse(enabled: bool) {
        QUEUE.lock().unwrap().push_back(Cmd::OpenFuse(enabled));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_seek_time(seconds: f32) {
        QUEUE.lock().unwrap().push_back(Cmd::SeekTime(seconds));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_seek_fraction(fraction: f32) {
        QUEUE.lock().unwrap().push_back(Cmd::SeekFraction(fraction));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_set_tuning(name: String) {
        QUEUE.lock().unwrap().push_back(Cmd::SetTuning(name));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_set_hud(enabled: bool) {
        QUEUE.lock().unwrap().push_back(Cmd::SetHud(enabled));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_set_config(json: String) {
        QUEUE.lock().unwrap().push_back(Cmd::SetConfig(json));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_enter_run() {
        QUEUE.lock().unwrap().push_back(Cmd::EnterRun);
    }

    #[wasm_bindgen]
    pub fn arena_inspect_run_scenario(name: String) {
        QUEUE.lock().unwrap().push_back(Cmd::RunScenario(name));
    }

    #[wasm_bindgen]
    pub fn arena_online_sync(json: String) {
        QUEUE.lock().unwrap().push_back(Cmd::OnlineSync(json));
    }

    #[wasm_bindgen]
    pub fn arena_online_open_replay(json: String) {
        QUEUE.lock().unwrap().push_back(Cmd::OnlineOpenReplay(json));
    }

    #[wasm_bindgen]
    pub fn arena_online_error(msg: String) {
        QUEUE.lock().unwrap().push_back(Cmd::OnlineError(msg));
    }

    #[wasm_bindgen]
    pub fn arena_chains_sync(json: String) {
        QUEUE.lock().unwrap().push_back(Cmd::ChainsSync(json));
    }

    #[wasm_bindgen]
    pub fn arena_chains_open_replay(json: String) {
        QUEUE.lock().unwrap().push_back(Cmd::ChainsOpenReplay(json));
    }

    #[wasm_bindgen]
    pub fn arena_chains_error(msg: String) {
        QUEUE.lock().unwrap().push_back(Cmd::ChainsError(msg));
    }

    #[wasm_bindgen]
    pub fn arena_inspect_state() -> String {
        SNAPSHOT.lock().unwrap().clone()
    }

    pub fn sync_web_inspect(
        mut duel: ResMut<Duel>,
        mut tuning: ResMut<StrikeTuning>,
        mut lineup: ResMut<Lineup>,
        mut sandbox: ResMut<Sandbox>,
        mut audio: ResMut<AudioEngine>,
        mut session: ResMut<run_ui::Session>,
        mut chains: ResMut<chains_ui::ChainsSession>,
        fusion_layers: Res<BattleVisualLayers>,
    ) {
        while let Some(cmd) = QUEUE.lock().unwrap().pop_front() {
            match cmd {
                Cmd::EnterRun => {
                    audio.stop_all();
                    sandbox.edit = false;
                    tuning.open = false;
                    if !session.active() {
                        session.enter(&mut duel, &mut lineup, &mut tuning);
                    }
                    continue;
                }
                Cmd::RunScenario(name) => {
                    audio.stop_all();
                    sandbox.edit = false;
                    tuning.open = false;
                    if !session.active() {
                        session.enter(&mut duel, &mut lineup, &mut tuning);
                    }
                    session.load_test_scenario(&name);
                    continue;
                }
                Cmd::OnlineSync(json) => {
                    sandbox.edit = false;
                    tuning.open = false;
                    if let Ok(payload) = serde_json::from_str::<crate::online::OnlineSyncPayload>(&json) {
                        session.apply_online_sync(
                            payload,
                            &mut duel,
                            &mut lineup,
                            &mut tuning,
                            &mut audio,
                        );
                    }
                    continue;
                }
                Cmd::OnlineOpenReplay(json) => {
                    sandbox.edit = false;
                    tuning.open = false;
                    if let Ok(battle) = serde_json::from_str::<crate::online::OnlineBattle>(&json) {
                        session.open_online_replay(
                            battle,
                            &mut duel,
                            &mut lineup,
                            &mut tuning,
                            &mut audio,
                        );
                    }
                    continue;
                }
                Cmd::OnlineError(_msg) => {
                    session.clear_online_busy();
                    continue;
                }
                Cmd::ChainsSync(json) => {
                    sandbox.edit = false;
                    tuning.open = false;
                    if let Ok(payload) = serde_json::from_str::<crate::chains_ui::ChainsSyncPayload>(&json) {
                        chains.apply_sync(
                            payload,
                            &mut duel,
                            &mut lineup,
                            &mut tuning,
                            &mut audio,
                        );
                    }
                    continue;
                }
                Cmd::ChainsOpenReplay(json) => {
                    sandbox.edit = false;
                    tuning.open = false;
                    if let Ok(battle) = serde_json::from_str::<arena::chains::ChainBattleRecord>(&json) {
                        chains.open_replay(
                            battle,
                            &mut duel,
                            &mut lineup,
                            &mut tuning,
                            &mut audio,
                        );
                    }
                    continue;
                }
                Cmd::ChainsError(msg) => {
                    chains.clear_busy(Some(msg));
                    continue;
                }
                Cmd::SeekTime(sec) => {
                    audio.stop_all();
                    duel.seek_time(sec, &tuning, lineup.0);
                    continue;
                }
                Cmd::SeekFraction(f) => {
                    audio.stop_all();
                    duel.seek(f, &tuning, lineup.0);
                    continue;
                }
                Cmd::SetTuning(name) => {
                    match name.to_lowercase().as_str() {
                        "2024" | "original" => tuning.apply_preset(StrikePreset::Original),
                        "crisp" => tuning.apply_preset(StrikePreset::Crisp),
                        "heavy" => tuning.apply_preset(StrikePreset::Heavy),
                        "snappy" => tuning.apply_preset(StrikePreset::Snappy),
                        _ => tuning.apply_strike(StrikeTuning::default()),
                    }
                    continue;
                }
                Cmd::SetHud(enabled) => {
                    duel.inspect_overlay = enabled;
                    continue;
                }
                Cmd::SetConfig(json) => {
                    if let Ok(cfg) = arena::director::BattleConfig::from_json(&json) {
                        duel.config = cfg;
                        duel.sync_timeline(&tuning);
                    }
                    continue;
                }
                _ if session.active() || chains.active() => continue,
                _ => {}
            }
            match cmd {
                Cmd::LoadPreset(index) => {
                    audio.stop_all();
                    sandbox.edit = false;
                    sandbox.fuse.open = false;
                    if sandbox::load_preset(index, &mut duel, &mut lineup.0) {
                        duel.seek_time(0.0, &tuning, lineup.0);
                    }
                }
                Cmd::LoadChainPreset(slug) => {
                    audio.stop_all();
                    sandbox.edit = false;
                    sandbox.fuse.open = false;
                    if let Some(counts) = duel.load_chain_preset(&slug, &tuning) {
                        lineup.0 = counts;
                        duel.seek_time(0.0, &tuning, lineup.0);
                    }
                }
                Cmd::LoadSummonDemo => {
                    use arena::{
                        duel::{Creature, Unit},
                        fusion::FusedUnit,
                        tier_one::{self, Effect, Target, Trigger},
                    };
                    audio.stop_all();
                    sandbox.edit = false;
                    sandbox.fuse.open = false;
                    let summoner = FusedUnit::custom(
                        "Fighter",
                        Creature {
                            power: 2,
                            health: 5,
                        },
                        vec![Trigger::AfterStrike],
                        vec![Target::Owner, Target::FrontAlly],
                        vec![Effect::Summon {
                            power: 2,
                            health: 2,
                        }],
                    );
                    let multi = FusedUnit::custom(
                        "Syren",
                        Creature {
                            power: 2,
                            health: 4,
                        },
                        vec![Trigger::AfterStrike],
                        vec![Target::FrontEnemy],
                        vec![Effect::Weakness(1), Effect::MagicMissile(1)],
                    );
                    duel.reset_preview();
                    duel.teams = [
                        vec![
                            Unit::from_fused(0, summoner),
                            Unit::from_hero(1, tier_one::hero("Fighter")),
                            Unit::from_hero(2, tier_one::hero("Apostate")),
                            Unit::from_hero(3, tier_one::hero("Syren")),
                            Unit::from_hero(4, tier_one::hero("Prepper")),
                        ],
                        vec![
                            Unit::from_fused(0, multi),
                            Unit::from_hero(1, tier_one::hero("Sensor")),
                            Unit::from_hero(2, tier_one::hero("Apostate")),
                            Unit::from_hero(3, tier_one::hero("Caster")),
                            Unit::from_hero(4, tier_one::hero("Prepper")),
                        ],
                    ];
                    duel.seed = 0;
                    lineup.0 = [5, 5];
                    duel.seek_time(0.0, &tuning, lineup.0);
                }
                Cmd::OpenFuse(enabled) => {
                    audio.stop_all();
                    tuning.open = false;
                    sandbox.edit = enabled;
                    sandbox.fuse.open = enabled;
                    if enabled {
                        duel.reset_preview();
                    }
                }
                Cmd::SeekTime(_)
                | Cmd::SeekFraction(_)
                | Cmd::SetTuning(_)
                | Cmd::SetHud(_)
                | Cmd::SetConfig(_)
                | Cmd::EnterRun
                | Cmd::RunScenario(_)
                | Cmd::OnlineSync(_)
                | Cmd::OnlineOpenReplay(_)
                | Cmd::OnlineError(_)
                | Cmd::ChainsSync(_)
                | Cmd::ChainsOpenReplay(_)
                | Cmd::ChainsError(_) => unreachable!(),
            }
        }
        let (time, total) = duel.position(&tuning);
        let beats = duel.beats(&tuning);
        let current_beat = duel.current_beat(&tuning);
        let curves = duel.active_curves(&tuning);
        let texts = duel.active_texts(&tuning);
        let presets: Vec<&str> = arena::director::PRESETS.iter().map(|p| p.slug).collect();
        let display_counts = duel.display_counts(lineup.0, &tuning);
        let state = serde_json::json!({
            "presets": presets,
            "counts": lineup.0,
            "display_counts": display_counts,
            "battle_fusion_layers": fusion_layers.0,
            "fuse_open": sandbox.fuse.open,
            "time": time,
            "total": total,
            "paused": duel.paused,
            "verdict": duel.title(&tuning),
            "current_beat": current_beat,
            "beats": beats,
            "curves": curves,
            "texts": texts,
            "causal_trace": duel.causal_trace,
            "run": session.debug_state(),
            "chains": chains.debug_state(),
        });
        *SNAPSHOT.lock().unwrap() = state.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotion_never_reveals_unused_art() {
        let t = StrikeTuning::default();
        for left in 1..=CAPACITY {
            for right in 1..=CAPACITY {
                let lineup = Lineup([left, right]);
                let mut d = Duel::default();
                d.teams[0].swap(0, 4);
                d.replay_with_tuning(lineup.0, &t);
                for step in 0..=100 {
                    d.seek(step as f32 / 100., &t, lineup.0);
                    for side in 0..2 {
                        for art_id in 0..CAPACITY {
                            let body = Body { side, rank: art_id };
                            let mapped = body.lineup_slot(&d, &lineup, &t, false);
                            let expected = d.teams[side][..lineup.0[side]]
                                .iter()
                                .position(|u| u.art == art_id);
                            assert_eq!(mapped, expected);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn fused_unit_resolves_all_base_visuals_for_battle() {
        use arena::{
            fusion::{FusedUnit, FusionChoice},
            tier_one::hero,
        };
        let mut shaders = Assets::<Shader>::default();
        let a = hero("Fighter").to_fused();
        let b = hero("Syren").to_fused();
        let c = hero("Cursed").to_fused();
        let ab = FusedUnit::fuse_unrestricted(&a, &b, FusionChoice::ALL[0]);
        let abc = FusedUnit::fuse_unrestricted(&ab, &c, FusionChoice::ALL[2]);

        let ab_visuals = hero_battle_visuals(&mut shaders, &ab);
        assert_eq!(ab_visuals.len(), 2, "2-unit fusion must resolve both battle visuals");
        assert_eq!(ab_visuals[0] as usize, run_ui::visual_index("Fighter"));
        assert_eq!(ab_visuals[1] as usize, run_ui::visual_index("Syren"));

        let abc_visuals = hero_battle_visuals(&mut shaders, &abc);
        assert_eq!(abc_visuals.len(), 3, "3-unit fusion must resolve all 3 battle visuals");
        assert_eq!(abc_visuals[2] as usize, run_ui::visual_index("Cursed"));
    }
}

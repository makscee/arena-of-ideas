//! Shared GPU Spirit material (`spirit.wgsl`) and compiled `.expr` battle hero shader cache.
use crate::{expression, hero_visual};
use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey},
};

pub const SHADER: Handle<Shader> =
    bevy::asset::uuid_handle!("bf8b197e-55e2-4893-9eb3-cc80b7253db6");

pub fn gallery_shader_handle(index: u16) -> Handle<Shader> {
    Handle::Uuid(
        bevy::asset::uuid::Uuid::from_u128(
            0x4152_454E_415F_4845_524F_0000_0000_0000 | (index as u128),
        ),
        std::marker::PhantomData,
    )
}

// Separate from gallery pipelines, which have different uniforms.
pub fn battle_shader_handle(index: u16) -> Handle<Shader> {
    gallery_shader_handle(0x8000 | index)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SpiritKey(pub Option<u16>);

impl From<&Spirit> for SpiritKey {
    fn from(material: &Spirit) -> Self {
        Self(material.hero)
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(SpiritKey)]
pub struct Spirit {
    pub hero: Option<u16>,
    #[uniform(0)]
    pub tint_and_facing: Vec4,
    #[uniform(2)]
    pub focus: Vec4,
    #[uniform(3)]
    pub strike: Vec4,
    #[uniform(4)]
    pub frame_color: Vec4,
    #[uniform(5)]
    pub status_a: Vec4,
    #[uniform(6)]
    pub status_b: Vec4,
    #[uniform(7)]
    pub accent: Vec4,
    #[uniform(1)]
    pub knobs: [Vec4; expression::SLOTS / 4],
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

/// Compile and register a hero's `.expr` visual into `spirit.wgsl` with `BATTLE_HERO`.
pub fn ensure_battle_hero_shader(shaders: &mut Assets<Shader>, visual_name: &str) -> Option<u16> {
    ensure_tinted_hero_shader(shaders, visual_name, None)
}

/// UnitColor is baked into the compiled form. Each renderer supplies one
/// stable palette per hero for the lifetime of its shader cache.
pub fn ensure_tinted_hero_shader(
    shaders: &mut Assets<Shader>,
    visual_name: &str,
    house: Option<[u8; 3]>,
) -> Option<u16> {
    // Summons use the existing run portraits but are not roster heroes.
    // Keep their cache slots outside the gallery and the untinted game path.
    let (idx, mut visual) = if let Some(i) = hero_visual::visual_index(visual_name) {
        (i as u16, hero_visual::VISUALS[i])
    } else {
        let srgb = house?;
        let (offset, name, source, family, hp) = match visual_name {
            "Treant" => (
                1,
                "Treant",
                include_str!("../assets/visuals/treant.expr"),
                "Druids",
                1,
            ),
            "Skeleton" => (
                2,
                "Skeleton",
                include_str!("../assets/visuals/skeleton.expr"),
                "Death Knights",
                4,
            ),
            _ => return None,
        };
        (
            hero_visual::VISUALS.len() as u16 + offset,
            hero_visual::Visual {
                name,
                house: family,
                source,
                srgb,
                hp,
                pwr: 1,
                rarity: 0,
            },
        )
    };
    let handle = battle_shader_handle(idx);
    if !shaders.contains(handle.id()) {
        if let Some(rgb) = house {
            visual.srgb = rgb;
        }
        let form = hero_visual::compile_hero_form(visual, None).expect("validated hero expression");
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

/// Ensure the fallback base `spirit.wgsl` shader handle exists so Material2d pipelines validate.
pub fn ensure_fallback_spirit_shader(shaders: &mut Assets<Shader>) {
    if !shaders.contains(SHADER.id()) {
        let reserves = hero_visual::reserve_forms();
        let fallback = "fn left_form(p: vec2<f32>, t: f32) -> Form { return solid(length(p) - 0.85); }\nfn right_form(p: vec2<f32>, t: f32) -> Form { return solid(length(p) - 0.85); }";
        let source = include_str!("spirit.wgsl")
            .replace("// LAB_FUNCTIONS", fallback)
            .replace("// RESERVE_FUNCTIONS", &reserves);
        shaders
            .insert(SHADER.id(), Shader::from_wgsl(source, "spirit.wgsl"))
            .unwrap();
    }
}

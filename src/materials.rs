use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// 3D card face sampling the CPU-rendered `arena_card_render` texture + dynamic tilt sheen & hit flash.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CardSurfaceMaterial {
    /// xy = tilt (-1..1), z = hover energy (0..1), w = is_dual (0 or 1)
    #[uniform(0)]
    pub state: Vec4,
    /// x = hit flash (0..1), yzw = unused
    #[uniform(0)]
    pub fx: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub face_texture: Handle<Image>,
}

impl Material for CardSurfaceMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/card_surface.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// Soft dynamic drop shadow underneath each lifted card.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ShadowMaterial {
    /// x = softness, y = opacity, zw = unused
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for ShadowMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/shadow.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

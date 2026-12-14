use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

/// 3D card face sampling a high-res card face texture + live GPU 2.5D portrait depth parallax,
/// directional metallic sheen, archival hit flash, and off-route dimming.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CardSurfaceMaterial {
    /// xy = tilt (-1..1), z = hover energy (0..1), w = negative dissolve (0..-1) or dual flag
    #[uniform(0)]
    pub state: Vec4,
    /// x = hit flash (0..1), y = active/awoken gilt (0..1), z = partner/route glow (0..1), w = dim (0..1)
    #[uniform(0)]
    pub fx: Vec4,
    /// Portrait window UV bounds `(u_min, v_min, u_max, v_max)` for live 2.5D POM depth parallax.
    /// Set to `Vec4::ZERO` to disable POM (e.g., card backs or Portrait Forge previews).
    #[uniform(0)]
    pub portrait_rect: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub face_texture: Handle<Image>,
    /// 2.5D relief map for the portrait window: R = height (0..1), G = nx (0..1), B = ny (0..1), A = 1.
    #[texture(3)]
    #[sampler(4)]
    pub depth_texture: Handle<Image>,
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

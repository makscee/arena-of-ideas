use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

/// Procedural archival paper, marbled border, chamfered brass frame & badges rendered
/// onto each card's offscreen high-res texture.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CardFrameMaterial {
    #[uniform(0)]
    pub color_left: Vec4,
    #[uniform(0)]
    pub color_right: Vec4,
    #[uniform(0)]
    pub accent: Vec4,
    /// x = is_dual (0 or 1), y = emblem_kind (0..4), z = paper_seed, w = unused
    #[uniform(0)]
    pub flags: Vec4,
}

impl UiMaterial for CardFrameMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/card_frame.wgsl".into()
    }
}

/// 3D card face sampling the offscreen rendered archival texture + dynamic tilt sheen.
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

/// Generic 3D portrait material that specializes per-card to ANY WGSL fragment shader.
/// Adding a new card shader requires zero Rust boilerplate and hot-reloads live.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(PortraitKey)]
pub struct PortraitMaterial {
    /// x = elapsed time, y = energy (0..1), zw = tilt (-1..1)
    #[uniform(0)]
    pub params: Vec4,
    pub shader: Handle<Shader>,
}

#[derive(Eq, PartialEq, Hash, Clone)]
pub struct PortraitKey {
    pub shader: Handle<Shader>,
}

impl From<&PortraitMaterial> for PortraitKey {
    fn from(mat: &PortraitMaterial) -> Self {
        Self {
            shader: mat.shader.clone(),
        }
    }
}

impl Material for PortraitMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/portraits/knight.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader = key.bind_group_data.shader;
        }
        Ok(())
    }
}

/// Dark walnut desk under a top-centre lamp, with the brass midline between the rows.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct DeskMaterial {
    /// x = design px per world unit at the desk's depth, yzw = unused
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for DeskMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/desk.wgsl".into()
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

/// Solid recessed groove socket with corner L-brackets under each lane.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SocketMaterial {
    /// xy = mesh size in design px, z = drop highlight (0..1), w = unused
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for SocketMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/socket.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

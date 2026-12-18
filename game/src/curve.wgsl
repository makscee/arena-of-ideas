#import bevy_sprite::{
    mesh2d_vertex_output::VertexOutput,
}

// Faithful 2024 Arena 1.8.2 `assets/shaders/curve.wgsl` smoothstep ribbon shader,
// rendered in linear color space with soft longitudinal head/tail taper.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> params: vec4<f32>; // x=aa, y=alpha, z=tail_soft, w=head_soft

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let cross_a = smoothstep(1.0, 1.0 - clamp(params.x, 0.01, 0.99), abs(in.uv.y));
    let tail_a = smoothstep(0.0, max(params.z, 0.001), in.uv.x);
    let head_a = 1.0 - smoothstep(1.0 - max(params.w, 0.001), 1.0, in.uv.x);
    let a = cross_a * tail_a * head_a * clamp(params.y, 0.0, 1.0);
    return vec4<f32>(color.rgb, color.a * a);
}

#import bevy_pbr::forward_io::VertexOutput

struct ShadowUniforms {
    // x = softness (0.04..0.22), y = opacity (0.25..0.72), zw = unused
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: ShadowUniforms;

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv - 0.5;
    let soft = u.params.x;
    let d = sd_rounded_box(p, vec2<f32>(0.36, 0.39), 0.035);
    let alpha = (1.0 - smoothstep(-0.02, soft, d)) * u.params.y;
    if (alpha < 0.002) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, alpha);
}

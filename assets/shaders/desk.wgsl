#import bevy_pbr::forward_io::VertexOutput

struct DeskUniforms {
    // x = time, yzw = unused
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: DeskUniforms;

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(127.1, 311.7));
    p += dot(p, p + 34.5);
    return fract(p.x * p.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), s.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), s.x),
        s.y
    );
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let p = (uv - 0.5) * 2.0;

    // Deep charcoal-walnut studio desk with subtle warm top-center studio falloff
    let dist = length(p * vec2<f32>(0.85, 1.05));
    let spot = exp(-dist * dist * 0.75);

    let grain_fine = (hash21(uv * 900.0) - 0.5) * 0.016;
    let felt = (noise(uv * 160.0) - 0.5) * 0.018;
    let soft = (noise(uv * 14.0) - 0.5) * 0.014;

    let base_dark = vec3<f32>(0.012, 0.011, 0.013);
    let base_lit = vec3<f32>(0.036, 0.033, 0.031);
    let col = mix(base_dark, base_lit, spot) + vec3<f32>(grain_fine * 0.7 + felt * 0.6 + soft * 0.6);

    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}

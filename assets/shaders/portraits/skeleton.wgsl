#import bevy_pbr::forward_io::VertexOutput

// Skeleton (Violet token) — Crossed bones with a faint violet glow.
// Edit this file while the app is running to hot-reload the portrait live.

struct PortraitUniforms {
    // x = time, y = energy (0..1 on hover/inspect), zw = tilt (-1..1)
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: PortraitUniforms;

fn rot2(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, -s, s, c);
}

// Distance to the segment a–b.
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// A glowing stroke of half-width `w` at distance `d`.
fn line(d: f32, w: f32) -> f32 {
    let k = w / (abs(d) + w);
    return k * k;
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

// Aperture-centred coordinates with y up (the aperture is ~1.52 : 1), plus tilt parallax.
fn frame(uv: vec2<f32>, tilt: vec2<f32>) -> vec2<f32> {
    let p = (uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0 + tilt * 0.08;
    return vec2<f32>(p.x, -p.y);
}

fn vignette(uv: vec2<f32>) -> f32 {
    let p0 = (uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    return smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));
}

fn bone(p: vec2<f32>) -> f32 {
    let shaft = seg(p, vec2<f32>(-0.38, 0.0), vec2<f32>(0.38, 0.0)) - 0.025;
    var knob = length(p - vec2<f32>(-0.42, 0.05)) - 0.055;
    knob = min(knob, length(p - vec2<f32>(-0.42, -0.05)) - 0.055);
    knob = min(knob, length(p - vec2<f32>(0.42, 0.05)) - 0.055);
    knob = min(knob, length(p - vec2<f32>(0.42, -0.05)) - 0.055);
    return min(shaft, knob);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);

    var col = vec3<f32>(0.008, 0.004, 0.012);
    col += vec3<f32>(0.30, 0.12, 0.45) * exp(-dot(q, q) * 2.5) * (0.4 + 0.2 * sin(t * 1.5) + 0.3 * energy);

    let d = min(bone(rot2(0.6) * q), bone(rot2(-0.6) * q));
    col += vec3<f32>(0.22, 0.18, 0.28) * smoothstep(0.01, -0.01, d);
    col += vec3<f32>(0.90, 0.84, 1.0) * line(d, 0.008);

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

#import bevy_pbr::forward_io::VertexOutput

// Beastmaster (Emerald) — A glowing paw print inside summoning rings that call the Wolves.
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

fn ellipse(p: vec2<f32>, r: vec2<f32>) -> f32 {
    return (length(p / r) - 1.0) * min(r.x, r.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);
    let green = vec3<f32>(0.36, 1.0, 0.56);

    var col = vec3<f32>(0.004, 0.012, 0.007);
    col += vec3<f32>(0.08, 0.40, 0.18) * exp(-dot(q, q) * 2.2) * (0.35 + 0.2 * energy);

    // Summoning rings expanding outward.
    for (var i = 0; i < 3; i = i + 1) {
        let ph = fract(t * 0.35 + f32(i) / 3.0);
        let r = 0.25 + ph * 0.75;
        col += green * line(length(q) - r, 0.006) * (1.0 - ph) * 0.8;
    }

    // Paw: a pad and four toes, breathing.
    let s = 1.0 + 0.03 * sin(t * 2.0);
    let p = q / s;
    var paw = ellipse(p - vec2<f32>(0.0, -0.14), vec2<f32>(0.26, 0.21));
    paw = min(paw, length(p - vec2<f32>(-0.31, 0.16)) - 0.095);
    paw = min(paw, length(p - vec2<f32>(-0.11, 0.33)) - 0.105);
    paw = min(paw, length(p - vec2<f32>(0.11, 0.33)) - 0.105);
    paw = min(paw, length(p - vec2<f32>(0.31, 0.16)) - 0.095);
    col += vec3<f32>(0.10, 0.50, 0.24) * smoothstep(0.01, -0.02, paw);
    col += vec3<f32>(0.70, 1.0, 0.78) * line(paw, 0.010) * (1.0 + 0.4 * energy);

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

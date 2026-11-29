#import bevy_pbr::forward_io::VertexOutput

// Dragon Egg (Emerald) — A scaled egg with an amber crack that beats like a heart.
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

fn tri(x: f32) -> f32 {
    return abs(fract(x) - 0.5) * 4.0 - 1.0;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);

    var col = vec3<f32>(0.004, 0.010, 0.006);

    // Egg: taller above its middle.
    let e = q - vec2<f32>(0.0, -0.06);
    let ry = select(0.50, 0.62, e.y > 0.0);
    let egg = (length(e / vec2<f32>(0.40, ry)) - 1.0) * 0.40;
    let inside = smoothstep(0.01, -0.01, egg);

    // Overlapping scales on the shell.
    let sc = vec2<f32>(e.x * 9.0 + floor(e.y * 7.0) * 0.5, e.y * 7.0);
    let cell = length(fract(sc) - vec2<f32>(0.5, 0.2));
    let scales = smoothstep(0.55, 0.45, cell);
    col += mix(vec3<f32>(0.04, 0.20, 0.10), vec3<f32>(0.10, 0.42, 0.22), scales) * inside;
    col += vec3<f32>(0.55, 1.0, 0.70) * line(egg, 0.010);

    // Heartbeat through the crack.
    let beat = pow(0.5 + 0.5 * sin(t * 2.6), 6.0) * (0.7 + 0.5 * energy);
    let zz = 0.04 + 0.06 * tri(e.x * 3.5 + 0.25);
    let crack = abs(e.y - zz);
    let crack_mask = smoothstep(0.36, 0.30, abs(e.x)) * inside;
    col += vec3<f32>(1.0, 0.62, 0.16) * line(crack, 0.008) * crack_mask * (0.6 + beat * 1.4);
    col += vec3<f32>(0.9, 0.45, 0.10) * exp(-crack * 18.0) * crack_mask * beat * 0.5;

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

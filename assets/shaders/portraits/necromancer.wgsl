#import bevy_pbr::forward_io::VertexOutput

// Necromancer (Violet) — A skull with burning sockets as souls rise to be raised again.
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

fn sd_box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);
    let bone = vec3<f32>(0.86, 0.80, 0.96);

    var col = vec3<f32>(0.008, 0.004, 0.012);
    col += vec3<f32>(0.24, 0.08, 0.36) * exp(-dot(q, q) * 1.8) * (0.5 + 0.3 * energy);

    // Skull: cranium and jaw.
    let skull = min(length(q - vec2<f32>(0.0, 0.14)) - 0.36, sd_box(q - vec2<f32>(0.0, -0.25), vec2<f32>(0.17, 0.12)) - 0.02);
    col += vec3<f32>(0.16, 0.12, 0.22) * smoothstep(0.01, -0.01, skull);
    col += bone * line(skull, 0.010);

    // Eye sockets burning green-violet.
    let flicker = 0.8 + 0.2 * sin(t * 9.0) * sin(t * 5.3);
    for (var i = 0; i < 2; i = i + 1) {
        let side = f32(i) * 2.0 - 1.0;
        let eye = length(q - vec2<f32>(0.14 * side, 0.08)) - 0.085;
        col += vec3<f32>(0.02, 0.01, 0.03) * smoothstep(0.01, -0.01, eye) - vec3<f32>(0.10) * smoothstep(0.01, -0.01, eye);
        col += vec3<f32>(0.55, 1.0, 0.75) * exp(-max(eye + 0.06, 0.0) * 30.0) * flicker * (0.7 + 0.5 * energy);
    }

    // Nose and teeth.
    let nose = min(seg(q, vec2<f32>(0.0, -0.02), vec2<f32>(-0.04, -0.10)), seg(q, vec2<f32>(0.0, -0.02), vec2<f32>(0.04, -0.10)));
    col += bone * line(nose, 0.006) * 0.8;
    for (var k = 0; k < 4; k = k + 1) {
        let x = -0.10 + f32(k) * 0.0667;
        col += bone * line(seg(q, vec2<f32>(x, -0.18), vec2<f32>(x, -0.33)), 0.004) * 0.6;
    }

    // Souls spiralling upward.
    for (var s = 0; s < 8; s = s + 1) {
        let fs = f32(s);
        let ph = fract(t * 0.12 + fs / 8.0);
        let pos = vec2<f32>(sin(ph * 9.0 + fs) * (0.55 + 0.1 * fs / 8.0), ph * 1.8 - 0.9);
        let dp = q - pos;
        col += vec3<f32>(0.62, 0.40, 1.0) * (0.0006 / (dot(dp, dp) + 0.0008)) * (1.0 - ph);
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

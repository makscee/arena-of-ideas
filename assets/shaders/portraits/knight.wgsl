#import bevy_pbr::forward_io::VertexOutput

// Knight (Gold) — A heater shield ward with two orbiting charges (◈ SHIELD ×2) and a lamp sheen.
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);
    let gold = vec3<f32>(1.0, 0.78, 0.32);

    var col = vec3<f32>(0.012, 0.009, 0.004);
    col += vec3<f32>(0.85, 0.60, 0.20) * exp(-dot(q, q) * 2.4) * (0.30 + 0.15 * energy);

    // Heater shield: flat top, straight flanks, a point at the bottom.
    let a = vec2<f32>(-0.40, 0.46);
    let b = vec2<f32>(0.40, 0.46);
    let c = vec2<f32>(0.40, 0.04);
    let d = vec2<f32>(0.0, -0.60);
    let e = vec2<f32>(-0.40, 0.04);
    let outline = min(min(seg(q, a, b), seg(q, b, c)), min(seg(q, c, d), min(seg(q, d, e), seg(q, e, a))));
    col += gold * line(outline, 0.014) * 1.5;
    let qi = q / 0.80;
    let inner = min(min(seg(qi, a, b), seg(qi, b, c)), min(seg(qi, c, d), min(seg(qi, d, e), seg(qi, e, a)))) * 0.80;
    col += gold * line(inner, 0.006) * 0.55;

    // Cross on the field.
    let cross = min(seg(q, vec2<f32>(0.0, 0.34), vec2<f32>(0.0, -0.40)), seg(q, vec2<f32>(-0.26, 0.14), vec2<f32>(0.26, 0.14)));
    col += vec3<f32>(1.0, 0.92, 0.66) * line(cross, 0.010) * (0.9 + 0.3 * energy);

    // Lamp sheen sweeping across the shield.
    let band = q.x + q.y * 0.6 - (fract(t * 0.22) * 3.2 - 1.6);
    col += gold * exp(-band * band * 40.0) * exp(-outline * 9.0) * 0.6;

    // Two charges orbiting the ward.
    for (var i = 0; i < 2; i = i + 1) {
        let ang = t * 0.9 + f32(i) * 3.14159;
        let pos = vec2<f32>(cos(ang) * 0.70, sin(ang) * 0.40);
        let dp = q - pos;
        col += vec3<f32>(1.0, 0.90, 0.55) * (0.0012 / (dot(dp, dp) + 0.0011)) * (0.8 + 0.4 * energy);
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

#import bevy_pbr::forward_io::VertexOutput

// Dual Wielder (Crimson) — Two crossed swords with a clash spark that fires twice.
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

fn sword(p: vec2<f32>) -> f32 {
    // Blade along +y from the guard, a crossguard and a grip.
    let blade = seg(p, vec2<f32>(0.0, -0.20), vec2<f32>(0.0, 0.62));
    let guard = seg(p, vec2<f32>(-0.13, -0.22), vec2<f32>(0.13, -0.22));
    let grip = seg(p, vec2<f32>(0.0, -0.24), vec2<f32>(0.0, -0.42));
    return min(blade, min(guard, grip));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);
    let steel = vec3<f32>(1.0, 0.78, 0.70);

    var col = vec3<f32>(0.014, 0.004, 0.004);
    col += vec3<f32>(0.55, 0.10, 0.06) * exp(-dot(q, q) * 2.0) * (0.35 + 0.2 * energy);

    let p = q - vec2<f32>(0.0, -0.08);
    // Cross mid-blade: the hilts spread below, the tips above.
    let left = sword(rot2(-0.62) * p + vec2<f32>(0.0, 0.16));
    let right = sword(rot2(0.62) * p + vec2<f32>(0.0, 0.16));
    let d = min(left, right);
    col += steel * line(d, 0.011) * 1.2;

    // Two quick clashes per beat: strikes twice.
    let beat = fract(t * 0.6);
    let clash = exp(-beat * 18.0) + exp(-abs(beat - 0.22) * 18.0);
    let cp = p;
    col += vec3<f32>(1.0, 0.62, 0.30) * (0.004 / (dot(cp, cp) + 0.003)) * clash * (0.8 + 0.5 * energy);
    let star = min(abs(cp.x), abs(cp.y)) + length(cp) * 0.25;
    col += vec3<f32>(1.0, 0.85, 0.6) * line(star, 0.004) * clash * smoothstep(0.35, 0.0, length(cp));

    // Embers drifting up.
    for (var i = 0; i < 10; i = i + 1) {
        let fi = f32(i);
        let x = (hash21(vec2<f32>(fi, 3.3)) - 0.5) * 2.4;
        let y = fract(hash21(vec2<f32>(fi, 8.1)) + t * 0.10) * 2.2 - 1.1;
        let ep = q - vec2<f32>(x + 0.05 * sin(t * 2.0 + fi), y);
        col += vec3<f32>(1.0, 0.36, 0.12) * (0.0003 / (dot(ep, ep) + 0.0004));
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

#import bevy_pbr::forward_io::VertexOutput

// Dragon (Emerald token) — Spread wings over a rising column of green-gold flame.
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

    var col = vec3<f32>(0.005, 0.010, 0.004);

    // Flame column: noisy vertical bands rising.
    let fx = q.x + 0.06 * sin(q.y * 6.0 - t * 4.0);
    let flame = exp(-fx * fx * 14.0) * smoothstep(0.7, -0.6, q.y);
    let flick = 0.6 + 0.4 * sin(q.y * 14.0 - t * 7.0 + q.x * 3.0);
    col += mix(vec3<f32>(0.20, 0.80, 0.30), vec3<f32>(1.0, 0.78, 0.25), smoothstep(0.2, -0.6, q.y)) * flame * flick * (0.7 + 0.5 * energy);

    // Wings: three scalloped ribs per side beating slowly.
    let flap = 0.10 * sin(t * 1.6);
    for (var s = 0; s < 2; s = s + 1) {
        let side = f32(s) * 2.0 - 1.0;
        let root = vec2<f32>(0.08 * side, 0.12);
        let tip = vec2<f32>(1.00 * side, 0.52 + flap);
        var w = seg(q, root, tip);
        for (var r = 0; r < 3; r = r + 1) {
            let k = 0.4 + f32(r) * 0.25;
            let anchor = mix(root, tip, k);
            w = min(w, seg(q, anchor, anchor + vec2<f32>(0.05 * side, -0.34 + f32(r) * 0.06)));
        }
        col += vec3<f32>(0.55, 1.0, 0.60) * line(w, 0.008);
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

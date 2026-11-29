#import bevy_pbr::forward_io::VertexOutput

// Reaper (Violet) — A crescent scythe in drifting soul smoke (✦ VENGEANCE).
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
    let violet = vec3<f32>(0.72, 0.36, 1.0);

    var col = vec3<f32>(0.008, 0.004, 0.014);

    // Soul smoke: slow domain-warped bands.
    let w = q + 0.18 * vec2<f32>(sin(q.y * 3.0 + t * 0.6), cos(q.x * 2.6 - t * 0.5));
    let smoke = 0.5 + 0.5 * sin(w.x * 5.0 + w.y * 3.0 + t * 0.4);
    col += vec3<f32>(0.20, 0.07, 0.32) * smoke * exp(-dot(q, q) * 1.2) * (0.6 + 0.4 * energy);

    // Handle, from the blade's heel down to the left.
    let pole = seg(q, vec2<f32>(0.30, 0.42), vec2<f32>(-0.10, -0.74));
    col += vec3<f32>(0.62, 0.48, 0.70) * line(pole, 0.011);

    // Blade: the crescent between two equal circles.
    let outer = length(q - vec2<f32>(-0.10, 0.10)) - 0.52;
    let inner = length(q - vec2<f32>(-0.02, 0.02)) - 0.52;
    let blade = max(outer, -inner);
    let fill = smoothstep(0.01, -0.01, blade);
    col += violet * fill * 0.35;
    col += vec3<f32>(0.92, 0.80, 1.0) * line(blade, 0.008) * (1.0 + 0.5 * energy);

    // Edge glint running along the blade.
    let glint = sin(atan2(q.y - 0.10, q.x + 0.10) * 3.0 - t * 2.0);
    col += vec3<f32>(1.0, 0.92, 1.0) * fill * pow(max(glint, 0.0), 12.0) * 0.8;

    // Rising souls.
    for (var i = 0; i < 9; i = i + 1) {
        let fi = f32(i);
        let seed = vec2<f32>(fi * 7.3, fi * 3.1);
        let x = (hash21(seed) - 0.5) * 2.2 + 0.08 * sin(t * 1.3 + fi);
        let y = fract(hash21(seed + 2.0) + t * 0.07) * 2.2 - 1.1;
        let dp = q - vec2<f32>(x, y);
        col += violet * (0.0005 / (dot(dp, dp) + 0.0007));
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

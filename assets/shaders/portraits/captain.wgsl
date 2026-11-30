#import bevy_pbr::forward_io::VertexOutput

// Captain (Gold) — A rank banner on its pole, three chevrons, waving under the lamp (✦ ARMOR).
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
    let gold = vec3<f32>(1.0, 0.80, 0.36);

    var col = vec3<f32>(0.012, 0.009, 0.005);
    col += vec3<f32>(0.80, 0.56, 0.18) * exp(-dot(q, q) * 2.0) * (0.22 + 0.12 * energy);

    // Pole with a bright finial.
    let pole = seg(q, vec2<f32>(-0.56, -0.72), vec2<f32>(-0.56, 0.66));
    col += gold * line(pole, 0.010) * 1.1;
    let fin = q - vec2<f32>(-0.56, 0.70);
    col += vec3<f32>(1.0, 0.95, 0.75) * (0.0010 / (dot(fin, fin) + 0.0010));

    // The cloth: wave grows away from the pole.
    let k = clamp((q.x + 0.54) / 1.04, 0.0, 1.0);
    let wave = 0.06 * sin(q.x * 4.2 - t * 2.3) * k;
    let top = 0.58 + wave;
    let bottom = 0.00 + wave;
    let in_x = smoothstep(-0.56, -0.54, q.x) * smoothstep(0.52, 0.50, q.x);
    let in_y = smoothstep(bottom - 0.01, bottom + 0.01, q.y) * smoothstep(top + 0.01, top - 0.01, q.y);
    let cloth = in_x * in_y;
    let shade = 0.55 + 0.45 * cos(q.x * 4.2 - t * 2.3);
    col += vec3<f32>(0.42, 0.26, 0.07) * cloth * shade;
    let edge_mask = smoothstep(-0.58, -0.54, q.x) * smoothstep(0.54, 0.50, q.x);
    col += gold * (line(q.y - top, 0.008) + line(q.y - bottom, 0.008)) * edge_mask;
    col += gold * line(seg(q, vec2<f32>(0.52, bottom), vec2<f32>(0.52, top)), 0.008);

    // Three rank chevrons pointing up.
    for (var i = 0; i < 3; i = i + 1) {
        let y0 = 0.44 - f32(i) * 0.13 + wave;
        let d = abs(q.y - (y0 - 0.42 * abs(q.x + 0.02)));
        let m = smoothstep(0.30, 0.26, abs(q.x + 0.02)) * cloth;
        col += vec3<f32>(1.0, 0.90, 0.60) * line(d, 0.010) * m * (0.9 + 0.3 * energy);
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

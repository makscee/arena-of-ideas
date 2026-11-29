#import bevy_pbr::forward_io::VertexOutput

// Wolf (Emerald token) — Two green eyes in the dark under a pale moon.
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

    var col = vec3<f32>(0.004, 0.010, 0.006);
    let mp = q - vec2<f32>(-0.60, 0.48);
    let moon = length(mp) - 0.24;
    col += vec3<f32>(0.75, 0.95, 0.80) * smoothstep(0.01, -0.01, moon) * 0.5;
    col += vec3<f32>(0.35, 0.85, 0.50) * exp(-max(moon, 0.0) * 5.0) * 0.3;

    // Ears: two triangles of a silhouette above the eyes.
    let ears = min(min(seg(q, vec2<f32>(-0.26, 0.06), vec2<f32>(-0.18, 0.34)), seg(q, vec2<f32>(-0.18, 0.34), vec2<f32>(-0.06, 0.10))),
                   min(seg(q, vec2<f32>(0.26, 0.06), vec2<f32>(0.18, 0.34)), seg(q, vec2<f32>(0.18, 0.34), vec2<f32>(0.06, 0.10))));
    col += vec3<f32>(0.30, 0.70, 0.42) * line(ears, 0.006) * 0.8;

    let blink = smoothstep(0.0, 0.06, abs(fract(t * 0.25) - 0.5) - 0.02);
    for (var e = 0; e < 2; e = e + 1) {
        let side = f32(e) * 2.0 - 1.0;
        let ep = (q - vec2<f32>(0.12 * side, -0.06)) * vec2<f32>(1.0, 2.2 / max(blink, 0.05));
        col += vec3<f32>(0.50, 1.0, 0.60) * (0.0016 / (dot(ep, ep) + 0.0012)) * blink * (0.8 + 0.4 * energy);
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

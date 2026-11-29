#import bevy_pbr::forward_io::VertexOutput

// Pack Leader (Emerald/Crimson fusion) — Pack eyes under a moon, the leader's burning red, claws raking twice.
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

    // Moon.
    let mp = q - vec2<f32>(0.72, 0.52);
    let moon = length(mp) - 0.20;
    col += vec3<f32>(0.70, 0.95, 0.75) * smoothstep(0.01, -0.01, moon) * 0.45;
    col += vec3<f32>(0.40, 0.90, 0.55) * exp(-max(moon, 0.0) * 6.0) * 0.30;

    // Three pairs of eyes; the middle pair is the leader's.
    for (var i = 0; i < 3; i = i + 1) {
        let fi = f32(i);
        let centre = vec2<f32>(-0.62 + fi * 0.62, select(-0.10, 0.04, i == 1));
        let blink = smoothstep(0.0, 0.08, abs(fract(t * 0.21 + fi * 0.37) - 0.5) - 0.02);
        let eye_col = select(vec3<f32>(0.45, 1.0, 0.55), vec3<f32>(1.0, 0.30, 0.16), i == 1);
        let size = select(1.0, 1.4, i == 1);
        for (var e = 0; e < 2; e = e + 1) {
            let side = f32(e) * 2.0 - 1.0;
            let ep = (q - centre - vec2<f32>(0.08 * side * size, 0.0)) * vec2<f32>(1.0, 2.4 / max(blink, 0.05));
            col += eye_col * (0.0010 * size / (dot(ep, ep) + 0.0009)) * blink * (0.8 + 0.4 * energy);
        }
    }

    // Claw rakes, two per beat.
    let beat = fract(t * 0.5);
    for (var k = 0; k < 2; k = k + 1) {
        let fk = f32(k);
        let rake = exp(-abs(beat - 0.1 - fk * 0.2) * 14.0);
        for (var c = 0; c < 3; c = c + 1) {
            let off = (f32(c) - 1.0) * 0.09 + fk * 0.05;
            let a = vec2<f32>(-0.30 + off, -0.32);
            let b = vec2<f32>(0.10 + off, -0.78);
            col += vec3<f32>(1.0, 0.42, 0.24) * line(seg(q, a, b), 0.006) * rake;
        }
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

#import bevy_pbr::forward_io::VertexOutput

// Lich (Cobalt/Violet fusion) — A crowned void with cold eyes, frost drifting around it.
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
    let cobalt = vec3<f32>(0.42, 0.70, 1.0);
    let violet = vec3<f32>(0.70, 0.36, 1.0);

    var col = vec3<f32>(0.006, 0.004, 0.014);

    // The void: a violet swirl pulled toward the centre.
    let r = length(q);
    let a = atan2(q.y, q.x);
    let swirl = 0.5 + 0.5 * sin(a * 3.0 + r * 9.0 - t * 1.1);
    col += mix(violet, cobalt, swirl) * swirl * exp(-r * 2.6) * (0.55 + 0.35 * energy);
    col *= 1.0 - 0.75 * smoothstep(0.24, 0.0, r);

    // Crown of five spikes above the void.
    let base_y = 0.26;
    var crown = seg(q, vec2<f32>(-0.34, base_y), vec2<f32>(0.34, base_y));
    for (var i = 0; i < 5; i = i + 1) {
        let x = -0.32 + f32(i) * 0.16;
        let h = select(0.18, 0.30, i == 2);
        let tip = vec2<f32>(x + 0.0, base_y + h);
        crown = min(crown, min(seg(q, vec2<f32>(x - 0.06, base_y), tip), seg(q, vec2<f32>(x + 0.06, base_y), tip)));
    }
    crown = min(crown, seg(q, vec2<f32>(-0.36, base_y - 0.07), vec2<f32>(0.36, base_y - 0.07)));
    crown = min(crown, seg(q, vec2<f32>(-0.36, base_y - 0.07), vec2<f32>(-0.34, base_y)));
    crown = min(crown, seg(q, vec2<f32>(0.36, base_y - 0.07), vec2<f32>(0.34, base_y)));
    col += cobalt * line(crown, 0.008) * 1.2;
    // A cold gem on each spike's tip.
    for (var g = 0; g < 5; g = g + 1) {
        let gx = -0.32 + f32(g) * 0.16;
        let gp = q - vec2<f32>(gx, base_y + select(0.18, 0.30, g == 2));
        col += vec3<f32>(0.70, 0.90, 1.0) * (0.0004 / (dot(gp, gp) + 0.0004));
    }

    // Two cold eyes.
    for (var e = 0; e < 2; e = e + 1) {
        let side = f32(e) * 2.0 - 1.0;
        let ep = (q - vec2<f32>(0.11 * side, 0.06)) * vec2<f32>(1.0, 2.2);
        col += vec3<f32>(0.62, 0.92, 1.0) * (0.0012 / (dot(ep, ep) + 0.0010)) * (0.8 + 0.3 * sin(t * 1.7 + side));
    }

    // Frost sparkles twinkling across the frame.
    for (var s = 0; s < 14; s = s + 1) {
        let fs = f32(s);
        let pos = vec2<f32>((hash21(vec2<f32>(fs, 0.3)) - 0.5) * 2.8, (hash21(vec2<f32>(fs, 5.9)) - 0.5) * 1.8);
        let tw = pow(0.5 + 0.5 * sin(t * 2.0 + fs * 1.9), 8.0);
        let sp = q - pos;
        let star = min(abs(sp.x), abs(sp.y)) + length(sp) * 0.5;
        col += vec3<f32>(0.75, 0.90, 1.0) * line(star, 0.002) * smoothstep(0.08, 0.0, length(sp)) * tw;
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

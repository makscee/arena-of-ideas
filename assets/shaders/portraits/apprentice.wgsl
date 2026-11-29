#import bevy_pbr::forward_io::VertexOutput

// Apprentice (Cobalt) — An open spellbook whose glyphs lift off the page to be learned.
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
    let cobalt = vec3<f32>(0.40, 0.66, 1.0);

    var col = vec3<f32>(0.004, 0.007, 0.016);
    col += vec3<f32>(0.10, 0.22, 0.55) * exp(-dot(q - vec2<f32>(0.0, 0.1), q - vec2<f32>(0.0, 0.1)) * 2.0) * (0.4 + 0.3 * energy);

    // Two pages meeting at a spine, each curving up toward its outer edge.
    let ax = abs(q.x);
    let page_top = -0.30 + 0.10 * ax * ax + 0.06 * (1.0 - ax);
    let page_bot = -0.52 + 0.08 * ax * ax;
    let in_page = smoothstep(0.70, 0.68, ax) * smoothstep(page_bot - 0.01, page_bot + 0.01, q.y) * smoothstep(page_top + 0.01, page_top - 0.01, q.y);
    col += vec3<f32>(0.10, 0.16, 0.32) * in_page;
    let edge = smoothstep(0.72, 0.68, ax);
    col += cobalt * (line(q.y - page_top, 0.007) + line(q.y - page_bot, 0.007)) * edge;
    col += cobalt * line(seg(q, vec2<f32>(0.0, -0.24), vec2<f32>(0.0, -0.52)), 0.007);
    col += cobalt * line(seg(q, vec2<f32>(0.70, -0.18), vec2<f32>(0.70, -0.48)), 0.006) * 0.6;
    col += cobalt * line(seg(q, vec2<f32>(-0.70, -0.18), vec2<f32>(-0.70, -0.48)), 0.006) * 0.6;

    // Text lines on the pages.
    for (var r = 0; r < 3; r = r + 1) {
        let y = -0.36 - f32(r) * 0.045;
        let d = abs(q.y - (y + 0.10 * ax * ax));
        let m = smoothstep(0.62, 0.58, ax) * smoothstep(0.06, 0.10, ax);
        col += cobalt * line(d, 0.003) * m * 0.35;
    }

    // Glyphs rising out of the book, small rotating crosses.
    for (var i = 0; i < 7; i = i + 1) {
        let fi = f32(i);
        let ph = fract(t * 0.18 + fi / 7.0);
        let x = (hash21(vec2<f32>(fi, 1.7)) - 0.5) * 1.0 + 0.10 * sin(t + fi * 2.0);
        let pos = vec2<f32>(x, -0.25 + ph * 1.05);
        let lp = rot2(t * 1.5 + fi) * (q - pos);
        let g = min(seg(lp, vec2<f32>(-0.035, 0.0), vec2<f32>(0.035, 0.0)), seg(lp, vec2<f32>(0.0, -0.035), vec2<f32>(0.0, 0.035)));
        let fade = sin(ph * 3.14159);
        col += vec3<f32>(0.70, 0.88, 1.0) * line(g, 0.005) * fade * (0.9 + 0.5 * energy);
    }

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

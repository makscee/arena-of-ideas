#import bevy_pbr::forward_io::VertexOutput

// Spore (Emerald) — Bioluminescent metaball orbs with cellular inner glow.
// Edit this file while the app is running to hot-reload the portrait live.

struct PortraitUniforms {
    // x = time, y = energy (0..1 on hover/inspect), zw = tilt (-1..1)
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: PortraitUniforms;

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

fn voronoi_edge(x: vec2<f32>) -> f32 {
    let n = floor(x);
    let f = fract(x);
    var md1 = 8.0;
    var md2 = 8.0;
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = vec2<f32>(f32(i), f32(j));
            let o = hash22(n + g);
            let r = g + o - f;
            let d = dot(r, r);
            if (d < md1) {
                md2 = md1;
                md1 = d;
            } else if (d < md2) {
                md2 = d;
            }
        }
    }
    return sqrt(md2) - sqrt(md1);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let tilt = u.params.zw;

    let p0 = (in.uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    let p = p0 + tilt * 0.08;

    var col = vec3<f32>(0.003, 0.012, 0.007);

    // Organic drifting metaball field
    var field = 0.0;
    let offsets = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(-0.34, 0.20),
        vec2<f32>(0.36, -0.18),
        vec2<f32>(0.24, 0.34),
        vec2<f32>(-0.28, -0.32),
        vec2<f32>(0.58, 0.14)
    );
    let weights = array<f32, 6>(0.115, 0.055, 0.058, 0.036, 0.038, 0.026);
    for (var i = 0; i < 6; i = i + 1) {
        let fi = f32(i);
        let drift = vec2<f32>(
            sin(t * (0.7 + fi * 0.13) + fi * 2.1),
            cos(t * (0.6 + fi * 0.17) + fi * 1.5)
        ) * 0.09;
        let d2 = dot(p - (offsets[i] + drift), p - (offsets[i] + drift));
        field += weights[i] / (d2 + 0.012);
    }

    // Soft bioluminescent aura
    col += vec3<f32>(0.04, 0.42, 0.20) * smoothstep(0.45, 2.1, field) * (0.45 + 0.25 * energy);

    // Crisp living spore membrane
    let body = smoothstep(1.25, 1.55, field);
    let rim = smoothstep(1.05, 1.38, field) * (1.0 - smoothstep(1.38, 1.85, field));
    let cell = 1.0 - smoothstep(0.02, 0.11, voronoi_edge(p * 6.5 + vec2<f32>(0.0, -t * 0.2)));

    let inner_col = mix(vec3<f32>(0.015, 0.24, 0.11), vec3<f32>(0.18, 0.90, 0.48), cell * 0.52 + 0.12);
    col = mix(col, inner_col, body * 0.94);
    col += vec3<f32>(0.22, 1.0, 0.52) * rim * (0.95 + 0.45 * energy);

    // Floating tiny bioluminescent pollen motes
    for (var m = 0; m < 10; m = m + 1) {
        let fm = f32(m);
        let mp = vec2<f32>(
            sin(fm * 2.7 + t * 0.45) * 0.95,
            cos(fm * 3.1 - t * 0.38) * 0.68
        );
        let dm = length(p - mp);
        col += vec3<f32>(0.35, 1.0, 0.55) * (0.0005 / (dm * dm + 0.0007));
    }

    col *= smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));

    return vec4<f32>(col, 1.0);
}

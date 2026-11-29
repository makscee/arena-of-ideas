#import bevy_pbr::forward_io::VertexOutput

// Blightbloom (Emerald x Violet — SPORE x HOLLOW)
// Glowing emerald metaball spores with cellular veins blooming over violet void contours.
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
    let p = p0 + tilt * 0.09;
    let r = length(p);

    // 1. Domain-warped violet void contour ribbons (Hollow lineage)
    var q = p * 1.15;
    q += 0.24 * vec2<f32>(
        sin(q.y * 2.8 + t * 0.55),
        cos(q.x * 2.6 - t * 0.48)
    );
    q += 0.14 * vec2<f32>(
        cos(q.y * 5.1 - t * 0.7),
        sin(q.x * 4.8 + t * 0.6)
    );
    let wave_field = length(q) * 6.8 + 0.5 * sin(q.x * 3.0 - q.y * 2.5);
    let contour_d = abs(fract(wave_field - t * 0.22) - 0.5);
    let contour = (0.015 / (contour_d + 0.018)) * smoothstep(1.38, 0.25, r);

    var col = vec3<f32>(0.005, 0.002, 0.010);
    col += vec3<f32>(0.68, 0.18, 1.0) * contour * (0.68 + 0.30 * energy);
    col += vec3<f32>(0.24, 0.03, 0.48) * exp(-r * r * 1.4) * 0.42;

    // 2. Diagonal bioluminescent emerald metaball cluster (Spore lineage)
    let centers = array<vec2<f32>, 6>(
        vec2<f32>(-0.04, -0.02),
        vec2<f32>(-0.22, -0.18),
        vec2<f32>(0.18, 0.18),
        vec2<f32>(0.42, 0.38),
        vec2<f32>(-0.46, -0.34),
        vec2<f32>(0.34, -0.26)
    );
    let weights = array<f32, 6>(0.095, 0.068, 0.068, 0.040, 0.036, 0.024);

    var field = 0.0;
    for (var i = 0; i < 6; i = i + 1) {
        let fi = f32(i);
        let drift = vec2<f32>(
            sin(t * (0.65 + fi * 0.11) + fi * 1.7),
            cos(t * (0.55 + fi * 0.13) + fi * 2.3)
        ) * 0.045;
        let dp = p - (centers[i] + drift);
        field += weights[i] / (dot(dp, dp) + 0.010);
    }

    // Emerald glow halo bleeding onto the violet contours
    col += vec3<f32>(0.02, 0.45, 0.20) * smoothstep(0.65, 2.2, field) * (0.38 + 0.22 * energy);

    // Rich deep-emerald translucent metaball body + bright luminous rim & crisp veins
    let body = smoothstep(1.32, 1.60, field);
    let rim = smoothstep(1.10, 1.42, field) * (1.0 - smoothstep(1.42, 1.90, field));
    let veins = 1.0 - smoothstep(0.02, 0.11, voronoi_edge(p * 8.2 + vec2<f32>(t * 0.12, -t * 0.15)));

    let spore_col = mix(
        vec3<f32>(0.015, 0.24, 0.11),
        vec3<f32>(0.18, 0.92, 0.48),
        veins * 0.52 + clamp((field - 1.55) * 0.18, 0.0, 0.30)
    );
    col = mix(col, spore_col, body * 0.95);
    col += vec3<f32>(0.22, 1.0, 0.52) * rim * (0.95 + 0.45 * energy);

    // Satellite floating micro-orbs
    let orbs = array<vec2<f32>, 3>(
        vec2<f32>(-0.34, 0.26),
        vec2<f32>(0.10, 0.44),
        vec2<f32>(-0.14, -0.46)
    );
    for (var k = 0; k < 3; k = k + 1) {
        let fk = f32(k);
        let op = orbs[k] + vec2<f32>(sin(t * 0.8 + fk), cos(t * 0.7 + fk * 2.0)) * 0.04;
        let d_orb = length(p - op) - 0.075;
        let fill_orb = 1.0 - smoothstep(-0.01, 0.012, d_orb);
        let glow_orb = 0.005 / (abs(d_orb) + 0.008);
        col = mix(col, vec3<f32>(0.14, 0.82, 0.46), fill_orb * 0.9);
        col += vec3<f32>(0.38, 1.0, 0.62) * glow_orb * 0.55;
    }

    col *= smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));

    return vec4<f32>(col, 1.0);
}

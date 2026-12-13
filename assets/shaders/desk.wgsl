#import bevy_pbr::forward_io::VertexOutput

struct DeskUniforms {
    // x = design px per world unit at the desk's depth, y = legacy midline (<0 disables), z = time_secs, w = unused
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: DeskUniforms;

// Keep in step with src/layout.rs
const DESIGN: vec2<f32> = vec2<f32>(1920.0, 1080.0);

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(127.1, 311.7));
    p += dot(p, p + 34.5);
    return fract(p.x * p.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), s.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), s.x),
        s.y
    );
}

fn dust_fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 3; i = i + 1) {
        v += a * value_noise(p);
        p = p * 2.02 + vec2<f32>(19.3, 11.7);
        a *= 0.5;
    }
    return v;
}

fn star4(p: vec2<f32>, center: vec2<f32>, rad: f32) -> f32 {
    let v = abs(p - center);
    let m = max(v.x, v.y);
    let c = min(v.x, v.y);
    let taper = max(0.0, 1.0 - m / rad);
    let arm_w = 0.20 * rad * taper + 0.35;
    let arm = (1.0 - smoothstep(0.0, rad, m)) * (1.0 - smoothstep(arm_w * 0.5, arm_w + 0.65, c));
    let core = 1.0 - smoothstep(rad * 0.14, rad * 0.28, length(v));
    return clamp(max(arm, core), 0.0, 1.0);
}

fn star_dot(p: vec2<f32>, center: vec2<f32>, rad: f32) -> f32 {
    return 1.0 - smoothstep(rad * 0.45, rad + 0.55, length(p - center));
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Design pixels (origin top-left, y down) as seen through the camera.
    let s = in.world_position.xy * u.params.x;
    let d = vec2<f32>(s.x + DESIGN.x * 0.5, DESIGN.y * 0.5 - s.y);
    let uv = d / DESIGN;

    // Approved Blackletter radial ink-blue sky:
    // radial-gradient(ellipse at 42% 34%, #0e1227 0%, #050610 58%, #010204 87%)
    let rel = vec2<f32>((uv.x - 0.42) / 0.58, (uv.y - 0.34) / 0.66);
    let r = length(rel) * 0.70710678;

    let c0 = vec3<f32>(0.0549, 0.0706, 0.1529); // #0e1227
    let c1 = vec3<f32>(0.0196, 0.0235, 0.0627); // #050610
    let c2 = vec3<f32>(0.0039, 0.0078, 0.0157); // #010204

    var col_srgb = select(
        mix(c0, c1, clamp(r / 0.58, 0.0, 1.0)),
        mix(c1, c2, clamp((r - 0.58) / 0.29, 0.0, 1.0)),
        r > 0.58
    );

    // Subtle monochrome film grain / dust noise (matches reference feTurbulence baseFrequency 0.67, opacity 0.07).
    let grain_fine = hash21(floor(d * 0.75)) - 0.5;
    let grain_soft = dust_fbm(d * 0.22) - 0.45;
    let dust = clamp((grain_fine * 0.45 + grain_soft * 0.55) * 0.045 + 0.012, -0.02, 0.055);
    col_srgb = clamp(col_srgb + vec3<f32>(dust), vec3<f32>(0.0), vec3<f32>(1.0));

    // Tiled twinkling starfield (#959ec4 dots & 4-point stars, 211x257 prime pattern tile).
    let tile_size = vec2<f32>(211.0, 257.0);
    let tile_id = floor(d / tile_size);
    let q = d - tile_id * tile_size;
    let phase = hash21(tile_id + vec2<f32>(3.1, 7.7)) * 6.283185;
    let twinkle = 0.76 + 0.24 * sin(u.params.z * 1.1 + phase);

    var star = 0.0;
    star = max(star, star4(q, vec2<f32>(117.0, 55.0), 4.8));
    star = max(star, star4(q, vec2<f32>(21.0, 171.0), 2.7));
    star = max(star, star_dot(q, vec2<f32>(87.0, 214.0), 0.90));
    star = max(star, star_dot(q, vec2<f32>(182.0, 113.0), 0.85));
    star = max(star, star_dot(q, vec2<f32>(40.0, 24.0), 0.85));
    star = max(star, star_dot(q, vec2<f32>(12.0, 81.0), 0.80));
    star = max(star, star_dot(q, vec2<f32>(165.0, 193.0), 0.70));

    let ink_star = vec3<f32>(0.5843, 0.6196, 0.7686); // #959ec4
    col_srgb = mix(col_srgb, ink_star, star * 0.62 * twinkle);

    let col_linear = srgb_to_linear(col_srgb);
    return vec4<f32>(max(col_linear, vec3<f32>(0.0)), 1.0);
}

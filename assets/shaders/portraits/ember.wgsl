#import bevy_pbr::forward_io::VertexOutput

// Ember (Crimson) — Concentric plasma rings, live harmonic flame wave & ember sparks.
// Edit this file while the app is running to hot-reload the portrait live.

struct PortraitUniforms {
    // x = time, y = energy (0..1 on hover/inspect), zw = tilt (-1..1)
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: PortraitUniforms;

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let tilt = u.params.zw;

    let p0 = (in.uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    let p = p0 + tilt * 0.08;
    let r = length(p);
    let ang = atan2(p.y, p.x);

    var col = vec3<f32>(0.012, 0.002, 0.001);

    // Deep molten ember glow
    col += vec3<f32>(0.65, 0.08, 0.02) * exp(-r * r * 1.9) * (0.45 + 0.25 * energy);

    // Concentric pulsing crimson-amber interference rings
    let radii = array<f32, 4>(0.28, 0.46, 0.63, 0.78);
    for (var i = 0; i < 4; i = i + 1) {
        let fi = f32(i);
        let wobble = 0.016 * sin(ang * (3.0 + fi) + t * (1.8 - fi * 0.25) + fi * 1.7);
        let breathe = 0.014 * sin(t * 2.2 - fi * 0.9);
        let d = abs(r - (radii[i] + wobble + breathe));
        let intensity = (1.0 - fi * 0.16) * (0.72 + 0.35 * energy);
        let ring_col = mix(vec3<f32>(1.0, 0.58, 0.14), vec3<f32>(0.92, 0.10, 0.04), fi * 0.32);
        col += ring_col * (0.010 / (d + 0.007)) * intensity;
    }

    // Live harmonic pulse wave sweeping horizontally across the core
    let env = exp(-p.x * p.x * 0.95);
    let wave_y = (0.34 * sin(p.x * 5.2 - t * 3.1) + 0.11 * sin(p.x * 11.0 + t * 4.7)) * env;
    let d_wave = abs(p.y - wave_y);
    let wave_glow = 0.0075 / (d_wave + 0.0055);
    col += vec3<f32>(1.0, 0.76, 0.28) * wave_glow * (0.75 + 0.45 * energy);

    // Second subtle overtone filament
    let wave2_y = 0.22 * sin(p.x * 3.6 + t * 2.1 + 1.2) * env;
    let d_wave2 = abs(p.y - wave2_y);
    col += vec3<f32>(0.95, 0.24, 0.06) * (0.004 / (d_wave2 + 0.006));

    // Floating ember sparks
    for (var s = 0; s < 14; s = s + 1) {
        let fs = f32(s);
        let seed = vec2<f32>(fs * 13.7, fs * 29.3);
        let sx = (hash21(seed) - 0.5) * 2.4 + 0.12 * sin(t * 1.2 + fs);
        let sy = fract(hash21(seed + 7.1) + t * (0.08 + 0.06 * hash21(seed + 3.0))) * 2.0 - 1.0;
        let dp = length(p - vec2<f32>(sx, sy));
        let twinkle = 0.5 + 0.5 * sin(t * 4.0 + fs * 2.3);
        col += vec3<f32>(1.0, 0.64, 0.18) * (0.00045 / (dp * dp + 0.0005)) * twinkle;
    }

    col *= smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));

    return vec4<f32>(col, 1.0);
}

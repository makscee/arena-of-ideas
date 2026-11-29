#import bevy_pbr::forward_io::VertexOutput

// Aegis (Gold) — Radiant sacred-geometry shield halos & orbiting solar arcs.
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

fn sd_hex(p_in: vec2<f32>, r: f32) -> f32 {
    let k = vec3<f32>(-0.8660254, 0.5, 0.57735027);
    var p = abs(p_in);
    p -= 2.0 * min(dot(k.xy, p), 0.0) * k.xy;
    p -= vec2<f32>(clamp(p.x, -k.z * r, k.z * r), r);
    return length(p) * sign(p.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let tilt = u.params.zw;

    // Aspect-corrected centered UV (portrait aperture is ~1.52 : 1)
    let p0 = (in.uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    let p = p0 + tilt * 0.08;
    let r = length(p);
    let ang = atan2(p.y, p.x);

    var col = vec3<f32>(0.010, 0.008, 0.004);

    // Warm golden ambient halo
    let halo = exp(-r * r * 2.2) * (0.28 + 0.14 * energy);
    col += vec3<f32>(0.95, 0.68, 0.22) * halo;

    // Outer segmented astrolabe ring
    let p_rot1 = rot2(t * 0.22 + tilt.x * 0.3) * p;
    let a1 = atan2(p_rot1.y, p_rot1.x);
    let ring1 = abs(r - 0.68);
    let arc_mask = smoothstep(-0.15, 0.25, sin(a1 * 4.0));
    col += vec3<f32>(1.0, 0.80, 0.34) * (0.009 / (ring1 + 0.007)) * (0.45 + 0.55 * arc_mask);

    // Counter-rotating sacred hexagonal ward
    let h1 = abs(sd_hex(rot2(t * 0.16) * p, 0.44));
    let h2 = abs(sd_hex(rot2(-t * 0.16 + 0.5236) * p, 0.44));
    let hex_glow = 0.008 / (h1 + 0.007) + 0.008 / (h2 + 0.007);
    col += vec3<f32>(1.0, 0.84, 0.46) * hex_glow * (0.65 + 0.35 * energy);

    // Inner blazing shield ring with gentle breathing pulse
    let pulse = 0.24 + 0.018 * sin(t * 2.4);
    let inner_ring = abs(r - pulse);
    col += vec3<f32>(1.0, 0.94, 0.72) * (0.011 / (inner_ring + 0.006));

    // Radial solar rays
    let rays = pow(abs(cos(ang * 6.0 - t * 0.35)), 14.0) * exp(-abs(r - 0.48) * 5.0);
    col += vec3<f32>(1.0, 0.78, 0.32) * rays * (0.55 + 0.45 * energy);

    // Crisp core spark
    col += vec3<f32>(1.0, 0.97, 0.86) * exp(-r * r * 38.0) * (0.85 + 0.3 * energy);

    // Soft aperture vignette
    col *= smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));

    return vec4<f32>(col, 1.0);
}

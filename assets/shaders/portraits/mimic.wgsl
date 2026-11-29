#import bevy_pbr::forward_io::VertexOutput

// Mimic (Cobalt) — Rotating SDF prism rings & cyan/cobalt interference arcs: a mind that mirrors.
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

fn sd_octagon(p_in: vec2<f32>, r: f32) -> f32 {
    let k = vec3<f32>(-0.92387953, 0.38268343, 0.41421356);
    var p = abs(p_in);
    p -= 2.0 * min(dot(k.xy, p), 0.0) * k.xy;
    p -= 2.0 * min(dot(vec2<f32>(-k.x, k.y), p), 0.0) * vec2<f32>(-k.x, k.y);
    p -= vec2<f32>(clamp(p.x, -k.z * r, k.z * r), r);
    return length(p) * sign(p.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let tilt = u.params.zw;

    let p0 = (in.uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    let p = p0 + tilt * 0.09;
    let r = length(p);
    let ang = atan2(p.y, p.x);

    var col = vec3<f32>(0.004, 0.008, 0.018);

    // Deep sapphire optical bloom
    col += vec3<f32>(0.06, 0.22, 0.72) * exp(-r * r * 2.1) * (0.42 + 0.2 * energy);

    // Nested counter-rotating SDF octagons (mirror reflection planes)
    let d_oct1 = abs(sd_octagon(rot2(t * 0.18 + tilt.x * 0.25) * p, 0.66));
    let d_oct2 = abs(sd_octagon(rot2(-t * 0.22 + 0.3927 - tilt.y * 0.25) * p, 0.56));
    col += vec3<f32>(0.24, 0.85, 1.0) * (0.010 / (d_oct1 + 0.007)) * (0.8 + 0.35 * energy);
    col += vec3<f32>(0.15, 0.46, 1.0) * (0.008 / (d_oct2 + 0.007));

    // Swirling interference rings inside the prism
    for (var i = 0; i < 5; i = i + 1) {
        let fi = f32(i);
        let off = vec2<f32>(
            cos(t * 0.6 + fi * 1.4),
            sin(t * 0.5 + fi * 1.9)
        ) * (0.035 + 0.02 * energy);
        let d_ring = abs(length(p - off) - (0.24 + fi * 0.105));
        let c = mix(vec3<f32>(0.12, 0.38, 1.0), vec3<f32>(0.36, 0.94, 1.0), fi * 0.22);
        col += c * (0.0055 / (d_ring + 0.006)) * (0.65 + 0.3 * energy);
    }

    // Fine chromatic caustic shimmer along diagonals
    let caustic = pow(abs(sin(ang * 4.0 + r * 6.0 - t * 1.4)), 10.0) * exp(-abs(r - 0.52) * 5.5);
    col += vec3<f32>(0.45, 0.95, 1.0) * caustic * (0.45 + 0.35 * energy);

    // Crisp mirrored dark center aperture
    let core_rim = abs(r - 0.21);
    col += vec3<f32>(0.55, 0.92, 1.0) * (0.006 / (core_rim + 0.005));

    col *= smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));

    return vec4<f32>(col, 1.0);
}

#import bevy_pbr::forward_io::VertexOutput

// Hollow (Violet) — Gravitational void eye with domain-warped ultraviolet contours.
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let tilt = u.params.zw;

    let p0 = (in.uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    let p = p0 + tilt * 0.09;
    let r = length(p);
    let ang = atan2(p.y, p.x);

    var col = vec3<f32>(0.010, 0.004, 0.018);

    // Spiraling warped topographic void contours
    let swirl = rot2(1.4 / (r + 0.35) - t * 0.45) * p;
    let warp = sin(swirl.x * 4.2 + sin(swirl.y * 3.8 + t * 0.7))
             + cos(swirl.y * 4.5 - cos(swirl.x * 3.4 - t * 0.6));
    let lines = abs(fract(r * 5.5 + warp * 0.28 - t * 0.35) - 0.5);
    let contour = (0.016 / (lines + 0.018)) * smoothstep(0.18, 0.42, r) * smoothstep(1.35, 0.35, r);

    let violet_hi = vec3<f32>(0.76, 0.32, 1.0);
    let violet_lo = vec3<f32>(0.36, 0.08, 0.72);
    col += mix(violet_lo, violet_hi, 0.5 + 0.5 * sin(ang * 2.0 + r * 4.0 - t)) * contour * (0.42 + 0.22 * energy);

    // Accretion event-horizon ring
    let horizon = abs(r - (0.30 + 0.012 * sin(ang * 3.0 + t * 2.0)));
    col += vec3<f32>(0.84, 0.45, 1.0) * (0.011 / (horizon + 0.006)) * (0.8 + 0.4 * energy);

    // Pitch-black hollow center (consumes light inside r < 0.27)
    let void_mask = smoothstep(0.24, 0.31, r);
    col *= (0.06 + 0.94 * void_mask);

    col *= smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));

    return vec4<f32>(col, 1.0);
}

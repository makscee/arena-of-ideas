#import bevy_pbr::forward_io::VertexOutput

struct SocketUniforms {
    // xy = mesh size in design px, z = drop highlight (0..1)
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: SocketUniforms;

// Lane footprint in design px (keep in step with src/layout.rs)
const LANE: vec2<f32> = vec2<f32>(224.0, 314.0);

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = u.params.xy;
    let hl = u.params.z;
    // Local design px from the socket centre, y down.
    let p = (in.uv - 0.5) * size;
    let half = max(size * 0.5 - vec2<f32>(5.0), vec2<f32>(20.0));

    let d = sd_rounded_box(p, half, 14.0);
    // Soft dark lip just outside the groove.
    let lip = (1.0 - smoothstep(0.0, 10.0, d)) * smoothstep(-1.0, 1.0, d);
    var alpha = lip * 0.35;
    var col = vec3<f32>(0.0);

    // Recessed floor: darker than the desk, with an inner shadow under the top wall.
    let inside = 1.0 - smoothstep(-1.0, 1.0, d);
    let wall_shadow = smoothstep(-26.0, 0.0, d) * (0.55 + 0.45 * smoothstep(half.y, -half.y, p.y));
    // Semi-opaque so the walnut grain still reads through the groove floor.
    let floor_col = srgb(vec3<f32>(0.028, 0.065, 0.058)) * (1.0 - wall_shadow * 0.6);
    col = mix(col, floor_col, inside);
    alpha = max(alpha, inside * (0.62 + wall_shadow * 0.25));

    // Bottom edge catches the lamp; thin brass hairline around the groove.
    let brass = srgb(vec3<f32>(0.62, 0.50, 0.30));
    let rim = 1.0 - smoothstep(0.4, 1.6, abs(d));
    let rim_lit = 0.22 + 0.36 * smoothstep(-half.y, half.y, p.y);
    col = mix(col, brass, rim * rim_lit);
    alpha = max(alpha, rim * rim_lit);

    // Corner L-brackets, inset from the groove edge.
    let q = abs(p);
    let c = half - vec2<f32>(14.0);
    let arm = 22.0;
    let w = 0.9;
    let h_arm = (1.0 - smoothstep(w, w + 1.0, abs(q.y - c.y))) * step(c.x - arm, q.x) * step(q.x, c.x + w);
    let v_arm = (1.0 - smoothstep(w, w + 1.0, abs(q.x - c.x))) * step(c.y - arm, q.y) * step(q.y, c.y + w);
    let bracket = max(h_arm, v_arm);
    let bracket_col = mix(brass * 0.8, srgb(vec3<f32>(0.95, 0.80, 0.48)), hl);
    let bracket_a = bracket * (0.7 + 0.3 * hl);
    col = mix(col, bracket_col, bracket_a);
    alpha = max(alpha, bracket_a);

    // A stamped, double-line lozenge frames each empty position number.
    let lozenge = abs(q.x + q.y - 62.0);
    let stamp = 1.0 - smoothstep(0.1, 1.45, abs(lozenge - 3.0));
    col = mix(col, brass, stamp * (0.16 + hl * 0.22) * inside);

    // Drop highlight: warm brass glow along the rim and a lifted floor.
    let glow = (1.0 - smoothstep(0.0, 9.0, abs(d))) * hl;
    col = mix(col, srgb(vec3<f32>(0.92, 0.74, 0.40)), glow * 0.85);
    col += srgb(vec3<f32>(0.10, 0.07, 0.03)) * inside * hl;
    alpha = max(alpha, glow);

    // Optional combat fade (`u.params.w`: 0.0 = visible, 1.0 = fully hidden)
    let vis = 1.0 - clamp(u.params.w, 0.0, 1.0);
    alpha *= vis;

    if (alpha < 0.003) {
        discard;
    }
    return vec4<f32>(col, alpha);
}

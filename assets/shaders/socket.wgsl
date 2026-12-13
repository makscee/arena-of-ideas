#import bevy_pbr::forward_io::VertexOutput

struct SocketUniforms {
    // xy = mesh size in design px, z = target/hover highlight (0..1), w = optional fade (0=visible, 1=hidden)
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: SocketUniforms;

fn sd_box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

// Crisp hollow 4-point star ("✧") for empty Blackletter sockets.
fn vacancy_star(p: vec2<f32>, r: f32) -> f32 {
    let ax = max(abs(p.x) / r, 1e-5);
    let ay = max(abs(p.y) / r, 1e-5);
    let a = pow(ax, 0.62) + pow(ay, 0.62);
    // Stroke around a == 1.0, clipped smoothly past the tips.
    let dist_px = abs(a - 1.0) * r * 0.55;
    let ring = 1.0 - smoothstep(0.65, 1.85, dist_px);
    let bound = 1.0 - smoothstep(r * 0.95, r * 1.12, max(abs(p.x), abs(p.y)));
    return ring * bound;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = u.params.xy;
    let hl = clamp(u.params.z, 0.0, 1.0);
    // Local design px from socket center, y down.
    let p = (in.uv - 0.5) * size;
    let half = max(size * 0.5 - vec2<f32>(6.0), vec2<f32>(20.0));

    let d = sd_box(p, half);
    let inside = 1.0 - smoothstep(-0.75, 0.75, d);

    // Approved dark-indigo recessed fill (#0102092e) -> subtle illuminated target (#d3d5ff10 + gold warmth)
    let fill_base = vec3<f32>(0.004, 0.008, 0.035);
    let fill_hl = vec3<f32>(0.24, 0.22, 0.20);
    var col_srgb = mix(fill_base, fill_hl, hl * 0.35);
    var alpha = inside * mix(0.28, 0.34, hl);

    // Subtle hairline border (#929aca32 -> gold #c3b996 on drag/select highlight)
    let hairline = 1.0 - smoothstep(0.35, 1.35, abs(d));
    let hair_col = mix(vec3<f32>(0.573, 0.604, 0.792), vec3<f32>(0.765, 0.725, 0.588), hl);
    let hair_a = hairline * mix(0.24, 0.88, hl);
    col_srgb = mix(col_srgb, hair_col, hair_a);
    alpha = max(alpha, hair_a);

    // Crisp corner L-brackets (#8c92b6b0 -> #fbe2a9 on drag/select highlight)
    let q = abs(p);
    let c = half;
    let arm = clamp(min(half.x, half.y) * 0.20, 16.0, 24.0);
    let bw = 0.85;
    let h_arm = (1.0 - smoothstep(bw, bw + 0.9, abs(q.y - c.y)))
        * step(c.x - arm, q.x)
        * step(q.x, c.x + bw);
    let v_arm = (1.0 - smoothstep(bw, bw + 0.9, abs(q.x - c.x)))
        * step(c.y - arm, q.y)
        * step(q.y, c.y + bw);
    let bracket = max(h_arm, v_arm);
    let bracket_col = mix(vec3<f32>(0.549, 0.573, 0.714), vec3<f32>(0.984, 0.886, 0.663), hl);
    let bracket_a = bracket * mix(0.72, 0.96, hl);
    col_srgb = mix(col_srgb, bracket_col, bracket_a);
    alpha = max(alpha, bracket_a);

    // Subtle outer gold target glow when highlighted
    let glow = (1.0 - smoothstep(0.0, 7.0, abs(d))) * hl;
    let glow_col = vec3<f32>(0.984, 0.886, 0.663); // #fbe2a9
    col_srgb = mix(col_srgb, glow_col, glow * 0.45);
    alpha = max(alpha, glow * 0.55);

    // Subtle ✧ vacancy star at the center of the empty socket
    let star_r = clamp(min(half.x, half.y) * 0.155, 13.0, 19.0);
    let star = vacancy_star(p, star_r);
    let star_col = mix(vec3<f32>(0.667, 0.694, 0.804), vec3<f32>(0.984, 0.886, 0.663), hl);
    let star_a = star * mix(0.56, 0.92, hl);
    col_srgb = mix(col_srgb, star_col, star_a);
    alpha = max(alpha, star_a);

    // Optional fade (u.params.w: 0.0 = visible, 1.0 = fully hidden)
    let vis = 1.0 - clamp(u.params.w, 0.0, 1.0);
    alpha *= vis;

    if (alpha < 0.003) {
        discard;
    }
    return vec4<f32>(srgb_to_linear(col_srgb), alpha);
}

#import bevy_sprite::{
    mesh2d_vertex_output::VertexOutput,
    mesh2d_view_bindings::globals,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint_and_facing: vec4<f32>;

fn disc(p: vec2<f32>, radius: f32, edge: f32) -> f32 {
    return 1.0 - smoothstep(radius - edge, radius + edge, length(p));
}

// The membrane, the ribbons under it and the eye all move in local space.
// A radius of one is the point of contact, independent of this silhouette.
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let tint = tint_and_facing.rgb;
    let facing = tint_and_facing.w;
    let time = globals.time + 1.7 * facing;
    let p = (mesh.uv - vec2(0.5)) * vec2(facing, -1.0) * 3.0;
    let angle = atan2(p.y, p.x + 0.00001);
    let wave = sin(5.0 * angle + 2.4 * time + sin(3.0 * angle - time));
    let ripple = sin(11.0 * angle - 2.8 * time + wave);
    let r = length(p);
    let shell = 0.92 + 0.044 * wave + 0.023 * ripple + 0.025 * sin(time * 3.0);
    let depth = shell - r;
    let edge = max(fwidth(r), 0.003);
    let body = smoothstep(-edge, edge, depth);
    let rim = exp(-24.0 * abs(depth));
    let flow = 0.5 + 0.5 * sin(27.0 * depth + 2.0 * wave + 3.0 * time);
    let ribbons = flow * flow * smoothstep(0.36, 0.96, r);
    let glow = exp(-6.5 * abs(depth)) * (0.34 + 0.11 * ripple);
    var rgb = tint * (0.11 + 0.42 * r * r + 0.48 * ribbons + glow);
    rgb += (tint + vec3(0.38)) * rim;
    rgb += vec3(0.18) * disc((p - vec2(-0.31, 0.52)) * vec2(0.7, 1.5), 0.12, 0.07);

    // Blink and look towards the other creature.
    let blink = smoothstep(0.974, 1.0, cos(1.65 * time));
    let eye = (p - vec2(0.26, 0.055 + 0.034 * sin(2.0 * time)))
        * vec2(1.0, 0.87 / (1.0 - 0.94 * blink));
    let pupil = eye - vec2(0.093, 0.0);
    rgb = mix(rgb, vec3(0.014), disc(eye, 0.37, edge));
    rgb = mix(rgb, vec3(0.97, 0.98, 1.0), disc(eye, 0.31, edge));
    rgb = mix(rgb, 0.42 * tint, disc(pupil, 0.203, edge));
    rgb = mix(rgb, vec3(0.004, 0.006, 0.022), disc(pupil, 0.154, edge));
    rgb = mix(rgb, vec3(1.0), disc(pupil - vec2(0.055, 0.083), 0.05, edge));
    let fade = 1.0 - smoothstep(1.05, 1.45, r);
    return vec4(rgb, clamp(max(body, glow + rim), 0.0, 1.0) * fade);
}

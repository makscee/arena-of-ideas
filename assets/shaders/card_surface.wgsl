#import bevy_pbr::forward_io::VertexOutput

struct CardSurfaceUniforms {
    // xy = tilt (-1..1), z = hover energy (0..1), w = negative dissolve (0..-1) or dual flag
    state: vec4<f32>,
    // x = hit flash (0..1), y = active/awoken gilt (0..1), z = partner/route glow (0..1), w = dim (0..1)
    fx: vec4<f32>,
    // Portrait window UV bounds (u_min, v_min, u_max, v_max) for live 2.5D POM parallax.
    // Disabled when portrait_rect.z <= portrait_rect.x.
    portrait_rect: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: CardSurfaceUniforms;
@group(#{MATERIAL_BIND_GROUP}) @binding(1)
var face_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2)
var face_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3)
var depth_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4)
var depth_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Compute screen-space UV derivatives in uniform control flow for crisp 2x2 supersampling.
    let ddx = dpdx(in.uv);
    let ddy = dpdy(in.uv);
    let dx = ddx * 0.25;
    let dy = ddy * 0.25;

    let tilt = u.state.xy;
    let hover = clamp(u.state.z, 0.0, 1.0);
    let dissolve = clamp(-u.state.w, 0.0, 1.0);

    // Optional live GPU 2.5D Parallax Occlusion Mapping inside the portrait window.
    var sample_uv = in.uv;
    var relief_shade = 1.0;
    var in_chains_card = false;

    let rect = u.portrait_rect;
    let has_pom = rect.z > rect.x && rect.w > rect.y;
    if (has_pom) {
        in_chains_card = true;
        if (in.uv.x >= rect.x && in.uv.x <= rect.z && in.uv.y >= rect.y && in.uv.y <= rect.w) {
            let rect_size = rect.zw - rect.xy;
            let puv = (in.uv - rect.xy) / rect_size;
            let border = min(min(puv.x, 1.0 - puv.x), min(puv.y, 1.0 - puv.y));
            let edge_fade = smoothstep(0.0, 0.065, border);

            // Tilt-driven view parallax raymarch (6 layers + linear refinement).
            let tilt_mag = length(tilt);
            if (tilt_mag > 0.002 && edge_fade > 0.001) {
                let pom_strength = 0.048 * edge_fade;
                let view_shift = vec2<f32>(-tilt.x, tilt.y) * pom_strength;
                let steps = 6;
                let layer_step = 1.0 / f32(steps);
                var cur_layer = 1.0;
                var cur_uv = puv;
                var prev_uv = puv;
                var prev_diff = 0.0;
                var cur_h = textureSampleLevel(depth_texture, depth_sampler, clamp(cur_uv, vec2<f32>(0.004), vec2<f32>(0.996)), 0.0).r;

                for (var i = 0; i < steps; i = i + 1) {
                    if (cur_layer <= cur_h) {
                        break;
                    }
                    prev_uv = cur_uv;
                    prev_diff = cur_layer - cur_h;
                    cur_layer -= layer_step;
                    cur_uv = clamp(puv + view_shift * (1.0 - cur_layer), vec2<f32>(0.004), vec2<f32>(0.996));
                    cur_h = textureSampleLevel(depth_texture, depth_sampler, cur_uv, 0.0).r;
                }
                let after_diff = cur_h - cur_layer;
                let denom = max(after_diff + prev_diff, 0.0001);
                let weight = clamp(after_diff / denom, 0.0, 1.0);
                let final_puv = mix(cur_uv, prev_uv, weight);
                sample_uv = rect.xy + final_puv * rect_size;

                // Subtle live directional relief shading from cached normal map (G = nx, B = ny).
                let d_tex = textureSampleLevel(depth_texture, depth_sampler, final_puv, 0.0);
                let n_xy = (d_tex.gb * 2.0 - 1.0) * 1.15;
                let normal = normalize(vec3<f32>(n_xy.x, n_xy.y, 1.0));
                let light = normalize(vec3<f32>(-tilt.x * 0.85, tilt.y * 0.85, 1.0));
                let ndotl = dot(normal, light);
                let lift_glint = clamp((ndotl - 0.84) * 1.35, -0.09, 0.18) * min(tilt_mag, 1.0);
                relief_shade = 1.0 + lift_glint + (d_tex.r - 0.45) * 0.06 * hover;
            }
        }
    }

    // 2x2 supersampled face lookup keeps fine engraved strokes crisp at 1600x900 and 1920x1080.
    let sample = 0.25 * (
        textureSampleGrad(face_texture, face_sampler, sample_uv - dx - dy, ddx, ddy)
        + textureSampleGrad(face_texture, face_sampler, sample_uv + dx - dy, ddx, ddy)
        + textureSampleGrad(face_texture, face_sampler, sample_uv - dx + dy, ddx, ddy)
        + textureSampleGrad(face_texture, face_sampler, sample_uv + dx + dy, ddx, ddy)
    );
    if (sample.a < 0.02) {
        discard;
    }

    var col = sample.rgb * relief_shade;

    let partner_hint = u.fx.z;
    let dim_amount = clamp(u.fx.w, 0.0, 1.0);
    let edge_d = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));

    // Directional metallic frame sheen (works for both 4x3 Chains cards and Portrait Forge cards).
    var is_frame_metal = false;
    var metal_mask = 1.0;
    if (in_chains_card) {
        let p = in.uv * vec2<f32>(198.0, 278.0);
        let q = abs(p - vec2<f32>(99.0, 139.0)) - vec2<f32>(91.0, 131.0);
        let edge = 8.0 - length(max(q, vec2<f32>(0.0))) - min(max(q.x, q.y), 0.0);
        let outer_rim = edge > 0.5 && edge < 4.5;
        let top_bar = p.y > 41.0 && p.y < 44.5 && p.x > 4.0 && p.x < 194.0;
        let mid_bar = p.y > 154.0 && p.y < 159.5 && p.x > 4.0 && p.x < 194.0;
        // Restrict corner ornament sheen strictly to painted metallic trim pixels
        // (never dark obsidian rule-box background) so tilted/zoomed cards have zero corner box artifact.
        let corner_trim = edge > 0.5 && edge < 9.0 && (p.x < 16.0 || p.x > 182.0) && (p.y < 16.0 || p.y > 262.0);
        let tex_luma = dot(sample.rgb, vec3<f32>(0.299, 0.587, 0.114));
        metal_mask = smoothstep(0.03, 0.14, tex_luma);
        is_frame_metal = outer_rim || top_bar || mid_bar || corner_trim;
    } else {
        let p = in.uv * vec2<f32>(640.0, 796.0);
        let q = abs(p - vec2<f32>(320.0, 398.0)) - vec2<f32>(290.0, 368.0);
        let edge = 30.0 - length(max(q, vec2<f32>(0.0))) - min(max(q.x, q.y), 0.0);
        is_frame_metal = (edge > 1.5 && edge < 7.5)
            || (u.fx.y > 0.5 && edge > 14.0 && edge < 17.0)
            || (p.y > 484.0 && p.y < 490.0 && p.x > 10.0 && p.x < 630.0);
    }

    let tilt_len = min(length(tilt), 1.0);
    if (is_frame_metal && metal_mask > 0.01) {
        let offset = in.uv.x + in.uv.y * 0.65 - 0.825 + dot(tilt, vec2<f32>(0.55, -0.36));
        let shine = exp(-offset * offset * 42.0) * (tilt_len * 0.42 + hover * 0.14) * metal_mask;
        col += (vec3<f32>(1.0) - col) * vec3<f32>(1.0, 0.92, 0.70) * shine;
    }

    // Subtle broad specular gloss across tilted card face (restrained so text stays crisp).
    if (tilt_len > 0.05) {
        let sweep = in.uv.x * 0.85 + in.uv.y * 0.52 - 0.68 + dot(tilt, vec2<f32>(0.42, -0.28));
        let gloss = exp(-sweep * sweep * 18.0) * tilt_len * 0.045;
        col += vec3<f32>(0.98, 0.93, 0.82) * gloss;
    }

    // Active / selected golden gilt perimeter glow (u.fx.y)
    if (u.fx.y > 0.01) {
        let gilt_rim = 1.0 - smoothstep(0.008, 0.036, edge_d);
        col = mix(col, vec3<f32>(0.99, 0.83, 0.44), gilt_rim * 0.48 * clamp(u.fx.y, 0.0, 1.0));
    }

    // Partner / route / target hint glow (u.fx.z)
    if (partner_hint > 0.01) {
        let p_rim = 1.0 - smoothstep(0.006, 0.035, edge_d);
        let hint_col = vec3<f32>(0.96, 0.84, 0.38);
        col = mix(col, hint_col, p_rim * 0.52 * partner_hint);
    }

    // Dimmed / off-route tint (u.fx.w)
    if (dim_amount > 0.01) {
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        col = mix(col, vec3<f32>(luma * 0.46, luma * 0.48, luma * 0.56), dim_amount * 0.70);
    }

    // Restrained archival hit flash: crisp warm ember-gold rim + subtle parchment pulse so
    // portrait & card text stay 100% legible during heavy impacts.
    if (u.fx.x > 0.005) {
        let hit_rim = smoothstep(0.055, 0.008, edge_d);
        col = mix(col, vec3<f32>(1.00, 0.92, 0.76), u.fx.x * 0.09);
        col = mix(col, vec3<f32>(0.98, 0.44, 0.16), u.fx.x * hit_rim * 0.78);
    }

    // Directional 2x2 Bayer dither-dissolve when a combat unit falls
    if (dissolve > 0.01) {
        let cell = floor(in.uv * vec2<f32>(64.0, 90.0));
        let bx = u32(cell.x) & 1u;
        let by = u32(cell.y) & 1u;
        let bayer = f32((bx ^ by) * 2u + by) * 0.25;
        let noise = fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.5453);
        let thresh = (1.0 - in.uv.y) * 0.72 + mix(noise, bayer, 0.45) * 0.28;
        if (thresh < dissolve) {
            discard;
        }
        let burn = 1.0 - smoothstep(0.0, 0.065, thresh - dissolve);
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        col = mix(col, vec3<f32>(luma * 0.62), dissolve * 0.65);
        col = mix(col, vec3<f32>(1.00, 0.58, 0.18), burn * 0.92);
    }

    return vec4<f32>(col, sample.a);
}

#import bevy_pbr::forward_io::VertexOutput

struct CardSurfaceUniforms {
    // xy = tilt (-1..1), z = hover energy (0..1), w = is_dual (0 or 1)
    state: vec4<f32>,
    // x = hit flash (0..1), y = awoken gilt (0 or 1), z = partner hint glow (0..1), w = unused
    fx: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: CardSurfaceUniforms;
@group(#{MATERIAL_BIND_GROUP}) @binding(1)
var face_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2)
var face_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let sample = textureSample(face_texture, face_sampler, in.uv);
    if (sample.a < 0.01) {
        discard;
    }

    var col = sample.rgb;

    // Subtle directional paper shading as the card tilts
    let tilt = u.state.xy;
    let _energy = u.state.z;
    let _is_dual = u.state.w;
    let awoken = u.fx.y;
    let partner_hint = u.fx.z;

    // Soft overhead studio key light reacting to tilt
    let light_dir = normalize(vec3<f32>(-0.28 + tilt.x * 0.55, 0.35 - tilt.y * 0.55, 1.0));
    let normal = normalize(vec3<f32>(tilt.x * 0.35, -tilt.y * 0.35, 1.0));
    let diffuse = 0.88 + 0.16 * clamp(dot(normal, light_dir), 0.0, 1.0);
    col *= diffuse;

    // Edge distance in UV space for crisp gilt Awoken rim and partner-hint outline
    let edge_d = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));

    // Awoken / Golden (★) metallic foil treatment: warm burnished-gold border rim +
    // tilt-reactive diagonal specular foil sheen (keeps parchment idea box crisp & readable)
    if (awoken > 0.01) {
        let rim = smoothstep(0.062, 0.010, edge_d);
        let top_crest = smoothstep(0.14, 0.02, in.uv.y) * smoothstep(0.45, 0.0, abs(in.uv.x - 0.5));
        let gold_col = vec3<f32>(0.99, 0.80, 0.30);
        let gold_hi = vec3<f32>(1.00, 0.93, 0.64);
        // Diagonal metallic sheen sweeping across the border & top half with tilt/time phase
        let phase = u.fx.w;
        let sheen_coord = in.uv.x * 0.85 + in.uv.y * 0.55 - 0.70 + tilt.x * 0.35 - tilt.y * 0.25 + sin(phase * 1.4) * 0.22;
        let foil_band = exp(-pow(sheen_coord * 5.2, 2.0));
        let in_parchment = step(0.11, in.uv.x) * step(in.uv.x, 0.89) * step(0.62, in.uv.y) * step(in.uv.y, 0.91);
        let foil_mask = mix(1.0, 0.14, in_parchment);
        col = mix(col, gold_col, rim * 0.68 * awoken);
        col += gold_hi * (foil_band * 0.22 * foil_mask + top_crest * 0.16) * awoken;
    }

    // Fusion partner hint glow: crisp amber-cyan perimeter highlight in Shop / Hand / Board
    if (partner_hint > 0.01) {
        let p_rim = smoothstep(0.068, 0.014, edge_d);
        let hint_col = vec3<f32>(0.96, 0.84, 0.38);
        col = mix(col, hint_col, p_rim * 0.52 * partner_hint);
    }

    // Hit flash: crisp burnt-ember rim + subtle impact tint so portrait & text stay legible on strike
    let hit_rim = smoothstep(0.14, 0.01, edge_d);
    let hit_tint = u.fx.x * (0.14 + 0.36 * hit_rim);
    col = mix(col, vec3<f32>(0.98, 0.34, 0.09), hit_tint);

    return vec4<f32>(col, sample.a);
}

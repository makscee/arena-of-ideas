#import bevy_pbr::mesh_view_bindings::globals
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
    // Grid cards shrink by 3–5x on the table. Integrate the fine engraved
    // strokes and dither across the pixel instead of sampling one texel.
    let dx = dpdx(in.uv) * 0.25;
    let dy = dpdy(in.uv) * 0.25;
    let sample = 0.25 * (
        textureSample(face_texture, face_sampler, in.uv - dx - dy)
        + textureSample(face_texture, face_sampler, in.uv + dx - dy)
        + textureSample(face_texture, face_sampler, in.uv - dx + dy)
        + textureSample(face_texture, face_sampler, in.uv + dx + dy)
    );
    if (sample.a < 0.01) {
        discard;
    }

    var col = sample.rgb;

    // Subtle directional paper shading as the card tilts
    let tilt = u.state.xy;
    let _energy = u.state.z;
    // Negative state.w carries death dissolve progress (0..1); positive state.w stays reserved for legacy is_dual
    let dissolve = clamp(-u.state.w, 0.0, 1.0);
    let awoken = u.fx.y;
    let partner_hint = u.fx.z;

    // Soft overhead studio key light reacting to tilt
    let light_dir = normalize(vec3<f32>(-0.28 + tilt.x * 0.55, 0.35 - tilt.y * 0.55, 1.0));
    let normal = normalize(vec3<f32>(tilt.x * 0.35, -tilt.y * 0.35, 1.0));
    let diffuse = 0.88 + 0.16 * clamp(dot(normal, light_dir), 0.0, 1.0);
    col *= diffuse;

    // Edge distance in UV space for crisp gilt Awoken rim and partner-hint outline
    let edge_d = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));

    // A single diagonal pass every 5.2s. Screen blend keeps bright ink bright.
    // The material only enables this for revealed Golden cards.
    if (awoken > 0.01) {
        let phase = fract(globals.time / 5.2);
        let sweep = mix(-0.4, 2.0, smoothstep(0.55, 0.90, phase));
        let offset = in.uv.x + in.uv.y * 0.65 + tilt.x * 0.12 - sweep;
        let band = exp(-offset * offset * 70.0);
        let mask = max(1.0 - smoothstep(0.59, 0.614, in.uv.y),
                       1.0 - smoothstep(0.02, 0.04, edge_d));
        let shine = vec3<f32>(1.0, 0.87, 0.47) * (0.15 * band * mask * awoken);
        col += (vec3<f32>(1.0) - col) * shine;
    }

    // Fusion partner hint glow: crisp amber-cyan perimeter highlight in Shop / Hand / Board
    if (partner_hint > 0.01) {
        let p_rim = 1.0 - smoothstep(0.006, 0.035, edge_d);
        let hint_col = vec3<f32>(0.96, 0.84, 0.38);
        col = mix(col, hint_col, p_rim * 0.52 * partner_hint);
    }

    // Restrained archival hit flash: crisp 4% warm ember-gold rim + subtle 7% parchment pulse so
    // portrait & card text stay 100% legible during heavy Clash impacts!
    let hit_rim = smoothstep(0.055, 0.008, edge_d);
    col = mix(col, vec3<f32>(1.00, 0.92, 0.76), u.fx.x * 0.075);
    col = mix(col, vec3<f32>(0.96, 0.42, 0.16), u.fx.x * hit_rim * 0.72);

    // Directional 2x2 Bayer dither-dissolve when a combat unit falls (clear upward burn front + ember seam!)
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
        // Crisp narrow glowing ember combustion seam right along the dissolving frontier
        let burn = 1.0 - smoothstep(0.0, 0.065, thresh - dissolve);
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        col = mix(col, vec3<f32>(luma * 0.62), dissolve * 0.65);
        col = mix(col, vec3<f32>(1.00, 0.58, 0.18), burn * 0.92);
    }

    return vec4<f32>(col, sample.a);
}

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

    let tilt = u.state.xy;
    let dissolve = clamp(-u.state.w, 0.0, 1.0);
    let partner_hint = u.fx.z;
    let edge_d = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));

    // Blackletter outer rule, Golden keyline and horizontal rule only.
    let p = in.uv * vec2<f32>(640., 796.);
    let q = abs(p - vec2<f32>(320.,398.)) - vec2<f32>(290.,368.);
    let edge = 30. - length(max(q, vec2<f32>(0.))) - min(max(q.x,q.y),0.);
    let line = (edge > 1.5 && edge < 7.5) || (u.fx.y > 0.5 && edge > 14. && edge < 17.) ||
        (p.y > 484. && p.y < 490. && p.x > 10. && p.x < 630.);
    if (line) {
        let offset = in.uv.x + in.uv.y * 0.65 - 0.825 + dot(tilt,vec2<f32>(0.53,-0.34));
        let shine = exp(-offset*offset*46.) * min(length(tilt),1.) * 0.32;
        col += (vec3<f32>(1.) - col) * vec3<f32>(1.,0.91,0.68) * shine;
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

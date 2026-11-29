#import bevy_pbr::forward_io::VertexOutput

struct CardSurfaceUniforms {
    // xy = tilt (-1..1), z = hover energy (0..1), w = is_dual (0 or 1)
    state: vec4<f32>,
    // x = hit flash (0..1)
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

    // Subtle directional paper shading + satin metallic sheen sweeping across the card as it tilts
    let tilt = u.state.xy;
    let energy = u.state.z;
    let is_dual = u.state.w;

    // Soft overhead studio key light reacting to tilt
    let light_dir = normalize(vec3<f32>(-0.28 + tilt.x * 0.55, 0.35 - tilt.y * 0.55, 1.0));
    let normal = normalize(vec3<f32>(tilt.x * 0.35, -tilt.y * 0.35, 1.0));
    let diffuse = 0.88 + 0.16 * clamp(dot(normal, light_dir), 0.0, 1.0);
    col *= diffuse;

    // Diagonal satin foil glint that glides across the frame and brass lines on tilt
    let sweep_pos = (in.uv.x * 0.72 + in.uv.y * 0.42) - (tilt.x * 0.48 - tilt.y * 0.32);
    let band = exp(-pow((sweep_pos - 0.56) * 5.2, 2.0));
    let glint_strength = (0.045 + 0.075 * energy) * (1.0 + 0.45 * is_dual);
    let tint = mix(vec3<f32>(1.0, 0.96, 0.86), vec3<f32>(1.0, 0.92, 0.72), is_dual);
    col += tint * band * glint_strength;

    // Hit flash: a burnt-ember wash that fades out after a strike lands
    col = mix(col, vec3<f32>(0.95, 0.32, 0.08), u.fx.x * 0.45);

    return vec4<f32>(col, sample.a);
}

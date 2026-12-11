#import bevy_pbr::forward_io::VertexOutput

struct DeskUniforms {
    // x = design px per world unit at the desk's depth, yzw = unused
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: DeskUniforms;

// Keep in step with src/layout.rs
const DESIGN: vec2<f32> = vec2<f32>(1920.0, 1080.0);
const MID_Y: f32 = 501.0;

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(127.1, 311.7));
    p += dot(p, p + 34.5);
    return fract(p.x * p.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), s.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), s.x),
        s.y
    );
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        v += a * noise(p);
        p = p * 2.03 + vec2<f32>(13.1, 7.7);
        a *= 0.5;
    }
    return v;
}

fn srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Design pixels (origin top-left, y down) as seen through the camera.
    let s = in.world_position.xy * u.params.x;
    let d = vec2<f32>(s.x + DESIGN.x * 0.5, DESIGN.y * 0.5 - s.y);

    // Walnut: long horizontal grain, warped by slow figure, with fine pores.
    let figure = fbm(vec2<f32>(d.x * 0.0012, d.y * 0.006));
    let grain = fbm(vec2<f32>(d.x * 0.0022 + figure * 0.8, d.y * 0.055 + figure * 3.2));
    let streak = 0.5 + 0.5 * sin(d.y * 0.11 + figure * 9.0 + grain * 7.0);
    let pores = (hash21(floor(d * vec2<f32>(0.35, 1.4))) - 0.5) * 0.05;
    let wood_dark = srgb(vec3<f32>(0.060, 0.040, 0.028));
    let wood_lit = srgb(vec3<f32>(0.150, 0.098, 0.064));
    var col = mix(wood_dark, wood_lit, clamp(grain * 0.75 + streak * 0.35 - 0.12, 0.0, 1.0));
    col *= 1.0 + pores;

    // Top-centre lamp: a warm pool over the board, falling off into the corners.
    let lp = (d - vec2<f32>(960.0, 260.0)) / vec2<f32>(1050.0, 760.0);
    let lamp = exp(-dot(lp, lp) * 1.6);
    col *= 0.32 + 1.05 * lamp;
    col += srgb(vec3<f32>(0.05, 0.03, 0.012)) * lamp * 0.25;

    // Paired baize mats with clipped corners, stamped foil and a fine woven nap.
    // The mirrored local coordinates follow the two 700px wings of the grid.
    if (u.params.y < 0.0) {
        let local = vec2<f32>(abs(d.x - 960.0) - 580.0, d.y - 543.0);
        let edge = abs(local) - vec2<f32>(345.0, 469.0);
        let dist = max(max(edge.x, edge.y), (edge.x + edge.y + 24.0) * 0.7071);
        let nap = hash21(floor(d * 1.5));
        let felt = srgb(vec3<f32>(0.085, 0.172, 0.157)) *
            (0.53 + 0.5 * lamp + nap * 0.23 + figure * 0.12);
        col = mix(col * 1.65, felt, 1.0 - smoothstep(-1.0, 1.0, dist));
        let foil = srgb(vec3<f32>(0.71, 0.55, 0.31)) * (0.63 + nap * 0.37);
        let rim = min(abs(dist + 2.0), abs(dist + 8.0) + 0.55);
        col = mix(col, foil, (1.0 - smoothstep(0.35, 1.65, rim)) * 0.72);
        // Engraved rules either side of the title, finished with diamond tips.
        let rule = abs(local.y + 441.0);
        let x = abs(local.x);
        let tip = abs(x - 234.0) + rule;
        let line = (1.0 - smoothstep(0.0, 1.35, rule)) * step(234.0, x) * step(x, 309.0);
        col = mix(col, foil, max(line, 1.0 - smoothstep(4.0, 5.5, tip)));
    }

    // Optional brass midline (disabled when u.params.y < 0.0 for the 3-column side-by-side layout).
    if (u.params.y >= 0.0) {
        let mid_y = select(u.params.y, MID_Y, u.params.y <= 0.0);
        let along = 1.0 - smoothstep(560.0, 660.0, abs(d.x - 960.0));
        let line = (1.0 - smoothstep(0.4, 1.4, abs(d.y - mid_y))) * along;
        let brass = srgb(vec3<f32>(0.62, 0.50, 0.30));
        col = mix(col, brass, line * 0.38);
        let dd = abs(d.x - 960.0) + abs(d.y - mid_y);
        col = mix(col, srgb(vec3<f32>(0.16, 0.12, 0.08)), 1.0 - smoothstep(6.0, 7.2, dd));
        col = mix(col, brass, (1.0 - smoothstep(0.6, 1.6, abs(dd - 6.6))) * 0.7);
    }

    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}

#import bevy_sprite::{
    mesh2d_vertex_output::VertexOutput,
}

// SPIRIT_UNIFORMS_START
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint_and_facing: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> knobs: array<vec4<f32>, 64>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> focus: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> strike: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> frame_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> status_a: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> status_b: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> accent: vec4<f32>;
// SPIRIT_UNIFORMS_END

fn turn(p: vec2<f32>, a: f32) -> vec2<f32> {
    let v = vec2(cos(a), sin(a));
    return vec2(dot(p, v), dot(p, vec2(-v.y, v.x)));
}

fn polar(p: vec2<f32>) -> f32 {
    return atan2(p.y, p.x + 0.00001);
}

fn oval(p: vec2<f32>, x: f32, y: f32) -> f32 {
    let radii = max(abs(vec2(x, y)), vec2(0.001));
    let q = p / radii;
    let k = length(q);
    let scale = k / max(length(q / radii), 0.0001);
    let nearest_box = length(max(abs(p)-radii,vec2(0.0)));
    let distance = (k - 1.0)*max(scale,min(radii.x,radii.y));
    return select(distance, max(distance, nearest_box), k > 1.0);
}

fn tile(p: vec2<f32>, width: f32, height: f32) -> f32 {
    let q = abs(p) - abs(vec2(width, height));
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);
}

fn diamond(p: vec2<f32>, width: f32, height: f32) -> f32 {
    let size = max(abs(vec2(width, height)), vec2(0.001));
    // Measure to the segment, including its tips. An infinite edge gives
    // the glow a long spike beyond each corner.
    let edge = vec2(-size.x, size.y);
    let q = abs(p) - vec2(size.x, 0.0);
    let nearest = edge * clamp(dot(q, edge) / dot(edge, edge), 0.0, 1.0);
    let outside = dot(q, size.yx) >= 0.0;
    return select(-1.0, 1.0, outside) * length(q - nearest);
}

// A flat surface occludes light only where it actually covers the pixel.
// Carry the nearest lit contour independently, even across a gap in a join.
struct Finish {
    d: f32,
    tint: vec3<f32>,
    light: f32,
    phase: f32,
}

struct Form {
    d: f32,
    eye: vec2<f32>,
    tint: vec3<f32>,
    lit: bool,
    effect: Finish,
    selected: f32,
    coverage: f32, // Negative uses the normal antialiased distance field.
}

fn solid(d: f32) -> Form {
    let tint = tint_and_facing.rgb;
    return Form(d, vec2(1000.0), tint, false, Finish(d, tint, -1.0, 0.0), 0.0, -1.0);
}

// 2024 sdf_shape.wgsl measured distance in doubled mesh coordinates.
// With zero padding the mesh clips the outer half of the stroke and glow.
fn outline(shape: Form, thickness: f32) -> Form {
    var part = shape;
    let width = max(thickness, 0.0) * 0.03;
    let depth = -2.0 * shape.d;
    let glow = 0.1 * (1.0 - smoothstep(width, width + 0.1, depth));
    part.coverage = select(0.0, select(glow, 1.0, depth < width), depth >= 0.0);
    part.d = max(shape.d, -shape.d - width * 0.5);
    return part;
}

fn grad_step(e0: f32, e1: f32, x: f32) -> f32 {
    let span = e1 - e0;
    let t = select(
        clamp((x - e0) / span, 0.0, 1.0),
        select(0.0, 1.0, x >= e0),
        abs(span) < 0.00001
    );
    return t * t * (3.0 - 2.0 * t);
}

fn srgb_channel(c: f32) -> f32 {
    let x = clamp(c, 0.0, 1.0);
    return select(pow((x + 0.055) / 1.055, 2.4), x / 12.92, x <= 0.04045);
}

fn even_f(x: f32) -> f32 {
    return select(0.0, 1.0, (i32(x) % 2) == 0);
}

fn eq_f(a: f32, b: f32) -> f32 {
    return select(0.0, 1.0, abs(a - b) < 0.0001);
}

fn hash_f(seed: f32) -> f32 {
    var x = bitcast<u32>(i32(floor(seed + 0.5)));
    x = ((x >> 16u) ^ x) * 0x45d9f3bu;
    x = ((x >> 16u) ^ x) * 0x45d9f3bu;
    x = (x >> 16u) ^ x;
    return f32(x & 0x00ffffffu) / 16777216.0;
}

// The old circle mesh spans two radii, while rectangles use full side lengths.
// Preserve the old padding clip, signed thickness and per-copy transparency.
fn original_ink(shape: Form, thickness: f32, padding: f32, alpha: f32, factor: f32, filled: f32) -> Form {
    var part = shape;
    let d = shape.d * factor;
    let width = thickness * 0.03;
    let glow = 0.1 * (1.0 - smoothstep(width, width + 0.1, abs(d)));
    let inside = select(abs(d) < width, d < 0.0, filled > 0.5);
    part.coverage = select(0.0, select(glow, 1.0, inside) * clamp(alpha, 0.0, 1.0), d <= padding);
    if filled < 0.5 { part.d = (abs(d) - width) / factor; }
    return part;
}

fn paint_rgba(color: vec4<f32>, shape: Form) -> Form {
    var part = shape;
    part.tint = clamp(color.rgb, vec3(0.0), vec3(1.0));
    part.effect.tint = part.tint;
    if part.coverage >= 0.0 {
        part.coverage *= clamp(color.a, 0.0, 1.0);
    }
    return part;
}

fn linear_gradient(
    p: vec2<f32>,
    shape: Form,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    p1: f32,
    p2: f32,
    c1: vec4<f32>,
    c2: vec4<f32>,
    factor: f32,
) -> Form {
    let uv = vec2(p.x, -p.y) * factor;
    let a = vec2(x1, y1);
    let b = vec2(x2, y2);
    let ab = b - a;
    let denom = dot(ab, ab);
    let raw = select(0.0, clamp(dot(uv - a, ab) / denom, 0.0, 1.0), denom > 0.000001);
    let t = grad_step(p1, p2, raw);
    return paint_rgba(mix(c1, c2, t), shape);
}

fn radial_gradient(
    p: vec2<f32>,
    shape: Form,
    cx: f32,
    cy: f32,
    radius: f32,
    p1: f32,
    p2: f32,
    c1: vec4<f32>,
    c2: vec4<f32>,
    factor: f32,
) -> Form {
    let uv = vec2(p.x, -p.y) * factor;
    let raw = select(1.0, clamp(length(vec2(cx, cy) - uv) / radius, 0.0, 1.0), abs(radius) > 0.000001);
    let t = grad_step(p1, p2, raw);
    return paint_rgba(mix(c1, c2, t), shape);
}

fn clip_form(inside: bool, shape: Form) -> Form {
    var part = shape;
    if !inside {
        part.coverage = 0.0;
        part.d = 10000.0;
    }
    return part;
}

// 2024 Curve: CubicBezier([0, (0, c), delta + (0, c), delta]) sampled at 30 vertices.
fn original_curve(
    p: vec2<f32>,
    dx: f32,
    dy: f32,
    curvature: f32,
    thickness: f32,
    aa: f32,
    alpha: f32,
) -> Form {
    let hw = abs(thickness) * 0.05;
    let delta = vec2(dx, dy);
    let min_x = min(0.0, dx) - hw - 0.01;
    let max_x = max(0.0, dx) + hw + 0.01;
    let arch = 0.75 * curvature;
    let min_y = min(min(0.0, dy), min(0.0, dy) + arch) - hw - 0.01;
    let max_y = max(max(0.0, dy), max(0.0, dy) + arch) + hw + 0.01;
    var part = solid(10000.0);
    part.coverage = 0.0;
    if p.x < min_x || p.x > max_x || p.y < min_y || p.y > max_y || hw <= 0.00001 {
        return part;
    }
    var best_sq = 1e9;
    var prev = vec2(0.0, 0.0);
    for (var k = 1; k < 30; k += 1) {
        let u = f32(k) / 30.0;
        let s = u * u * (3.0 - 2.0 * u);
        let curr = delta * s + vec2(0.0, 3.0 * u * (1.0 - u) * curvature);
        let seg = curr - prev;
        let seg_len_sq = dot(seg, seg);
        let proj = select(0.0, clamp(dot(p - prev, seg) / seg_len_sq, 0.0, 1.0), seg_len_sq > 1e-8);
        let diff = p - (prev + seg * proj);
        best_sq = min(best_sq, dot(diff, diff));
        prev = curr;
    }
    let dist = sqrt(best_sq);
    let r = dist / hw;
    let v = grad_step(1.0, 1.0 - clamp(aa, 0.0, 1.0), r);
    part.d = dist - hw;
    part.coverage = v * clamp(alpha, 0.0, 1.0);
    return part;
}

fn visible_if(valid: bool, shape: Form) -> Form {
    if !valid { return solid(10000.0); }
    return shape;
}

fn highlight(shape: Form, id: f32, copy: f32) -> Form {
    var part = shape;
    if focus.x == id && (focus.z < 0.0 || focus.z == copy) { part.selected = 1.0; }
    return part;
}

fn surface(light: f32, phase: f32, shape: Form) -> Form {
    return Form(shape.d, shape.eye, shape.tint, light >= 0.0, Finish(shape.d, shape.tint, light, phase), shape.selected, shape.coverage);
}

fn paint(color: vec3<f32>, shape: Form) -> Form {
    var part = shape;
    part.tint = clamp(color, vec3(0.0), vec3(1.0));
    part.effect.tint = part.tint;
    return part;
}

fn rescale(shape: Form, k: f32) -> Form {
    var part = shape;
    part.d *= k;
    part.effect.d *= k;
    return part;
}

fn combine(a: Form, b: Form) -> Form {
    if a.d > 9000.0 && a.coverage < 0.0 { return b; }
    if b.d > 9000.0 && b.coverage < 0.0 { return a; }
    var part = a;
    if b.d < a.d { part = b; }
    // Porter-Duff source-over compositing for 2024 alpha-covered layers and copies.
    if a.coverage >= 0.0 && b.coverage >= 0.0 {
        let out_a = b.coverage + a.coverage * (1.0 - b.coverage);
        part.tint = select(
            part.tint,
            (b.tint * b.coverage + a.tint * a.coverage * (1.0 - b.coverage)) / max(out_a, 0.00001),
            out_a > 0.00001
        );
        part.effect.tint = part.tint;
        part.coverage = out_a;
        part.selected = max(a.selected, b.selected);
    }
    if !part.lit {
        part.effect = a.effect;
        if a.effect.light < 0.0 || (b.effect.light >= 0.0 && b.effect.d < a.effect.d) {
            part.effect = b.effect;
        }
    }
    if length(b.eye) < 1.0 { part.selected = b.selected; }
    if length(a.eye) < 1.0 { part.selected = a.selected; }
    part.eye = select(a.eye, b.eye, dot(a.eye,a.eye) > dot(b.eye,b.eye));
    return part;
}

fn subtract_shape(a: Form, b: Form) -> Form {
    var part = a;
    part.d = max(a.d, -b.d);
    part.effect.d = max(a.effect.d, -b.d);
    return part;
}

fn join_soft(a: Form, b: Form, k: f32) -> Form {
    let h = max(0.0, k - abs(a.d-b.d));
    let offset = 0.25 * h * h / max(k, 0.0001);
    var part = combine(a,b);
    if part.lit { part.effect.d -= offset; }
    part.d -= offset;
    return part;
}

// Arc runs from a straight row to a full wheel, in turns.
fn fan_point(p: vec2<f32>, index: f32, count: f32, spread: f32, arc: f32) -> vec2<f32> {
    let offset = index - (count - 1.0)*0.5;
    let q = turn(p, 6.283185 * arc * offset/count);
    return q - vec2(spread * offset * (1.0-arc), -spread * arc);
}

fn sway_point(p: vec2<f32>, t: f32, index: f32, bend: f32, speed: f32) -> vec2<f32> {
    return p + vec2(bend*p.y*sin(4.5*p.y + speed*t + index), 0.0);
}

fn arm(p: vec2<f32>, index: f32, reach: f32, width: f32, bend: f32) -> f32 {
    let len = clamp(reach, 0.01, 2.4);
    let u = clamp(p.x / len, 0.0, 1.0);
    let phase = 0.73*index;
    let spine = bend*u*(0.6*sin(5.65*u-phase) + 0.4*sin(2.42*u+0.64*phase));
    let thickness = clamp(abs(width), 0.001, 0.4)*(1.12-0.97*u);
    return length(p - vec2(u*len, spine)) - thickness*(0.93+0.07*sin(33.0*u));
}

fn leaf(p: vec2<f32>, index: f32, reach: f32, width: f32) -> f32 {
    let len = max(0.01,reach);
    let u = clamp(p.x / len,0.0,1.0);
    let phase = index*0.5;
    let y = p.y-width*0.4*sin(u*4.0+phase)*u;
    let w = abs(width)*pow(max(0.0,sin(u*3.141593)),0.73)*(0.91+0.12*sin(1.6*phase));
    return max(abs(y)-w, max(-p.x,p.x-len));
}

fn iris(p: vec2<f32>, t: f32, radius: f32) -> Form {
    let r = max(0.001, abs(radius));
    let blink = smoothstep(0.974, 1.0, cos(1.65*t));
    let local = (p / r - vec2(0.0, 0.09*sin(2.0*t))) * vec2(1.0, 0.91 / (1.0 - 0.94*blink));
    var part = solid((length(local)-1.0)*r);
    part.eye = local;
    return part;
}

fn grain(p: vec2<f32>) -> f32 {
    let h = fract(vec3(p.x,p.y,p.x) * vec3(0.1031,0.103,0.0973));
    let v = h + dot(h, h.yzx + vec3(33.33));
    return fract((v.x+v.y)*v.z);
}

fn noise_field(point: vec2<f32>) -> f32 {
    var p = point;
    var sum = 0.0;
    var weight = 0.55;
    for (var octave=0; octave<4; octave++){
        let cell = floor(p);
        let f = smoothstep(vec2(0.0),vec2(1.0),fract(p));
        let lo = mix(grain(cell),grain(cell+vec2(1.0,0.0)),f.x);
        let hi = mix(grain(cell+vec2(0.0,1.0)),grain(cell+vec2(1.0)),f.x);
        sum += weight*(2.0*mix(lo,hi,f.y)-1.0);
        weight *= 0.5;
        p = turn(p,-0.73)*2.08 + vec2(17.1);
    }
    return sum;
}

fn warp(p: vec2<f32>, t: f32, strength: f32, frequency: f32) -> vec2<f32> {
    let q = p*frequency + t*vec2(0.13,-0.24);
    return p + strength*vec2(noise_field(q),noise_field(q+vec2(7.61)));
}

// 2024 noisy_bevy 0.7.0 simplex FBM (MIT License: Ian McEwan, Stefan Gustavson, Munrocket, Johan Helsing).
fn permute_3_(x: vec3<f32>) -> vec3<f32> {
    return (((x * 34.0) + 1.0) * x) % vec3(289.0);
}

fn simplex_noise_2d(v: vec2<f32>) -> f32 {
    let C = vec4(
        0.211324865405187,
        0.366025403784439,
        -0.577350269189626,
        0.024390243902439
    );
    var i = floor(v + dot(v, C.yy));
    let x0 = v - i + dot(i, C.xx);
    let i1 = select(vec2(0.0, 1.0), vec2(1.0, 0.0), x0.x > x0.y);
    let x12 = x0.xyxy + C.xxzz - vec4(i1, 0.0, 0.0);
    i = i % vec2(289.0);
    let p = permute_3_(permute_3_(i.y + vec3(0.0, i1.y, 1.0)) + i.x + vec3(0.0, i1.x, 1.0));
    var m = max(0.5 - vec3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), vec3(0.0));
    m *= m;
    m *= m;
    let x = 2.0 * fract(p * C.www) - 1.0;
    let h = abs(x) - 0.5;
    let ox = floor(x + 0.5);
    let a0 = x - ox;
    m = m * (1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h));
    let g = vec3(a0.x * x0.x + h.x * x0.y, a0.yz * x12.xz + h.yz * x12.yw);
    return 130.0 * dot(m, g);
}

fn fbm_simplex_2d(pos: vec2<f32>, octaves: i32, lacunarity: f32, gain: f32) -> f32 {
    var sum = 0.0;
    var amplitude = 1.0;
    var frequency = 1.0;
    let n = clamp(octaves, 0, 8);
    for (var i = 0; i < n; i += 1) {
        sum += simplex_noise_2d(pos * frequency) * amplitude;
        amplitude *= gain;
        frequency *= lacunarity;
    }
    return sum;
}

fn fbm_warp_2024(
    p: vec2<f32>,
    factor: f32,
    octaves: f32,
    lacunarity: f32,
    gain: f32,
    strength: f32,
    ox: f32,
    oy: f32,
) -> vec2<f32> {
    let uv = vec2(p.x, -p.y) * factor;
    let off = vec2(ox, oy);
    let oct = i32(floor(octaves + 0.5));
    let dx = fbm_simplex_2d(uv + off, oct, lacunarity, gain) * strength;
    let dy = fbm_simplex_2d(uv + off + vec2(123.45), oct, lacunarity, gain) * strength;
    return p + vec2(dx, -dy) / max(factor, 0.0001);
}

// 2024 unit.rep.ron overlay: main rarity ring (r=1.0), PWR badge (-0.9,-0.9), HP badge (+0.9,-0.9).
fn over_rgba(dst: vec4<f32>, src: vec4<f32>) -> vec4<f32> {
    let a = src.a + dst.a * (1.0 - src.a);
    let rgb = select(
        dst.rgb,
        (src.rgb * src.a + dst.rgb * dst.a * (1.0 - src.a)) / max(a, 0.00001),
        a > 0.00001
    );
    return vec4(rgb, a);
}

fn ring_2024(q: vec2<f32>, center: vec2<f32>, radius: f32, color: vec3<f32>) -> vec4<f32> {
    let d = length(q - center) - radius;
    if d > 0.2 {
        return vec4(0.0);
    }
    let half_w = max(0.7 * 0.03, fwidth(d) * 0.7);
    let aa = max(fwidth(d) * 0.75, 0.002);
    let line = 1.0 - smoothstep(half_w - aa, half_w + aa, abs(d));
    let glow = 0.1 * (1.0 - smoothstep(half_w, half_w + 0.1, abs(d)));
    return vec4(color, max(line, glow));
}

fn badge_2024(q: vec2<f32>, center: vec2<f32>, color: vec3<f32>) -> vec4<f32> {
    let d = length(q - center) - 0.3;
    if d > 0.2 {
        return vec4(0.0);
    }
    let aa = max(fwidth(d) * 0.75, 0.002);
    let backing = vec4(vec3(0.0), (1.0 - smoothstep(-aa, aa, d)) * 0.72);
    return over_rgba(backing, ring_2024(q, center, 0.3, color));
}

fn apply_unit_frame(unit: vec4<f32>, q: vec2<f32>, ring_rgb: vec3<f32>) -> vec4<f32> {
    var out = over_rgba(unit, ring_2024(q, vec2(0.0, 0.0), 1.0, ring_rgb));
    let pwr_rgb = vec3(
        srgb_channel(251.0 / 255.0),
        srgb_channel(192.0 / 255.0),
        srgb_channel(45.0 / 255.0),
    );
    let hp_rgb = vec3(
        srgb_channel(1.0),
        srgb_channel(61.0 / 255.0),
        0.0,
    );
    out = over_rgba(out, badge_2024(q, vec2(-0.9, -0.9), pwr_rgb));
    out = over_rgba(out, badge_2024(q, vec2(0.9, -0.9), hp_rgb));
    return out;
}

fn disc(p: vec2<f32>, radius: f32, edge: f32) -> f32 {
    return 1.0 - smoothstep(radius - edge, radius + edge, length(p));
}

// Finishes receive their phase from the expression, never from a global clock.
fn shade(p: vec2<f32>, d: f32, tint: vec3<f32>, light: f32, t: f32) -> vec4<f32> {
    let r = length(p);
    let rim = exp(-24.0 * abs(d));
    let flow = 0.5 + 0.5 * sin(27.0*d + 2.0*sin(5.0*polar(p) + t*2.4) + 3.0*t);
    let ribbons = flow*flow*smoothstep(0.36,0.96,r);
    let glow = exp(-10.5*abs(d))*0.4;
    var rgb = tint*(0.1 + 0.24*r*r + 0.36*ribbons + glow);
    rgb += (tint + vec3(0.38))*rim;
    // Tiny lights drift along the contour beneath the membrane.
    let a = polar(p) + 0.14*t + 0.07*sin(3.0*t+4.0*r);
    let arc = fract(3.5*a/3.14159265 + 0.5)-0.5;
    let lights = vec2(arc, d+0.14+0.025*sin(t*3.0+2.0*a));
    rgb += (tint+vec3(0.42))*disc(lights,0.027,0.018)*smoothstep(0.4,0.7,r);
    rgb += vec3(0.14)*disc(turn(p-vec2(-0.31,0.45),0.52)*vec2(0.7,1.5),0.12,0.07);

    // Crossfade between glass, hot filaments and a ribbed, pearly shell.
    let streak = sin(22.0*p.y + 3.0*sin(4.0*p.x - 6.0*t) + 2.0*t);
    let heat = clamp(-2.2*d + 0.24*streak + 0.22, 0.0, 1.0);
    let fire = tint*(0.24 + 1.3*heat + rim) + vec3(1.0,0.74,0.28)*pow(heat,3.0);
    let ribs = 0.5 + 0.5*cos(65.0*d + 2.0*r - 1.6*t);
    let pearl = mix(tint, vec3(0.96,0.76,1.0), clamp(r*0.68,0.0,1.0));
    rgb = mix(rgb, fire, clamp(light,0.0,1.0));
    rgb = mix(rgb, pearl*(0.18 + ribs*0.42 + rim), clamp(light-1.0,0.0,1.0));

    let falloff = 1.0 - smoothstep(0.24, 0.42, d);
    return vec4(rgb, clamp(glow+rim, 0.0, 1.0) * falloff);
}

fn status_ring_2024(q: vec2<f32>, radius: f32, color: vec3<f32>, opacity: f32) -> vec4<f32> {
    let d = length(q) - radius;
    if d > 0.22 || opacity <= 0.001 {
        return vec4(0.0);
    }
    let half_w = max(0.7 * 0.03, fwidth(d) * 0.7);
    let aa = max(fwidth(d) * 0.75, 0.002);
    let line = 1.0 - smoothstep(half_w - aa, half_w + aa, abs(d));
    let glow = 0.14 * (1.0 - smoothstep(half_w, half_w + 0.11, abs(d)));
    // Faithful 2024 status.rep.ron vertical linear gradient: status color -> subtle fade toward top.
    let grad_y = clamp((q.y / max(radius, 0.01)) * 0.5 + 0.5, 0.0, 1.0);
    let grad_t = grad_step(0.0, 0.85, grad_y);
    let col = mix(color, color * 0.18, grad_t);
    return vec4(col, max(line, glow) * opacity);
}

fn apply_battle_status_rings(
    base: vec4<f32>,
    q: vec2<f32>,
    st_a: vec4<f32>,
    _st_b: vec4<f32>,
    ring_alpha: f32,
) -> vec4<f32> {
    if ring_alpha <= 0.001 {
        return base;
    }
    let mask = u32(st_a.x + 0.5);
    if mask == 0u {
        return base;
    }
    // Exact 2024 house colors in linear space for all 12 battle statuses.
    let c_str = vec3(srgb_channel(184.0 / 255.0), srgb_channel(97.0 / 255.0), srgb_channel(37.0 / 255.0));
    let c_wk  = vec3(srgb_channel(103.0 / 255.0), srgb_channel(58.0 / 255.0), srgb_channel(183.0 / 255.0));
    let c_vit = vec3(srgb_channel(66.0 / 255.0), srgb_channel(165.0 / 255.0), srgb_channel(245.0 / 255.0));
    let c_dec = vec3(srgb_channel(101.0 / 255.0), srgb_channel(141.0 / 255.0), srgb_channel(27.0 / 255.0));
    let c_shd = vec3(srgb_channel(240.0 / 255.0), srgb_channel(98.0 / 255.0), srgb_channel(146.0 / 255.0));
    let c_exp = vec3(srgb_channel(255.0 / 255.0), srgb_channel(214.0 / 255.0), 0.0);
    let c_bls = vec3(srgb_channel(255.0 / 255.0), srgb_channel(241.0 / 255.0), srgb_channel(118.0 / 255.0));
    let c_grw = vec3(srgb_channel(220.0 / 255.0), srgb_channel(68.0 / 255.0), srgb_channel(5.0 / 255.0));
    let c_thr = vec3(srgb_channel(239.0 / 255.0), srgb_channel(108.0 / 255.0), 0.0);
    let c_pet = vec3(srgb_channel(255.0 / 255.0), srgb_channel(171.0 / 255.0), 0.0);
    let c_shp = vec3(srgb_channel(186.0 / 255.0), 0.0, srgb_channel(47.0 / 255.0));
    let c_sou = vec3(srgb_channel(142.0 / 255.0), srgb_channel(20.0 / 255.0), srgb_channel(55.0 / 255.0));
    let c_plg = vec3(srgb_channel(139.0 / 255.0), srgb_channel(195.0 / 255.0), srgb_channel(74.0 / 255.0));
    let c_dom = vec3(srgb_channel(123.0 / 255.0), srgb_channel(31.0 / 255.0), srgb_channel(162.0 / 255.0));
    let c_fst = vec3(srgb_channel(232.0 / 255.0), srgb_channel(84.0 / 255.0), srgb_channel(75.0 / 255.0));
    let c_reb = vec3(srgb_channel(255.0 / 255.0), srgb_channel(178.0 / 255.0), srgb_channel(107.0 / 255.0));

    var out = base;
    var idx = 0.0;
    if (mask & 1u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_str, ring_alpha));
        idx += 1.0;
    }
    if (mask & 2u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_wk, ring_alpha));
        idx += 1.0;
    }
    if (mask & 4u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_vit, ring_alpha));
        idx += 1.0;
    }
    if (mask & 8u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_dec, ring_alpha));
        idx += 1.0;
    }
    if (mask & 16u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_shd, ring_alpha));
        idx += 1.0;
    }
    if (mask & 32u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_exp, ring_alpha));
        idx += 1.0;
    }
    if (mask & 64u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_bls, ring_alpha));
        idx += 1.0;
    }
    if (mask & 128u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_grw, ring_alpha));
        idx += 1.0;
    }
    if (mask & 256u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_thr, ring_alpha));
        idx += 1.0;
    }
    if (mask & 512u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_pet, ring_alpha));
        idx += 1.0;
    }
    if (mask & 1024u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_shp, ring_alpha));
        idx += 1.0;
    }
    if (mask & 2048u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_sou, ring_alpha));
        idx += 1.0;
    }
    if (mask & 4096u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_plg, ring_alpha));
        idx += 1.0;
    }
    if (mask & 8192u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_dom, ring_alpha));
        idx += 1.0;
    }
    if (mask & 16384u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_fst, ring_alpha));
        idx += 1.0;
    }
    if (mask & 32768u) != 0u {
        out = over_rgba(out, status_ring_2024(q, 1.18 + idx * 0.105, c_reb, ring_alpha));
        idx += 1.0;
    }
    return out;
}

// GALLERY_SPLIT
// LAB_FUNCTIONS
// RESERVE_FUNCTIONS

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let facing = tint_and_facing.w;
    let t = focus.y;
    // The quad spans 4 contact radii. Art never changes the contact point.
    let p = (mesh.uv - vec2(0.5)) * vec2(facing, -1.0) * 4.0;
    var shape: Form;
#ifdef BATTLE_HERO
    shape = hero_form(p,t);
#else
    switch i32(focus.w) {
        case 1: { shape = bloom_form(p,t); }
        case 2: { shape = shards_form(p,t); }
        case 3: { shape = ember_form(p,t); }
        case 4: { shape = rays_form(p,t); }
        default: {
            if facing > 0.0 { shape = left_form(p,t); } else { shape = right_form(p,t); }
        }
    }
#endif
    let d = shape.d;
    let edge = max(fwidth(d)*0.65, 0.001);
    let body = select(1.0 - smoothstep(-edge, edge, d), shape.coverage, shape.coverage >= 0.0);
    let tint = shape.tint;
    var color = vec4(tint, body);
    let fx = shape.effect;
    if fx.light >= 0.0 {
        let lit = shade(p, fx.d, fx.tint, fx.light, fx.phase);
        if shape.lit {
            color = vec4(lit.rgb, max(body, lit.a));
        } else {
            // Flat coverage over the halo, converted back to straight alpha.
            let alpha = body + (1.0 - body) * lit.a;
            color = vec4(mix(lit.rgb, tint, body / max(alpha, 0.00001)), alpha);
        }
    }
    let eye = shape.eye;
    let glance = smoothstep(0.83,0.98,sin(t*1.73));
    let pupil = eye - vec2(0.25 - 0.32*glance, 0.074*sin(t*1.8)+0.15*glance);
    let aa = clamp(fwidth(length(eye))*0.6, 0.01, 0.09);
    var ink = mix(vec3(0.014), vec3(0.97,0.98,1.0), disc(eye,0.85,aa));
    ink = mix(ink, 0.42*tint, disc(pupil,0.60,aa));
    ink = mix(ink, vec3(0.004,0.006,0.022), disc(pupil,0.45,aa));
    ink = mix(ink, vec3(1.0), disc(pupil-vec2(0.16,0.24),0.15,aa));
    let emphasis = select(1.0, 0.23 + 0.77*shape.selected, focus.x > 0.0);
    var out_rgb = mix(color.rgb, ink, disc(eye,1.0,aa)*body);
    var out_a = color.a * emphasis;
    let flash = strike.x;
    let dissolve = strike.y;
    let survive = strike.z;
    let alpha = strike.w;
    if flash > 0.001 {
        let hot = mix(vec3(1.0, 0.95, 0.86), vec3(1.0), flash);
        out_rgb = mix(out_rgb, hot, clamp(flash * 0.85, 0.0, 0.92));
    }
    if survive > 0.001 {
        out_rgb = mix(out_rgb, vec3(1.0, 0.92, 0.76), clamp(survive * 0.30, 0.0, 0.35));
    }
    if frame_color.w > 0.5 {
        let q = (mesh.uv - vec2(0.5)) * vec2(1.0, -1.0) * 4.0;
        let ring_opacity = clamp(frame_color.w - 0.5, 0.0, 1.0) * 2.0;
        // 2024 concentric status rings sit cleanly around the main rarity ring, behind stat badges.
        var framed = vec4(out_rgb, out_a);
        framed = apply_battle_status_rings(framed, q, status_a, status_b, ring_opacity);

        // Cast-announcement colored rim halo (`status_b.z` = cast_glow, `accent.rgb` = ability color)
        let cast_glow = status_b.z;
        if cast_glow > 0.001 {
            let d_rim = abs(length(q) - 1.0);
            let halo = exp(-7.5 * d_rim) * cast_glow * 0.85;
            framed = over_rgba(framed, vec4(accent.rgb, halo));
        }

        // Self-buff / status arrival expanding ring (`accent.w` = progress 0..1)
        let buff_u = accent.w;
        if buff_u > 0.001 {
            let ease_r = 1.0 - (1.0 - buff_u) * (1.0 - buff_u);
            let ease_a = pow(1.0 - buff_u, 3.0);
            let r_ring = mix(0.75, 1.55, ease_r);
            let d_b = abs(length(q) - r_ring);
            let ring_a = (1.0 - smoothstep(0.02, 0.14, d_b)) * ease_a * 0.88;
            framed = over_rgba(framed, vec4(accent.rgb, ring_a));
        }

        framed = apply_unit_frame(framed, q, frame_color.rgb);

        // 2024 `pain.vfx.ron` expanding soft white flash halo (`status_b.w` = progress 0..1)
        let pain_u = status_b.w;
        if pain_u > 0.001 {
            let ease_r = 1.0 - (1.0 - pain_u) * (1.0 - pain_u);
            let ease_a = pow(1.0 - pain_u, 4.0);
            let r_pain = mix(1.0, 1.30, ease_r);
            let d_p = length(q) - r_pain;
            let fill_a = (1.0 - smoothstep(-0.08, 0.06, d_p)) * ease_a * 0.65;
            framed = over_rgba(framed, vec4(vec3(1.0), fill_a));
        }

        out_rgb = framed.rgb;
        out_a = framed.a;
    }
    if dissolve > 0.001 {
        let n = 0.5 + 0.5 * noise_field(p * 3.2);
        let erode = smoothstep(dissolve - 0.18, dissolve + 0.08, n);
        let ember = smoothstep(dissolve - 0.24, dissolve - 0.04, n) * (1.0 - erode);
        out_rgb = mix(out_rgb * (1.0 - 0.45 * dissolve), vec3(1.0, 0.56, 0.30), clamp(ember * 1.4, 0.0, 1.0));
        out_a *= mix(1.0, erode, clamp(dissolve * 1.15, 0.0, 1.0));
    }
    return vec4(out_rgb, out_a * alpha);
}

#import bevy_pbr::forward_io::VertexOutput

// Archer (Crimson) — A drawn bow loosing an arrow at a distant target.
// Edit this file while the app is running to hot-reload the portrait live.

struct PortraitUniforms {
    // x = time, y = energy (0..1 on hover/inspect), zw = tilt (-1..1)
    params: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: PortraitUniforms;

fn rot2(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, -s, s, c);
}

// Distance to the segment a–b.
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// A glowing stroke of half-width `w` at distance `d`.
fn line(d: f32, w: f32) -> f32 {
    let k = w / (abs(d) + w);
    return k * k;
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

// Aperture-centred coordinates with y up (the aperture is ~1.52 : 1), plus tilt parallax.
fn frame(uv: vec2<f32>, tilt: vec2<f32>) -> vec2<f32> {
    let p = (uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0 + tilt * 0.08;
    return vec2<f32>(p.x, -p.y);
}

fn vignette(uv: vec2<f32>) -> f32 {
    let p0 = (uv - 0.5) * vec2<f32>(1.52, 1.0) * 2.0;
    return smoothstep(1.65, 0.55, length(p0 * vec2<f32>(0.72, 1.0)));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = u.params.x;
    let energy = u.params.y;
    let q = frame(in.uv, u.params.zw);
    let wood = vec3<f32>(1.0, 0.66, 0.42);

    var col = vec3<f32>(0.012, 0.004, 0.004);

    // Target rings on the right.
    let tp = q - vec2<f32>(0.85, 0.05);
    for (var r = 1; r < 4; r = r + 1) {
        col += vec3<f32>(0.90, 0.24, 0.16) * line(length(tp) - f32(r) * 0.11, 0.005) * 0.7;
    }
    col += vec3<f32>(1.0, 0.40, 0.25) * (0.0015 / (dot(tp, tp) + 0.0015));

    // The draw cycle: pull back, loose, fly.
    let ph = fract(t * 0.4);
    let draw = smoothstep(0.0, 0.45, ph) * (1.0 - step(0.5, ph));

    // Bow: an arc of a circle bulging left.
    let bc = vec2<f32>(-0.20, 0.05);
    let br = 0.62;
    let bd = abs(length(q - bc) - br);
    let bow_mask = step(q.x, bc.x - 0.30) * smoothstep(0.62, 0.58, abs(q.y - 0.05));
    col += wood * line(bd, 0.012) * bow_mask * 1.2;

    // String from tip to tip, pulled back at the nock.
    let tip_a = vec2<f32>(-0.70, 0.62);
    let tip_b = vec2<f32>(-0.70, -0.52);
    let nock = vec2<f32>(-0.70 + 0.32 - draw * 0.30, 0.05);
    let string = min(seg(q, tip_a, nock), seg(q, nock, tip_b));
    col += vec3<f32>(0.95, 0.86, 0.80) * line(string, 0.004) * 0.9;

    // Arrow: nocked while drawing, then flying to the target.
    let fly = clamp((ph - 0.5) / 0.3, 0.0, 1.0);
    let tail_x = mix(nock.x, 0.10, fly);
    let a0 = vec2<f32>(tail_x, 0.05);
    let a1 = vec2<f32>(tail_x + 0.62, 0.05);
    let shown = 1.0 - step(0.8, ph);
    let shaft = seg(q, a0, a1);
    let head = min(seg(q, a1, a1 + vec2<f32>(-0.08, 0.05)), seg(q, a1, a1 + vec2<f32>(-0.08, -0.05)));
    let fletch = min(seg(q, a0, a0 + vec2<f32>(-0.06, 0.05)), seg(q, a0, a0 + vec2<f32>(-0.06, -0.05)));
    col += vec3<f32>(1.0, 0.86, 0.70) * line(min(shaft, min(head, fletch)), 0.005) * shown * (1.0 + 0.4 * energy);

    // Hit flash when the arrow lands.
    let hit = exp(-max(ph - 0.8, 0.0) * 20.0) * step(0.8, ph);
    col += vec3<f32>(1.0, 0.50, 0.25) * (0.01 / (dot(tp, tp) + 0.01)) * hit;

    return vec4<f32>(col * vignette(in.uv), 1.0);
}

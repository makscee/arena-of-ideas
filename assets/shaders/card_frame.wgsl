#import bevy_ui::ui_vertex_output::UiVertexOutput

struct CardFrameUniforms {
    color_left: vec4<f32>,
    color_right: vec4<f32>,
    accent: vec4<f32>,
    // x = is_dual (0 or 1), y = color index (0..4), z = paper seed, w = unused
    flags: vec4<f32>,
};

@group(1) @binding(0)
var<uniform> u: CardFrameUniforms;

// Card logical pixel space: 640 x 896
const W: f32 = 640.0;
const H: f32 = 896.0;

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var i = 0; i < 4; i = i + 1) {
        v += a * value_noise(p);
        p = rot * p * 2.04 + vec2<f32>(17.3, 9.2);
        a *= 0.5;
    }
    return v;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn sd_chamfer_box(p: vec2<f32>, b: vec2<f32>, c: f32) -> f32 {
    let q = abs(p) - b;
    let d_box = max(q.x, q.y);
    let d_diag = (abs(p.x) + abs(p.y) - (b.x + b.y - c)) * 0.70710678;
    return max(d_box, d_diag);
}

fn sd_octagon(p: vec2<f32>, r: f32) -> f32 {
    let k = vec3<f32>(-0.92387953, 0.38268343, 0.41421356);
    var q = abs(p);
    q -= 2.0 * min(dot(vec2<f32>(k.x, k.y), q), 0.0) * vec2<f32>(k.x, k.y);
    q -= 2.0 * min(dot(vec2<f32>(-k.x, k.y), q), 0.0) * vec2<f32>(-k.x, k.y);
    q -= vec2<f32>(clamp(q.x, -k.z * r, k.z * r), r);
    return length(q) * sign(q.y);
}

fn sd_diamond(p: vec2<f32>, r: f32) -> f32 {
    return (abs(p.x) + abs(p.y) - r) * 0.70710678;
}

// Sturdy pointed heater shield centered at origin (y grows downward in UI space)
fn sd_shield(p: vec2<f32>, s: f32) -> f32 {
    let q = vec2<f32>(abs(p.x), p.y) / s;
    // Slight curved top & tapered pointed bottom
    let top = -q.y - 0.88 + 0.07 * q.x * q.x;
    let upper_side = q.x - 0.86;
    // Curved taper on lower half
    let lower_y = max(q.y + 0.12, 0.0);
    let taper = (q.x * 0.88 + lower_y * 0.72) - 0.88;
    let tip = (q.x * 0.55 + q.y * 0.90) - 0.96;
    return max(max(top, upper_side), max(taper, tip)) * s;
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

fn srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn paper_color(px: vec2<f32>, base: vec3<f32>) -> vec3<f32> {
    let fine = hash21(px * 0.9 + u.flags.z * 31.0) - 0.5;
    let fiber = value_noise(px * vec2<f32>(0.09, 0.32) + u.flags.z * 7.0) - 0.5;
    let cloud = fbm(px * 0.012 + u.flags.z * 11.0) - 0.5;
    return base * (1.0 + fine * 0.035 + fiber * 0.030 + cloud * 0.045);
}

// Council R4 anatomy on a 640 x 896 (5:7) face, y down:
//   header band y 36..116 (name left, PWR sword-diamond + HP heater shield right)
//   recessed shader aperture y 130..470
//   divider ribbon y 486..526 with the tier crest centred on it
//   idea text box y 542..838, creator credit at y 871 in the gap of the double frame
const HDR_C: vec2<f32> = vec2<f32>(320.0, 76.0);
const PORT_C: vec2<f32> = vec2<f32>(320.0, 300.0);
const PORT_HALF: vec2<f32> = vec2<f32>(262.0, 170.0);
const DIV_C: vec2<f32> = vec2<f32>(320.0, 506.0);
const BOX_C: vec2<f32> = vec2<f32>(320.0, 690.0);
const PWR_C: vec2<f32> = vec2<f32>(446.0, 72.0);
const HP_C: vec2<f32> = vec2<f32>(553.0, 74.0);

fn fill(d: f32) -> f32 {
    return 1.0 - smoothstep(-1.0, 1.0, d);
}

fn stroke(d: f32, w: f32) -> f32 {
    return 1.0 - smoothstep(w * 0.5, w * 0.5 + 1.4, abs(d));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let px = uv * vec2<f32>(W, H);
    let center = vec2<f32>(W * 0.5, H * 0.5);

    // 1. Rounded SDF outer stock
    let d_card = sd_rounded_box(px - center, vec2<f32>(W * 0.5 - 2.0, H * 0.5 - 2.0), 28.0);
    let card_alpha = 1.0 - smoothstep(-1.2, 1.2, d_card);
    if (card_alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // 2. Marbled ink stock (one color, or two colors flowing left -> right on fusions)
    let warp_a = fbm(px * 0.0085 + vec2<f32>(u.flags.z * 3.7, 1.9));
    let warp_b = fbm(px * 0.014 + vec2<f32>(warp_a * 2.4, -warp_a * 1.8));
    let blend_t = smoothstep(0.28, 0.72, uv.x + (warp_b - 0.5) * 0.22);
    let ink_base = mix(u.color_left.rgb, u.color_right.rgb, blend_t * u.flags.x);
    let marble_shade = 0.70 + 0.52 * warp_b;
    let grain = (hash21(px * 0.85) - 0.5) * 0.03;
    var col = ink_base * marble_shade + vec3<f32>(grain);
    col = mix(col, col * 0.6, smoothstep(-22.0, -2.0, d_card) * 0.55);

    // Antique brass & archival paper palette (authored in sRGB)
    let brass_light = srgb(vec3<f32>(0.88, 0.77, 0.52));
    let brass_mid = srgb(vec3<f32>(0.68, 0.56, 0.33));
    let brass_dark = srgb(vec3<f32>(0.30, 0.23, 0.12));
    // Directional bevel: lit from the top-left lamp, falling off to the bottom-right
    let light_t = clamp(uv.y * 0.65 + uv.x * 0.35, 0.0, 1.0);
    let brass_grad = mix(brass_light, brass_mid, light_t);
    let paper_ivory = srgb(vec3<f32>(0.93, 0.90, 0.83));
    let paper_warm = srgb(vec3<f32>(0.89, 0.85, 0.76));

    // 3. Beveled double antique-brass frame, interrupted behind the creator credit
    let credit_gap = 1.0 - step(850.0, px.y) * (1.0 - smoothstep(78.0, 92.0, abs(px.x - 320.0)));
    let d_outer = sd_chamfer_box(px - center, vec2<f32>(W * 0.5 - 18.0, H * 0.5 - 18.0), 12.0);
    let d_inner = sd_chamfer_box(px - center, vec2<f32>(W * 0.5 - 27.0, H * 0.5 - 27.0), 10.0);
    // Shadow side of each line sits toward the card centre, so the rails read as raised.
    col = mix(col, brass_dark * 0.6, stroke(d_outer + 2.2, 1.6) * 0.55 * credit_gap);
    col = mix(col, brass_grad, stroke(d_outer, 3.0) * credit_gap);
    col = mix(col, brass_dark * 0.6, stroke(d_inner + 1.8, 1.2) * 0.45 * credit_gap);
    col = mix(col, brass_grad * 0.9, stroke(d_inner, 1.8) * 0.85 * credit_gap);

    // 4. Header parchment band
    let d_hdr = sd_chamfer_box(px - HDR_C, vec2<f32>(266.0, 40.0), 8.0);
    col = mix(col, brass_dark, (1.0 - smoothstep(1.6, 4.0, abs(d_hdr))) * 0.55);
    col = mix(col, paper_color(px, paper_ivory) * (1.0 - smoothstep(-14.0, 0.0, d_hdr) * 0.08), fill(d_hdr));
    col = mix(col, brass_grad, stroke(d_hdr, 2.4));

    // 5. Divider ribbon
    let d_div = sd_chamfer_box(px - DIV_C, vec2<f32>(266.0, 20.0), 9.0);
    col = mix(col, paper_color(px, paper_warm), fill(d_div));
    col = mix(col, brass_grad, stroke(d_div, 2.2));
    let rule = 1.0 - smoothstep(0.5, 1.5, abs(px.y - DIV_C.y));
    if (u.flags.x > 0.5) {
        // Fusion: parent names sit left and right of the crest; short rules toward the ends.
        let rules = step(70.0, px.x) * step(px.x, 100.0) + step(540.0, px.x) * step(px.x, 570.0);
        col = mix(col, brass_mid, rules * rule * 0.8);
    } else {
        // Mono: hairlines with two small gem diamonds flanking the crest.
        let rules = step(76.0, px.x) * step(px.x, 278.0) + step(362.0, px.x) * step(px.x, 564.0);
        col = mix(col, brass_mid, rules * rule * 0.8);
        for (var side = -1.0; side < 2.0; side += 2.0) {
            let gp = px - vec2<f32>(320.0 + side * 70.0, DIV_C.y);
            let d_gem = sd_diamond(gp, 8.0);
            col = mix(col, u.accent.rgb, fill(d_gem));
            col = mix(col, brass_dark, stroke(d_gem, 1.4) * 0.8);
        }
    }

    // 6. Idea text box
    let d_box = sd_chamfer_box(px - BOX_C, vec2<f32>(266.0, 148.0), 10.0);
    col = mix(col, brass_dark, (1.0 - smoothstep(2.0, 4.0, abs(d_box))) * 0.45);
    col = mix(col, paper_color(px, paper_ivory) * (1.0 - smoothstep(-28.0, 0.0, d_box) * 0.065), fill(d_box));
    col = mix(col, brass_grad, stroke(d_box, 2.4));
    col = mix(col, brass_mid, stroke(sd_chamfer_box(px - BOX_C, vec2<f32>(257.0, 139.0), 7.0), 1.0) * 0.35);

    // 7. Deeply recessed chamfered aperture: brass lip, then an inner wall shaded by the lamp
    let d_port = sd_chamfer_box(px - PORT_C, PORT_HALF, 30.0);
    let wall = (1.0 - smoothstep(-1.0, 1.0, d_port - 12.0)) * smoothstep(-1.0, 1.0, d_port);
    let to_c = normalize((px - PORT_C) / PORT_HALF + vec2<f32>(1e-4));
    // Top & left walls face away from the lamp (dark); bottom & right walls catch it.
    let lit = clamp(0.5 + 0.5 * dot(to_c, vec2<f32>(0.35, 0.94)), 0.0, 1.0);
    let wall_col = mix(vec3<f32>(0.012, 0.010, 0.009), brass_dark * 0.9, lit * smoothstep(12.0, 0.0, d_port));
    col = mix(col, wall_col, wall);
    col = mix(col, brass_grad, stroke(d_port - 12.5, 2.6));
    col = mix(col, brass_light * 0.75, stroke(d_port, 1.0) * 0.6);
    let hole_mask = smoothstep(-1.2, 1.2, d_port);

    // 8. Tier crest centred on the divider
    let tp = px - DIV_C;
    col = mix(col, col * 0.45, (1.0 - smoothstep(-2.0, 8.0, sd_octagon(tp - vec2<f32>(1.5, 3.5), 31.0))) * 0.6);
    let d_tier = sd_octagon(tp, 30.0);
    let tier_shade = mix(srgb(vec3<f32>(0.60, 0.49, 0.29)), srgb(vec3<f32>(0.30, 0.23, 0.12)), clamp((tp.y + 30.0) / 60.0, 0.0, 1.0));
    col = mix(col, tier_shade, fill(d_tier));
    col = mix(col, brass_light, stroke(d_tier, 2.4));
    col = mix(col, brass_light * 0.8, stroke(d_tier + 5.5, 1.2) * 0.8);

    // 9. PWR sword-diamond: amber diamond, sword behind with its pommel turned down-left (away from HP)
    let pp = px - PWR_C;
    let blade = sd_segment(pp, vec2<f32>(-30.0, 30.0), vec2<f32>(50.0, -50.0)) - 5.5;
    let guard = sd_segment(pp, vec2<f32>(-43.0, 17.0), vec2<f32>(-17.0, 43.0)) - 4.2;
    let grip = sd_segment(pp, vec2<f32>(-30.0, 30.0), vec2<f32>(-46.0, 46.0)) - 3.4;
    let pommel = length(pp - vec2<f32>(-50.0, 50.0)) - 6.0;
    let d_sword = min(min(blade, guard), min(grip, pommel));
    col = mix(col, col * 0.5, (1.0 - smoothstep(-1.0, 6.0, d_sword - 2.0)) * 0.45);
    let sword_fill = fill(d_sword);
    col = mix(col, brass_light * 0.94, sword_fill);
    col = mix(col, brass_dark, stroke(d_sword, 1.4) * 0.8);

    col = mix(col, col * 0.42, (1.0 - smoothstep(-2.0, 10.0, sd_diamond(pp - vec2<f32>(2.0, 4.0), 44.0))) * 0.7);
    let d_pwr = sd_diamond(pp, 43.0);
    let pwr_fill = fill(d_pwr);
    let pwr_grad = mix(srgb(vec3<f32>(0.85, 0.55, 0.18)), srgb(vec3<f32>(0.46, 0.22, 0.05)), clamp((pp.y + 40.0) / 80.0, 0.0, 1.0));
    let pwr_facet = smoothstep(14.0, -28.0, pp.x + pp.y) * 0.10;
    col = mix(col, pwr_grad + vec3<f32>(pwr_facet), pwr_fill);
    col = mix(col, brass_light, stroke(d_pwr, 2.6));
    col = mix(col, srgb(vec3<f32>(0.97, 0.82, 0.50)), stroke(d_pwr + 5.5, 1.2) * 0.55);

    // 10. HP crimson heater shield
    let hp = px - HP_C;
    col = mix(col, col * 0.42, (1.0 - smoothstep(-2.0, 10.0, sd_shield(hp - vec2<f32>(2.0, 4.0), 43.0))) * 0.7);
    let d_hp = sd_shield(hp, 42.0);
    let hp_fill = fill(d_hp);
    let hp_grad = mix(srgb(vec3<f32>(0.66, 0.13, 0.17)), srgb(vec3<f32>(0.33, 0.05, 0.08)), clamp((hp.y + 36.0) / 72.0, 0.0, 1.0));
    let hp_sheen = smoothstep(20.0, -28.0, hp.x + hp.y) * 0.08;
    col = mix(col, hp_grad + vec3<f32>(hp_sheen, hp_sheen * 0.3, hp_sheen * 0.3), hp_fill);
    col = mix(col, brass_light, stroke(d_hp, 2.6));
    col = mix(col, srgb(vec3<f32>(0.90, 0.46, 0.46)), stroke(d_hp + 5.0, 1.2) * 0.45);

    // Opaque everywhere on the stock and badges; transparent outside and inside the aperture.
    let badge_opaque = max(max(pwr_fill, sword_fill), hp_fill);
    let final_alpha = clamp(max(card_alpha * hole_mask, badge_opaque), 0.0, 1.0);
    return vec4<f32>(col, final_alpha);
}

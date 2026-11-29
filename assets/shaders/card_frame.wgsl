#import bevy_ui::ui_vertex_output::UiVertexOutput

struct CardFrameUniforms {
    color_left: vec4<f32>,
    color_right: vec4<f32>,
    accent: vec4<f32>,
    // x = is_dual (0 or 1), y = emblem_kind (0..4), z = seed, w = unused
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

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let px = uv * vec2<f32>(W, H);
    let center = vec2<f32>(W * 0.5, H * 0.5);

    // 1. Outer card silhouette
    let d_card = sd_rounded_box(px - center, vec2<f32>(W * 0.5 - 2.0, H * 0.5 - 2.0), 28.0);
    let card_alpha = 1.0 - smoothstep(-1.2, 1.2, d_card);
    if (card_alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // 2. Marbled inked card stock border (1-color or smooth dual-color fusion)
    let warp_a = fbm(px * 0.0085 + vec2<f32>(u.flags.z * 3.7, 1.9));
    let warp_b = fbm(px * 0.014 + vec2<f32>(warp_a * 2.4, -warp_a * 1.8));
    let blend_t = smoothstep(0.28, 0.72, uv.x + (warp_b - 0.5) * 0.22);
    let ink_base = mix(u.color_left.rgb, u.color_right.rgb, blend_t * u.flags.x);
    let marble_shade = 0.72 + 0.50 * warp_b;
    let grain = (hash21(px * 0.85) - 0.5) * 0.03;
    var col = ink_base * marble_shade + vec3<f32>(grain);

    // Subtle dark edge vignette around the outer card perimeter
    let edge_shade = smoothstep(-24.0, -2.0, d_card);
    col = mix(col, col * 0.62, edge_shade * 0.55);

    // Antique brass & archival paper palette (authored in sRGB, converted to linear)
    let brass_light = srgb(vec3<f32>(0.85, 0.74, 0.49));
    let brass_mid = srgb(vec3<f32>(0.68, 0.56, 0.33));
    let brass_dark = srgb(vec3<f32>(0.34, 0.27, 0.15));
    let brass_grad = mix(brass_light, brass_mid, clamp(uv.y * 0.7 + uv.x * 0.3, 0.0, 1.0));
    let paper_ivory = srgb(vec3<f32>(0.92, 0.89, 0.82));
    let paper_warm = srgb(vec3<f32>(0.89, 0.85, 0.77));

    // 3. Outer architectural double brass frame (cleanly interrupted behind bottom-center creator credit)
    let d_outer = sd_chamfer_box(px - center, vec2<f32>(W * 0.5 - 24.0, H * 0.5 - 24.0), 12.0);
    let d_inner = sd_chamfer_box(px - center, vec2<f32>(W * 0.5 - 33.0, H * 0.5 - 33.0), 10.0);
    let credit_gap = 1.0 - (step(842.0, px.y) * (1.0 - smoothstep(76.0, 92.0, abs(px.x - 320.0))));
    let outer_stroke = (1.0 - smoothstep(0.8, 2.2, abs(d_outer))) * credit_gap;
    let inner_stroke = (1.0 - smoothstep(0.6, 1.8, abs(d_inner))) * credit_gap;
    col = mix(col, brass_grad, outer_stroke * 0.92);
    col = mix(col, brass_grad * 0.88, inner_stroke * 0.72);

    // 4. Header parchment bar (y: 42..120, x: 46..562)
    let hdr_center = vec2<f32>(304.0, 81.0);
    let d_hdr = sd_chamfer_box(px - hdr_center, vec2<f32>(258.0, 39.0), 8.0);
    let hdr_fill = 1.0 - smoothstep(-1.0, 1.0, d_hdr);
    let hdr_paper = paper_color(px, paper_ivory);
    let hdr_inner_vig = smoothstep(-14.0, 0.0, d_hdr) * 0.08;
    col = mix(col, hdr_paper * (1.0 - hdr_inner_vig), hdr_fill);
    let hdr_border = 1.0 - smoothstep(0.8, 2.2, abs(d_hdr));
    col = mix(col, brass_dark, (1.0 - smoothstep(1.8, 3.6, abs(d_hdr))) * 0.55);
    col = mix(col, brass_grad, hdr_border);

    // 5. Divider ribbon (y: 506..550, x: 46..594)
    let div_center = vec2<f32>(320.0, 528.0);
    let d_div = sd_chamfer_box(px - div_center, vec2<f32>(274.0, 22.0), 10.0);
    let div_fill = 1.0 - smoothstep(-1.0, 1.0, d_div);
    let div_paper = paper_color(px, paper_warm);
    col = mix(col, div_paper, div_fill);
    let div_border = 1.0 - smoothstep(0.7, 2.0, abs(d_div));
    col = mix(col, brass_grad, div_border * 0.95);

    // Subtle decorative hairline ticks inside divider
    let div_mid_y = abs(px.y - 528.0);
    if (u.flags.x > 0.5) {
        // Dual-color fusion: fine brass rules flanking centered lineage text
        let left_rule = step(74.0, px.x) * step(px.x, 178.0) * (1.0 - smoothstep(0.5, 1.6, div_mid_y));
        let right_rule = step(462.0, px.x) * step(px.x, 566.0) * (1.0 - smoothstep(0.5, 1.6, div_mid_y));
        col = mix(col, brass_mid, (left_rule + right_rule) * 0.75);
    } else {
        // Mono-color card: clean hairline + centered geometric color emblem (no "Idea" text)
        let left_rule = step(74.0, px.x) * step(px.x, 286.0) * (1.0 - smoothstep(0.5, 1.6, div_mid_y));
        let right_rule = step(354.0, px.x) * step(px.x, 566.0) * (1.0 - smoothstep(0.5, 1.6, div_mid_y));
        col = mix(col, brass_mid, (left_rule + right_rule) * 0.78);

        let ep = px - vec2<f32>(320.0, 528.0);
        let d_emblem = sd_diamond(ep, 11.0);
        let emb_fill = 1.0 - smoothstep(-1.0, 1.0, d_emblem);
        let emb_rim = 1.0 - smoothstep(0.6, 1.8, abs(d_emblem));
        col = mix(col, u.accent.rgb, emb_fill * 0.95);
        col = mix(col, brass_dark, emb_rim * 0.85);
        // Inner star dot
        let d_dot = length(ep) - 3.2;
        col = mix(col, paper_ivory, (1.0 - smoothstep(-0.8, 0.8, d_dot)) * 0.9);
    }

    // 6. Lower Idea paper box (y: 562..834, x: 46..594)
    let box_center = vec2<f32>(320.0, 698.0);
    let d_box = sd_chamfer_box(px - box_center, vec2<f32>(274.0, 136.0), 10.0);
    let box_fill = 1.0 - smoothstep(-1.0, 1.0, d_box);
    let box_paper = paper_color(px, paper_ivory);
    let box_vig = smoothstep(-28.0, 0.0, d_box) * 0.065;
    col = mix(col, box_paper * (1.0 - box_vig), box_fill);
    let box_border = 1.0 - smoothstep(0.8, 2.2, abs(d_box));
    col = mix(col, brass_dark, (1.0 - smoothstep(2.0, 3.8, abs(d_box))) * 0.45);
    col = mix(col, brass_grad, box_border);

    // Fine recessed inner hairline inside lower box
    let d_box_in = sd_chamfer_box(px - box_center, vec2<f32>(265.0, 127.0), 7.0);
    let box_in_stroke = 1.0 - smoothstep(0.4, 1.4, abs(d_box_in));
    col = mix(col, brass_mid, box_in_stroke * 0.35);

    // 7. Portrait recessed chamfered aperture (x: 50..590, y: 136..490)
    let port_center = vec2<f32>(320.0, 313.0);
    let port_half = vec2<f32>(270.0, 177.0);
    let d_port = sd_chamfer_box(px - port_center, port_half, 36.0);

    // Brass outer rim + dark recessed bezel around the aperture
    let port_outer_brass = 1.0 - smoothstep(0.0, 3.2, abs(d_port - 4.5));
    let port_bevel_band = (1.0 - smoothstep(-1.0, 1.0, d_port - 4.0)) * smoothstep(-1.0, 1.0, d_port);
    let port_inner_edge = 1.0 - smoothstep(0.5, 1.8, abs(d_port));
    col = mix(col, vec3<f32>(0.09, 0.08, 0.07), port_bevel_band * 0.92);
    col = mix(col, brass_grad, port_outer_brass * 0.95);
    col = mix(col, brass_light * 0.9, port_inner_edge * 0.7);

    // Cut out alpha = 0 inside the chamfered aperture so the recessed live WGSL shader shines through!
    let hole_mask = smoothstep(-1.2, 1.2, d_port);

    // 8. Top-Right Tier Octagonal Crest (center: 552, 81)
    let tier_p = px - vec2<f32>(552.0, 81.0);
    let d_tier_shadow = sd_octagon(tier_p - vec2<f32>(2.0, 5.0), 50.0);
    col = mix(col, col * 0.45, (1.0 - smoothstep(-2.0, 10.0, d_tier_shadow)) * 0.65);

    let d_tier = sd_octagon(tier_p, 49.0);
    let tier_fill = 1.0 - smoothstep(-1.0, 1.0, d_tier);
    let tier_shade = mix(srgb(vec3<f32>(0.58, 0.48, 0.29)), srgb(vec3<f32>(0.34, 0.27, 0.15)), clamp((tier_p.y + 48.0) / 96.0, 0.0, 1.0));
    col = mix(col, tier_shade, tier_fill);
    let tier_outer_rim = 1.0 - smoothstep(0.8, 2.6, abs(d_tier));
    let tier_inner_rim = 1.0 - smoothstep(0.7, 2.0, abs(d_tier + 7.5));
    col = mix(col, brass_light, tier_outer_rim * 0.96);
    col = mix(col, brass_light * 0.85, tier_inner_rim * 0.85);

    // 9. Bottom-Left PWR Badge: Angular Burnished Amber-Brass Diamond + Sword Pommel (center: 92, 810)
    let pwr_c = vec2<f32>(92.0, 810.0);
    let pwr_p = px - pwr_c;

    // Sword silhouette behind top-right of diamond
    let sw_blade = sd_segment(pwr_p, vec2<f32>(-46.0, 46.0), vec2<f32>(50.0, -50.0)) - 6.5;
    let sw_guard = sd_segment(pwr_p, vec2<f32>(18.0, -48.0), vec2<f32>(48.0, -18.0)) - 4.8;
    let sw_pommel = length(pwr_p - vec2<f32>(52.0, -52.0)) - 7.0;
    let d_sword = min(min(sw_blade, sw_guard), sw_pommel);
    let sword_shadow = 1.0 - smoothstep(-1.0, 7.0, d_sword - 2.0);
    col = mix(col, col * 0.5, sword_shadow * 0.45);
    let sword_fill = 1.0 - smoothstep(-1.0, 1.0, d_sword);
    col = mix(col, brass_light * 0.92, sword_fill);
    col = mix(col, brass_dark, (1.0 - smoothstep(0.6, 1.8, abs(d_sword))) * 0.75);

    // Diamond shadow & body
    let d_pwr_sh = sd_diamond(pwr_p - vec2<f32>(2.0, 5.0), 63.0);
    col = mix(col, col * 0.42, (1.0 - smoothstep(-2.0, 12.0, d_pwr_sh)) * 0.7);
    let d_pwr = sd_diamond(pwr_p, 63.0);
    let pwr_fill = 1.0 - smoothstep(-1.0, 1.0, d_pwr);
    let pwr_grad = mix(
        srgb(vec3<f32>(0.82, 0.52, 0.17)),
        srgb(vec3<f32>(0.46, 0.23, 0.05)),
        clamp((pwr_p.y + 56.0) / 112.0, 0.0, 1.0)
    );
    // Subtle bevel highlight on upper facets
    let pwr_facet = smoothstep(20.0, -40.0, pwr_p.x + pwr_p.y) * 0.10;
    col = mix(col, pwr_grad + vec3<f32>(pwr_facet), pwr_fill);
    let pwr_rim = 1.0 - smoothstep(0.9, 2.8, abs(d_pwr));
    let pwr_in = 1.0 - smoothstep(0.6, 1.8, abs(d_pwr + 7.5));
    col = mix(col, brass_light, pwr_rim * 0.96);
    col = mix(col, srgb(vec3<f32>(0.96, 0.80, 0.48)), pwr_in * 0.55);

    // 10. Bottom-Right HP Badge: Sturdy Crimson-Ruby Heater Shield (center: 548, 810)
    let hp_c = vec2<f32>(548.0, 810.0);
    let hp_p = px - hp_c;
    let d_hp_sh = sd_shield(hp_p - vec2<f32>(2.0, 5.0), 60.0);
    col = mix(col, col * 0.42, (1.0 - smoothstep(-2.0, 12.0, d_hp_sh)) * 0.7);

    let d_hp = sd_shield(hp_p, 60.0);
    let hp_fill = 1.0 - smoothstep(-1.0, 1.0, d_hp);
    let hp_grad = mix(
        srgb(vec3<f32>(0.64, 0.13, 0.18)),
        srgb(vec3<f32>(0.34, 0.05, 0.09)),
        clamp((hp_p.y + 48.0) / 100.0, 0.0, 1.0)
    );
    let hp_sheen = smoothstep(30.0, -38.0, hp_p.x + hp_p.y) * 0.08;
    col = mix(col, hp_grad + vec3<f32>(hp_sheen, hp_sheen * 0.3, hp_sheen * 0.3), hp_fill);
    let hp_rim = 1.0 - smoothstep(0.9, 2.8, abs(d_hp));
    let hp_in = 1.0 - smoothstep(0.6, 1.8, abs(d_hp + 6.5));
    col = mix(col, brass_light, hp_rim * 0.96);
    col = mix(col, srgb(vec3<f32>(0.88, 0.44, 0.44)), hp_in * 0.45);

    // Keep alpha opaque everywhere on badges/frame, transparent outside card & inside portrait hole
    let badge_opaque = max(max(tier_fill, max(pwr_fill, sword_fill)), hp_fill);
    let final_alpha = clamp(max(card_alpha * hole_mask, badge_opaque), 0.0, 1.0);
    return vec4<f32>(col, final_alpha);
}

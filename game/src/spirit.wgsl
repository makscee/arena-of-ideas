#import bevy_sprite::{
    mesh2d_vertex_output::VertexOutput,
    mesh2d_view_bindings::globals,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint_and_facing: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> knobs: array<vec4<f32>, 64>;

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
    return (k - 1.0) * max(scale, min(radii.x, radii.y));
}

fn join_soft(a: f32, b: f32, k: f32) -> f32 {
    let h = max(0.0, k - abs(a-b));
    return min(a, b) - 0.25 * h * h / max(k, 0.0001);
}

// The bell contracts before the tips of the trailing arms follow it.
fn jelly(p: vec2<f32>, t: f32, size: f32, reach: f32) -> f32 {
    let beat = sin(2.8 * t);
    let bell = oval(p - vec2(0.0, 0.13), size + 0.06*beat, 0.76 - 0.07*beat);
    var d = max(bell, -p.y - 0.26 + 0.035*cos(12.0*p.x+t));
    for (var i = -2; i <= 2; i++) {
        let n = f32(i);
        let x = p.x - n*0.31 + 0.12*sin(5.0*p.y + 3.0*t + n)*p.y;
        let y = p.y + 0.44 + 0.08*sin(t*2.8 + n + p.y);
        d = join_soft(d, oval(vec2(x,y), 0.11+0.035*cos(y*9.0), reach - 0.07*abs(n)), 0.115);
    }
    return d;
}

// Each tongue of flame streams away from the face.
fn ember(p: vec2<f32>, t: f32, size: f32, flame: f32) -> f32 {
    var d = length(p) - size;
    for (var i = -3; i <= 3; i++) {
        let n = f32(i);
        let q = turn(p, -n * 0.43 + 0.08*sin(t*4.0+n));
        let x = q.x+0.085*sin(n*3.0+t*5.0+q.y*6.0)*q.y;
        let l = flame + 0.14*sin(n*1.6+t*4.1);
        d = join_soft(d, oval(vec2(x+0.56,q.y), l, 0.145), 0.16);
    }
    return d;
}

fn petals(p: vec2<f32>, t: f32, count: f32, span: f32) -> f32 {
    let angle = polar(p) + 0.23*sin(t*1.4) + t*0.27;
    let sector = 6.283185 / max(1.0, round(abs(count)));
    let a = angle - sector*round(angle/sector);
    let q = length(p) * vec2(cos(a),sin(a));
    let petal = oval(q-vec2(0.76,0.0), span + 0.06*cos(t*3.3), 0.235);
    return join_soft(length(p)-0.68, petal, 0.1);
}

// LAB_FUNCTIONS

fn disc(p: vec2<f32>, radius: f32, edge: f32) -> f32 {
    return 1.0 - smoothstep(radius - edge, radius + edge, length(p));
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let tint = tint_and_facing.rgb;
    let facing = tint_and_facing.w;
    let t = globals.time + 1.7 * facing;
    // The quad spans 3.4 contact radii. Art never changes the contact point.
    let p = (mesh.uv - vec2(0.5)) * vec2(facing, -1.0) * 3.4;
    var d: f32;
    if facing > 0.0 { d = left_form(p,t); } else { d = right_form(p,t); }
    let r = length(p);
    let edge = max(fwidth(d)*0.75, 0.003);
    let body = 1.0 - smoothstep(-edge, edge, d);
    let rim = exp(-24.0 * abs(d));
    let flow = 0.5 + 0.5 * sin(27.0*d + 2.0*sin(5.0*polar(p) + t*2.4) + 3.0*t);
    let ribbons = flow*flow*smoothstep(0.36,0.96,r);
    let glow = exp(-10.5*abs(d))*0.4;
    var rgb = tint*(0.1 + 0.24*r*r + 0.36*ribbons + glow);
    rgb += (tint + vec3(0.38))*rim;
    rgb += vec3(0.16)*disc((p-vec2(-0.31,0.45))*vec2(0.7,1.5),0.12,0.07);

    let blink = smoothstep(0.974, 1.0, cos(1.65*t));
    let eye = (p - vec2(0.21, 0.075 + 0.034*sin(2.0*t)))
        * vec2(1.0, 0.91 / (1.0 - 0.94*blink));
    let pupil = eye - vec2(0.081 + 0.025*sin(t*2.7), 0.035*sin(t*1.8));
    let aa = max(fwidth(r), 0.003);
    rgb = mix(rgb, vec3(0.014), disc(eye,0.34,aa));
    rgb = mix(rgb, vec3(0.97,0.98,1.0), disc(eye,0.29,aa));
    rgb = mix(rgb, 0.42*tint, disc(pupil,0.203,aa));
    rgb = mix(rgb, vec3(0.004,0.006,0.022), disc(pupil,0.154,aa));
    rgb = mix(rgb, vec3(1.0), disc(pupil-vec2(0.055,0.083),0.05,aa));
    let fade = 1.0 - smoothstep(1.28, 1.64, r);
    return vec4(rgb, clamp(max(body, glow+rim),0.0,1.0)*fade);
}

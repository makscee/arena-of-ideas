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
    let nearest_box = length(max(abs(p)-radii,vec2(0.0)));
    let distance = (k - 1.0)*max(scale,min(radii.x,radii.y));
    return select(distance, max(distance, nearest_box), k > 1.0);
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

fn arm(p: vec2<f32>, t: f32, index: f32, reach: f32, width: f32, bend: f32) -> f32 {
    let len = clamp(reach, 0.01, 2.4);
    let u = clamp(p.x / len, 0.0, 1.0);
    let phase = 1.42*t + 0.73*index;
    let spine = bend*u*(0.6*sin(5.65*u-phase) + 0.4*sin(2.42*u+0.64*phase));
    let thickness = clamp(abs(width), 0.001, 0.4)*(1.12-0.97*u);
    return length(p - vec2(u*len, spine)) - thickness*(0.93+0.07*sin(33.0*u-2.0*t));
}

fn leaf(p: vec2<f32>, t: f32, index: f32, reach: f32, width: f32) -> f32 {
    let len = max(0.01,reach);
    let u = clamp(p.x / len,0.0,1.0);
    let phase = t+index*0.5;
    let y = p.y-width*0.4*sin(u*4.0+phase)*u;
    let w = abs(width)*pow(max(0.0,sin(u*3.141593)),0.73)*(0.91+0.12*sin(1.6*phase));
    return max(abs(y)-w, max(-p.x,p.x-len));
}

fn iris(p: vec2<f32>, t: f32, radius: f32) -> f32 {
    let r = max(0.01,radius)*(0.97+0.045*sin(t*2.0));
    return min(length(p)-r,abs(length(p)-1.23*r)-0.005);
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
    let local = (mesh.uv - vec2(0.5)) * vec2(facing, -1.0) * 3.4;
    let p = local - vec2(0.0,0.038*sin(t*2.35));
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
    // Tiny lights drift along the contour beneath the membrane.
    let a = polar(p) + 0.14*t + 0.07*sin(3.0*t+4.0*r);
    let arc = fract(3.5*a/3.14159265 + 0.5)-0.5;
    let lights = vec2(arc, d+0.14+0.025*sin(t*3.0+2.0*a));
    rgb += (tint+vec3(0.42))*disc(lights,0.027,0.018)*smoothstep(0.4,0.7,r);
    rgb += vec3(0.14)*disc(turn(p-vec2(-0.31,0.45),0.52)*vec2(0.7,1.5),0.12,0.07);

    let blink = smoothstep(0.974, 1.0, cos(1.65*t));
    let eye = (p - vec2(0.21, 0.075 + 0.034*sin(2.0*t)))
        * vec2(1.0, 0.91 / (1.0 - 0.94*blink));
    let glance = smoothstep(0.83,0.98,sin(t*1.73));
    let pupil = eye - vec2(0.085 - 0.11*glance, 0.025*sin(t*1.8)+0.05*glance);
    let aa = max(fwidth(r), 0.003);
    rgb = mix(rgb, vec3(0.014), disc(eye,0.34,aa));
    rgb = mix(rgb, vec3(0.97,0.98,1.0), disc(eye,0.29,aa));
    rgb = mix(rgb, 0.42*tint, disc(pupil,0.203,aa));
    rgb = mix(rgb, vec3(0.004,0.006,0.022), disc(pupil,0.154,aa));
    rgb = mix(rgb, vec3(1.0), disc(pupil-vec2(0.055,0.083),0.05,aa));
    let fade = 1.0 - smoothstep(1.28, 1.64, length(local));
    return vec4(rgb, clamp(max(body, glow+rim),0.0,1.0)*fade);
}

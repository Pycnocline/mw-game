// 能量光球和光束：每段是一张朝着相机的胶囊形面片，叠加发光。前面拼接 frame.wgsl。
struct Segment {
    a: vec4<f32>,      // 起点，w 半径
    b: vec4<f32>,      // 终点，w 为 1 是平铺的一片光
    color: vec4<f32>,
}
@group(0) @binding(1) var<uniform> segments: array<Segment, 64>;

struct Glow {
    @builtin(position) clip: vec4<f32>,
    // 以半径为单位：x 横向，y 沿轴，从起点量起。
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) len: f32,
    @location(2) @interpolate(flat) color: vec3<f32>,
    @location(3) @interpolate(flat) sheet: f32,
}

@vertex
fn energy_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Glow {
    let s = segments[i];
    let radius = s.a.w;
    if s.b.w > 0.5 {
        let flat_at = vec2(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
        let spot = s.a.xyz + vec3(flat_at.x, 0., flat_at.y) * radius;
        return Glow(on_film(spot), flat_at, radius, s.color.rgb, 1.);
    }
    let span = s.b.xyz - s.a.xyz;
    let length_ = length(span);
    let ball = length_ < 0.01;
    let mid = (s.a.xyz + s.b.xyz) * 0.5;
    let toward = normalize(mid - g.eye_time.xyz);
    var axis = vec3(0., 1., 0.);
    if !ball { axis = span / length_; }
    var side = cross(toward, axis);
    if dot(side, side) < 1e-4 { side = cross(toward, vec3(1., 0., 0.)); }
    side = normalize(side);
    if ball { axis = normalize(cross(side, toward)); }
    let len = length_ / radius;
    let corner = vec2(f32(v & 1u) * 2. - 1., mix(-1., len + 1., f32(v >> 1u)));
    var at = s.a.xyz + (side * corner.x + axis * corner.y) * radius;
    // 光球往相机挪一点，免得整个埋在炉心的方块里。
    if ball { at -= toward * radius; }
    // 和炉体一起融进天色。
    let clear = 1. - smoothstep(g.range.x, g.range.y, distance(mid, g.eye_time.xyz));
    return Glow(on_film(at), corner, len, s.color.rgb * clear, 0.);
}

// 水面上的蓝光：中间亮，边上化开，里面有缓慢游动的水纹。`len` 是半径，水纹大小按格算。
fn sheet_light(p: Glow) -> vec3<f32> {
    let d = min(length(p.at), 1.);
    let q = p.at * p.len;
    let t = g.eye_time.w * 0.6;
    let a = sin(q.x * 1.3 + 1.7 * sin(q.y * 0.9 + t)) + sin(q.y * 1.5 + 1.7 * sin(q.x * 0.8 - t));
    let ripple = pow(1. - abs(a) * 0.5, 4.);
    let halo = (1. - d * d) * (1. - 0.45 * d);
    return p.color * halo * (0.75 + 0.35 * ripple) + vec3(0.25, 0.4, 0.45) * p.color.b * halo * halo * ripple * 0.5;
}

@fragment
fn energy_fs(p: Glow) -> @location(0) vec4<f32> {
    if p.sheet > 0.5 { return shown_light(sheet_light(p)); }
    let past = max(max(-p.at.y, p.at.y - p.len), 0.);
    let t = g.eye_time.w;
    let beam = p.len > 0.;
    // 光束轻轻摆动，边上缠两股细丝，远端渐隐；光球只做脉动。
    var x = p.at.x;
    if beam { x += 0.07 * sin(p.at.y * 0.8 - t * 3.) + 0.04 * sin(p.at.y * 2.3 + t * 5.); }
    let d = min(length(vec2(x, past)), 1.);
    let pulse = 0.9 + 0.1 * sin(t * 2.1);
    var flow = 1.;
    var strand = 0.;
    var fade = 1.;
    if beam {
        flow = 0.75 + 0.2 * sin(p.at.y * 1.7 - t * 9.) + 0.1 * sin(p.at.y * 0.43 - t * 4.);
        let swing = 0.38 * sin(p.at.y * 0.9 - t * 4.);
        let a = p.at.x - swing;
        let b = p.at.x + swing;
        strand = (exp(-a * a * 90.) + exp(-b * b * 90.)) * 0.45 * (1. - d);
        // 很长的光束（冲天那道）后半段化开。
        if p.len > 20. { fade = 1. - smoothstep(0.35, 1., p.at.y / p.len); }
    }
    let core = exp(-d * d * 30.) * select(1., 0.85, beam);
    let halo = (1. - d) * (1. - d) * (1. - d * 0.3);
    let soft = select(0.55, 0.9, !beam);
    let tint = p.color * (halo * soft + strand);
    let light = (tint + mix(p.color, vec3(1.), 0.7) * core) * pulse * flow * fade;
    return shown_light(light);
}

fn shown_light(light: vec3<f32>) -> vec4<f32> {
    // 线性输出时给到大于 1，让光晕后处理接得上。
    if linear_output() { return vec4(light * light * 2.4, 0.); }
    let shown = select(light, pow(light, vec3(2.2)), g.range.z > 0.5);
    return vec4(shown, 0.);
}

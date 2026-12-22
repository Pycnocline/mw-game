// 能量光球和光束：每段是一张朝着相机的胶囊形面片，叠加发光。前面拼接 frame.wgsl。
struct Segment {
    a: vec4<f32>,      // 起点，w 半径
    b: vec4<f32>,      // 终点
    color: vec4<f32>,
}
@group(0) @binding(1) var<uniform> segments: array<Segment, 64>;

struct Glow {
    @builtin(position) clip: vec4<f32>,
    // 以半径为单位：x 横向，y 沿轴，从起点量起。
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) len: f32,
    @location(2) @interpolate(flat) color: vec3<f32>,
}

@vertex
fn energy_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Glow {
    let s = segments[i];
    let radius = s.a.w;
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
    return Glow(g.view_proj * vec4(at, 1.), corner, len, s.color.rgb);
}

@fragment
fn energy_fs(p: Glow) -> @location(0) vec4<f32> {
    let past = max(max(-p.at.y, p.at.y - p.len), 0.);
    let d = min(length(vec2(p.at.x, past)), 1.);
    // 亮芯加一圈柔光，缓慢脉动；沿光束有流动的明暗。
    let pulse = 0.9 + 0.1 * sin(g.eye_time.w * 2.1);
    var flow = 1.;
    if p.len > 0. { flow = 0.85 + 0.15 * sin(p.at.y * 1.7 - g.eye_time.w * 9.); }
    let core = exp(-d * d * 22.);
    let halo = (1. - d) * (1. - d);
    let soft = select(0.55, 0.9, p.len == 0.);
    let light = (p.color * halo * soft + mix(p.color, vec3(1.), 0.7) * core) * pulse * flow;
    // 线性输出时给到大于 1，让光晕后处理接得上。
    if linear_output() { return vec4(light * light * 2.4, 0.); }
    let shown = select(light, pow(light, vec3(2.2)), g.range.z > 0.5);
    return vec4(shown, 0.);
}

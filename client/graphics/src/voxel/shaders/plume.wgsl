// 冷却塔白汽：每处若干团朝着相机的软面片，从汽口升起、随风飘斜、边长大边变淡。
// 没有顶点缓冲，每团按编号取哈希。前面拼接 frame.wgsl。
struct Mouth {
    a: vec4<f32>,       // 汽口中心，w 半径
    info: vec4<f32>,    // x 浓淡 0..1
}
@group(0) @binding(1) var<uniform> mouths: array<Mouth, 16>;

const PUFFS = 44u;
// 一团从冒出到散尽的秒数。
const LIFE = 26.;
// 高处的风，格每平方格高度。
const DRIFT = vec3(0.0052, 0., 0.0024);

struct Puff {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) alpha: f32,
    @location(2) @interpolate(flat) seed: vec2<f32>,
    @location(3) @interpolate(flat) size: f32,
    // 面片朝右、朝上与太阳方向的夹角，用来给一侧打光。
    @location(4) @interpolate(flat) sun: vec2<f32>,
}

@vertex
fn plume_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Puff {
    let m = mouths[i / PUFFS];
    let k = i % PUFFS;
    let strength = m.info.x;
    let turn = g.eye_time.w / LIFE + f32(k) / f32(PUFFS);
    let age = fract(turn);
    // 每一轮换个样子；取模免得数字太大。
    let id = vec2(i32(k), i32(floor(turn)) % 4096);
    let r = m.a.w;
    let spin = cell_hash(id) * 6.2832;
    let off = sqrt(cell_hash(id + vec2(97, 0))) * r * 0.55;
    let height = age * (44. + 46. * strength);
    let size = r * 0.62 + age * (8. + 12. * strength);
    let around = vec3(cos(spin), 0., sin(spin)) * off;
    let lean = DRIFT * height * height;
    let middle = m.a.xyz + vec3(0., height, 0.) + around + lean;
    let toward = normalize(middle - g.eye_time.xyz);
    var side = cross(toward, vec3(0., 1., 0.));
    if dot(side, side) < 1e-4 { side = vec3(1., 0., 0.); }
    side = normalize(side);
    let up = cross(side, toward);
    let corner = vec2(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
    // 越往上越淡，刚出口也淡入；贴着镜头的不画，免得糊住整个画面。
    let near = smoothstep(size * 0.4, size * 1.6, distance(middle, g.eye_time.xyz));
    let fade = smoothstep(0., 0.07, age) * pow(1. - age, 1.4);
    let spot = middle + (side * corner.x + up * corner.y) * size;
    let sun = vec2(dot(side, g.sun.xyz), dot(up, g.sun.xyz));
    return Puff(on_film(spot), corner, (0.35 + 0.65 * sqrt(strength)) * smoothstep(0., 0.1, strength) * fade * near * 0.9, vec2<f32>(id * vec2(17, 31)), size, sun);
}

fn wisp(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = smoothstep(vec2(0.), vec2(1.), fract(p));
    return mix(
        mix(cell_hash(c), cell_hash(c + vec2(1, 0)), f.x),
        mix(cell_hash(c + vec2(0, 1)), cell_hash(c + vec2(1, 1)), f.x),
        f.y);
}

@fragment
fn plume_fs(p: Puff) -> @location(0) vec4<f32> {
    let q = p.at * 2.2 + p.seed;
    let rough = wisp(q) * 0.65 + wisp(q * 2.3 + 11.) * 0.35;
    let d = length(p.at) + (rough - 0.5) * 0.75;
    let a = p.alpha * smoothstep(0.95, 0.3, d);
    if a < 0.004 || dot(p.at, p.at) > 1. { discard; }
    // 朝太阳的一侧亮，背面和底下偏灰蓝；夜里只剩天色。
    let lit = clamp(0.55 + 0.45 * dot(p.at, p.sun) + (rough - 0.5) * 0.3, 0., 1.);
    let day = g.sun.w * sun_through();
    let sky = mix(g.horizon.rgb, g.zenith.rgb, 0.35);
    // 汽本身是白的：白天把天空的蓝去掉大半。
    let grey = mix(sky, vec3(dot(sky, vec3(0.3, 0.59, 0.11))), 0.5 * day);
    let shade = grey * 0.85 + vec3(0.12) * g.sun.w;
    let bright = mix(sky, vec3(0.98, 0.99, 1.), 0.35 + 0.65 * day);
    let edge = 1. - smoothstep(0.8, 1., dot(p.at, p.at));
    return vec4(encode(mix(shade, bright, lit)).rgb, a * edge);
}

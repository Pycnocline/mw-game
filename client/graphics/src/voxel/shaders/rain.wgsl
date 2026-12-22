// 雨丝和落地的水花。没有顶点缓冲：每个实例按编号取哈希，在相机周围的一个盒子里循环下落。
// 前面拼接 frame.wgsl。
struct Rain {
    info: vec4<f32>,                  // x 雨的大小 0..1，yz 风把雨丝吹斜的比例
    cover: array<vec4<f32>, 256>,     // 各列露天的最低高度，见 mw-scene 的 rain.rs
}
@group(0) @binding(1) var<uniform> rain: Rain;

const SIDE = 32;
const BOX = vec3(24., 20., 24.);
const SPEED = 19.;
const LENGTH = 0.75;
const HALF_WIDTH = 0.007;
const SPLASH_SECONDS = 0.35;

struct Drop {
    @builtin(position) clip: vec4<f32>,
    // 雨丝：x 横向 -1..1，y 沿雨丝 0..1。水花：离中心 -1..1。
    @location(0) at: vec2<f32>,
    @location(1) fade: f32,
    @location(2) @interpolate(flat) ring: f32,
}

fn random(i: u32, k: i32) -> f32 {
    return cell_hash(vec2(i32(i), k));
}

fn ground(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p)) & vec2(SIDE - 1);
    let i = c.y * SIDE + c.x;
    return rain.cover[i / 4][i % 4];
}

// 把盒子里的位置搬到离相机最近的那一份。
fn around(p: vec3<f32>) -> vec3<f32> {
    return g.eye_time.xyz + (fract((p - g.eye_time.xyz) / BOX) - 0.5) * BOX;
}

fn hidden() -> Drop {
    return Drop(vec4(0., 0., -1., 1.), vec2(0.), 0., 0.);
}

@vertex
fn rain_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Drop {
    let corner = vec2(f32(v & 1u), f32(v >> 1u));
    if i % 5u == 0u { return splash(i, corner * 2. - 1.); }
    let eye = g.eye_time.xyz;
    let fall = g.eye_time.w * SPEED * (0.85 + 0.3 * random(i, 3)) / BOX.y;
    var p = around(vec3(random(i, 0), random(i, 1) - fract(fall), random(i, 2)) * BOX);
    let slant = vec3(rain.info.y, 1., rain.info.z);
    p = around(vec3(p.x + slant.x * p.y, p.y, p.z + slant.z * p.y));
    let low = ground(p.xz);
    if p.y + LENGTH <= low { return hidden(); }
    let along = max(corner.y, (low - p.y) / LENGTH);
    let toward = p - eye;
    let far = length(toward.xz);
    // 至少约一个像素宽，细过它就改为变淡，远处不闪。
    let wide = max(HALF_WIDTH, length(toward) * 0.0007);
    let side = normalize(cross(toward, slant));
    let at = p + slant * along * LENGTH + side * (corner.x * 2. - 1.) * wide;
    let fade = smoothstep(0.5, 1.6, far) * (1. - smoothstep(8., 12., far)) * HALF_WIDTH / wide;
    return Drop(g.view_proj * vec4(at, 1.), vec2(corner.x * 2. - 1., along), fade, 0.);
}

fn splash(i: u32, corner: vec2<f32>) -> Drop {
    let eye = g.eye_time.xyz;
    let turn = g.eye_time.w / SPLASH_SECONDS + random(i, 4);
    // 每一朵换个地方。取模免得数字太大。
    let k = i32(floor(turn)) % 4096 * 2 + 16;
    let p = around(vec3(random(i, k), 0., random(i, k + 1)) * BOX);
    let low = ground(p.xz);
    let far = length(p.xz - eye.xz);
    // 找不到地面的列，以及相机上方的屋顶，都不画。
    if low < eye.y - 15. || low > eye.y { return hidden(); }
    let age = fract(turn);
    let size = 0.03 + 0.10 * age;
    let at = vec3(p.x + corner.x * size, low + 0.02 + far * 0.002, p.z + corner.y * size);
    return Drop(g.view_proj * vec4(at, 1.), corner, (1. - age) * (1. - smoothstep(7., 12., far)), 1.);
}

fn opacity(d: Drop) -> f32 {
    if d.ring > 0.5 {
        let r = length(d.at);
        return 0.45 * d.fade * smoothstep(0.45, 0.75, r) * (1. - smoothstep(0.75, 1., r));
    }
    return 0.62 * d.fade * (1. - d.at.x * d.at.x) * smoothstep(1., 0.3, d.at.y);
}

@fragment
fn rain_fs(d: Drop) -> @location(0) vec4<f32> {
    // 雨丝透出后面的天色，比天空略亮；夜里跟着暗下去。
    let c = mix(g.horizon.rgb, vec3(0.90, 0.95, 1.) * min(g.sun.w * 1.2, 1.), 0.7);
    // 夜里只剩一点反光；不比四周的灯火暗，免得看着像黑线。
    let night = 1. - g.sun.w;
    return vec4(encode(max(c, vec3(0.34, 0.37, 0.42))).rgb, opacity(d) * (1. - 0.6 * night * night));
}

// 时域超分的反应遮罩：雨丝每帧都换地方，不能和上一帧混合。
struct Mask {
    @location(0) motion: vec4<f32>,
    @location(1) reactive: vec4<f32>,
}

@fragment
fn rain_mask(d: Drop) -> Mask {
    if opacity(d) < 0.02 { discard; }
    return Mask(vec4(0.), vec4(0.9));
}

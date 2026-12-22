// 公共部分：全局量、级联尺寸、稀疏探针哈希和方向分格。
struct Frame {
    eye_proj: mat4x4<f32>,
    inv_eye_proj: mat4x4<f32>,
    eye: vec4<f32>,
    sun: vec4<f32>,
    size: vec2<u32>,
    frame: u32,
    stride: u32,
    prev_eye_proj: mat4x4<f32>,
    prev_eye: vec4<f32>,
    sun_color: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: Frame;

const CASCADES = 3u;
const TABLE = 32768u;
const BINS = 524288u;
// 各级的探针上限、在探针缓冲里的起点、射线段终点。
fn capacity(c: u32) -> u32 { return 16384u >> (2u * c); }
fn first_probe(c: u32) -> u32 { return select(select(20480u, 16384u, c == 1u), 0u, c == 0u); }
fn reach(c: u32) -> f32 { return 1.6 * f32(1u << (2u * c)); }
const NONE = 0xffffffffu;
// 超过这个距离不再算间接光。
const RANGE = 48.0;

fn spacing(c: u32) -> f32 { return f32(1u << c); }
fn dirs(c: u32) -> u32 { return 32u << (2u * c); }

fn probe_key(v: vec3<i32>) -> u32 {
    let w = vec3<u32>(v & vec3<i32>(1023));
    return 0x80000000u | w.x | (w.y << 10u) | (w.z << 20u);
}

fn home(key: u32) -> u32 {
    var h = key * 0x9e3779b1u;
    h ^= h >> 15u;
    return h & (TABLE - 1u);
}

// 方向按等面积分格：u 绕竖轴，v 从上到下。下一级每格正好分成这一级的四格。
fn grid_of(c: u32) -> vec2<u32> { return vec2<u32>(8u << c, 4u << c); }

fn direction(c: u32, cell: vec2<u32>) -> vec3<f32> {
    let g = vec2<f32>(grid_of(c));
    let phi = (f32(cell.x) + 0.5) / g.x * 6.2831853;
    let y = 1.0 - 2.0 * (f32(cell.y) + 0.5) / g.y;
    let r = sqrt(max(0.0, 1.0 - y * y));
    return vec3<f32>(r * cos(phi), y, r * sin(phi));
}

fn bin_of(c: u32, d: vec3<f32>) -> u32 {
    let g = grid_of(c);
    let phi = fract(atan2(d.z, d.x) / 6.2831853 + 1.0);
    let x = min(u32(phi * f32(g.x)), g.x - 1u);
    let y = min(u32((1.0 - d.y) * 0.5 * f32(g.y)), g.y - 1u);
    return y * g.x + x;
}

fn world_at(pixel: vec2<f32>, depth: f32) -> vec3<f32> {
    let uv = pixel / vec2<f32>(u.size);
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let p = u.inv_eye_proj * clip;
    return p.xyz / p.w + u.eye.xyz;
}

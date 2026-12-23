// 爆炸的画面：场里的火、烟、尘按固定的小方格画成一个个小方块，和世界的方块同一个朝向。
struct Uniform {
    eye_proj: mat4x4<f32>,
    inv: mat4x4<f32>,
    eye: vec4<f32>,      // w 秒
    sun: vec4<f32>,      // w 直射光占地面受光的几成
    origin: vec4<f32>,   // 场的最小角，w 格子边长
    counts: vec4<f32>,   // 炸点、引信、还有没有烟、闪光
    bursts: array<vec4<f32>, 32>,
    ages: array<vec4<f32>, 32>,
    fuses: array<vec4<f32>, 4>,
    size: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: Uniform;
@group(0) @binding(1) var field: texture_3d<f32>;     // 火温、烟、尘、余温
@group(0) @binding(2) var glow: texture_3d<f32>;      // 太阳光、火光、空、天光
@group(0) @binding(3) var coarse: texture_3d<f32>;
@group(0) @binding(4) var noise: texture_3d<f32>;
@group(0) @binding(5) var smooth_: sampler;
@group(0) @binding(6) var clamped: sampler;
@group(0) @binding(7) var wall: texture_3d<f32>;
struct Lamps { sums: array<u32, 32>, middle: vec4<f32>, lamps: array<vec4<f32>, 8> }
@group(0) @binding(8) var<storage, read> fires: Lamps;
@group(1) @binding(0) var depth_map: texture_depth_2d;
@group(1) @binding(1) var albedo_map: texture_2d<f32>;
@group(1) @binding(2) var shape_map: texture_2d<f32>;
@group(1) @binding(3) var material_map: texture_2d<f32>;

const CELLS = vec3<f32>(96., 80., 96.);
// 画的方块和场里的格子一样大：块大些、少些，看着才不碎。
const FINE = 1.;
const BRICK = 4.;
// 材质层里的暗号，表示这个像素是烟或火星，不是地面。
const MARK = 5. / 255.;

@vertex fn full_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

fn hash3(p: vec3<i32>) -> f32 {
    var h = u32(p.x) * 0x8da6b343u ^ u32(p.y) * 0xd8163841u ^ u32(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.;
}

fn fold(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let q = select((1. - abs(p.yx)) * select(vec2(-1.), vec2(1.), p >= vec2(0.)), p, n.z >= 0.);
    return q * 0.5 + 0.5;
}
fn unfold(q: vec2<f32>) -> vec3<f32> {
    let p = q * 2. - 1.;
    var n = vec3(p, 1. - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.);
    n.x += select(t, -t, n.x >= 0.);
    n.y += select(t, -t, n.y >= 0.);
    return normalize(n);
}

// 相对相机的位置。
fn from_eye(at: vec2<f32>, depth: f32) -> vec3<f32> {
    let q = at / u.size.xy;
    let p = u.inv * vec4(q.x * 2. - 1., 1. - q.y * 2., depth, 1.);
    return p.xyz / p.w;
}

// 场里一点的火温、烟、尘，都折到 0 到 1。
fn look(q: vec3<f32>) -> vec3<f32> {
    let m = textureSampleLevel(field, clamped, q, 0.);
    return clamp(m.xyz / vec3(1.25, 1.6, 1.6), vec3(0.), vec3(1.));
}

// 雨丝、雪花和落地的水花。没有顶点缓冲：每个实例按编号取哈希，在相机周围的一个盒子里循环下落。
// 前面拼接 frame.wgsl。
struct Rain {
    info: vec4<f32>,                  // x 雨的大小 0..1，yz 风把雨丝吹斜的比例，w 雨丝有多粗，1 为平常
    cover: array<vec4<f32>, 256>,     // 各列露天的最低高度，见 mw-scene 的 rain.rs
    snow: array<vec4<u32>, 8>,        // 每行一个字，第 x 位表示该列下雪
}
@group(0) @binding(1) var<uniform> rain: Rain;

const SIDE = 32;
// 水平边长能整除 4096：渲染原点每次挪 4096 格的倍数，雨滴和水花不会换地方。
const BOX = vec3(25.6, 20., 25.6);
const SPEED = 19.;
const LENGTH = 0.75;
// 最高档的雨丝更短，也不画贴着镜头的：那几根在画面上又长又直，像划痕。
const FINE_LENGTH = 0.34;
const FINE_GLINT = 4.5;
// 风也把它吹得更斜。
const FINE_SLANT = 2.2;
const HALF_WIDTH = 0.007;
const SPLASH_SECONDS = 0.35;
const SNOW_SPEED = 1.6;
const FLAKE = 0.028;

struct Drop {
    @builtin(position) clip: vec4<f32>,
    // 雨丝：x 横向 -1..1，y 沿雨丝 0..1。水花和雪花：离中心 -1..1。
    @location(0) at: vec2<f32>,
    @location(1) fade: f32,
    // 0 雨丝，1 水花，2 雪花。
    @location(2) @interpolate(flat) shape: f32,
}

fn fine() -> bool { return rain.info.w < 0.9; }

fn random(i: u32, k: i32) -> f32 {
    return cell_hash(vec2(i32(i), k));
}

fn ground(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p)) & vec2(SIDE - 1);
    let i = c.y * SIDE + c.x;
    return rain.cover[i / 4][i % 4];
}

fn snowy(p: vec2<f32>) -> bool {
    let c = vec2<i32>(floor(p)) & vec2(SIDE - 1);
    return (rain.snow[c.y / 4][c.y % 4] >> u32(c.x) & 1u) != 0u;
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
    // 雪花落得慢、左右飘；落在下雪的列里才画。
    let flake = flake_at(i);
    if snowy(flake.xz) { return snow(i, flake, corner * 2. - 1.); }
    if i % 5u == 0u { return splash(i, corner * 2. - 1.); }
    let eye = g.eye_time.xyz;
    let fall = g.eye_time.w * SPEED * (0.85 + 0.3 * random(i, 3)) / BOX.y;
    var p = around(vec3(random(i, 0), random(i, 1) - fract(fall), random(i, 2)) * BOX);
    let blown = rain.info.yz * select(1., FINE_SLANT, fine());
    let slant = vec3(blown.x, 1., blown.y);
    p = around(vec3(p.x + slant.x * p.y, p.y, p.z + slant.z * p.y));
    let low = ground(p.xz);
    let long = select(LENGTH, FINE_LENGTH, fine());
    if snowy(p.xz) || p.y + long <= low { return hidden(); }
    let along = max(corner.y, (low - p.y) / long);
    let toward = p - eye;
    let far = length(toward.xz);
    // 至少约一个像素宽，细过它就改为变淡，远处不闪。
    let thin = HALF_WIDTH * rain.info.w;
    let wide = max(thin, length(toward) * 0.0007);
    let side = normalize(cross(toward, slant));
    let at = p + slant * along * long + side * (corner.x * 2. - 1.) * wide;
    let near = select(vec2(0.5, 1.6), vec2(2., 4.5), fine());
    let fade = smoothstep(near.x, near.y, far) * (1. - smoothstep(8., 12., far)) * thin / wide;
    return Drop(on_film(at), vec2(corner.x * 2. - 1., along), fade, 0.);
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
    if snowy(p.xz) || low < eye.y - 15. || low > eye.y { return hidden(); }
    let age = fract(turn);
    let size = 0.03 + 0.10 * age;
    let at = vec3(p.x + corner.x * size, low + 0.02 + far * 0.002, p.z + corner.y * size);
    return Drop(on_film(at), corner, (1. - age) * (1. - smoothstep(7., 12., far)), 1.);
}

fn flake_at(i: u32) -> vec3<f32> {
    let t = g.eye_time.w;
    let fall = t * SNOW_SPEED * (0.7 + 0.6 * random(i, 3)) / BOX.y;
    let phase = 6.283 * random(i, 5);
    let sway = vec3(sin(t * 0.9 + phase), 0., cos(t * 0.7 + phase)) * 0.35;
    let at = vec3(random(i, 0), random(i, 1) - fract(fall), random(i, 2)) * BOX;
    return around(at + sway);
}

fn snow(i: u32, p: vec3<f32>, corner: vec2<f32>) -> Drop {
    if p.y < ground(p.xz) + FLAKE { return hidden(); }
    let toward = p - g.eye_time.xyz;
    let far = length(toward.xz);
    let size = max(FLAKE * (0.7 + 0.6 * random(i, 6)), length(toward) * 0.0009);
    let right = normalize(cross(toward, vec3(0., 1., 0.)));
    let up = normalize(cross(right, toward));
    let at = p + (right * corner.x + up * corner.y) * size;
    let fade = smoothstep(0.5, 1.6, far) * (1. - smoothstep(8., 12., far));
    return Drop(g.view_proj * vec4(at, 1.), corner, fade, 2.);
}

fn opacity(d: Drop) -> f32 {
    if d.shape > 1.5 {
        return 0.9 * d.fade * (1. - smoothstep(0.5, 1., length(d.at)));
    }
    if d.shape > 0.5 {
        let r = length(d.at);
        return 0.45 * d.fade * smoothstep(0.45, 0.75, r) * (1. - smoothstep(0.75, 1., r));
    }
    return select(0.62, 0.38, fine()) * d.fade * (1. - d.at.x * d.at.x) * smoothstep(1., 0.3, d.at.y);
}

@fragment
fn rain_fs(d: Drop) -> @location(0) vec4<f32> {
    // 雨丝透出后面的天色，比天空略亮；夜里跟着暗下去。
    let c = mix(g.horizon.rgb, vec3(0.90, 0.95, 1.) * min(g.sun.w * 1.2, 1.), 0.7);
    // 夜里只剩一点反光；不比四周的灯火暗，免得看着像黑线。
    let night = 1. - g.sun.w;
    if d.shape > 1.5 {
        let white = max(vec3(0.95, 0.97, 1.) * min(g.sun.w * 1.2, 1.), vec3(0.4, 0.43, 0.5));
        return vec4(encode(white).rgb, opacity(d));
    }
    // 水珠把整片天空的光聚过来，衬着亮云也是亮的，不是一根根灰线。
    let gather = select(1., 1. + FINE_GLINT * g.sun.w, fine());
    return vec4(encode(max(c, vec3(0.34, 0.37, 0.42))).rgb * gather, opacity(d) * (1. - 0.6 * night * night));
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

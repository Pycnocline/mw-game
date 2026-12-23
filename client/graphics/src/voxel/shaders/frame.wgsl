// 低档和高档的公共部分：绑定、效果开关和小工具。各效果的文件只依赖这里。
// 光照在线性空间计算，天空、雾和贴图以显示空间给出，两者用 to_linear 和 tone 换算。
struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,    // xyz 相机，w 秒
    sun: vec4<f32>,         // xyz 指向太阳，w 天光强度 0..1
    fog: vec4<f32>,         // w 效果开关，见 effects.rs
    range: vec4<f32>,       // x 雾起点，y 雾终点，z 颜色写法：0 显示空间，1 目标是 sRGB，2 线性亮度，w 贴图层级偏移
    zenith: vec4<f32>,      // w 晨昏强度 0..1
    horizon: vec4<f32>,
    light_vp: mat4x4<f32>,
    shadow: vec4<f32>,      // x 为 1 时阴影图有效，y 纹素边长，z 覆盖半径（格），w 阴天的程度 0..1
    // 远处的阴影图，只有高档有；字段含义同上，w 是露天地面的湿润 0..1。
    far_vp: mat4x4<f32>,
    far: vec4<f32>,
    // 以视点为原点的视图投影矩阵和它的逆：离世界原点很远时深度也准，写深度的都用它。
    eye_proj: mat4x4<f32>,
    inv_eye_proj: mat4x4<f32>,
    held: vec4<f32>,        // xyz 手里亮着的东西在哪里，w 亮度 0..1
    origin: vec4<i32>,      // xz 渲染原点，单位 4096 格：世界位置 = origin * 4096 + p
                            // w 帧序号，1..64 循环，给逐帧换的随机图案用；没有时域累积时恒为 0，图案要固定
    // 镜头旁边的载具占的范围，里面没有云：世界到以它正中为原点的坐标，和半边长，w 为 0 时没有。
    cabin: mat4x4<f32>,
    cabin_half: vec4<f32>,
}
@group(0) @binding(0) var<uniform> g: Globals;

// 世界里的点在画面上的裁剪坐标。
fn on_film(p: vec3<f32>) -> vec4<f32> { return g.eye_proj * vec4(p - g.eye_time.xyz, 1.); }

const FX_SKY = 1u;
const FX_CLOUDS = 2u;
const FX_SHADOW = 4u;
const FX_LAMP = 8u;
const FX_WATER = 16u;
const FX_LEAVES = 32u;
const FX_SHAFTS = 64u;
// 后处理的两项由 post.wgsl 执行，着色器不看。
const FX_BLOOM = 128u;
const FX_EXPOSURE = 256u;
// 雨由 rain.wgsl 单独画，关掉时不提交。
const FX_RAIN = 512u;
// 材质图的凹凸，只有最高档有。
const FX_RELIEF = 1024u;

fn on(effect: u32) -> bool {
    return (u32(g.fog.w) & effect) != 0u;
}

// 手里的光源传到 `world` 处还剩几成方块光，每格降一级。
fn held_level(world: vec3<f32>) -> f32 {
    return clamp(g.held.w - distance(world, g.held.xyz) / 15., 0., 1.);
}

// 太阳能透过云照下来多少。
fn sun_through() -> f32 { return 1. - 0.92 * g.shadow.w; }

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return c * c;
}

// 线性亮度压到 0..1 再回到显示空间：暗部近似不变，亮部平滑收拢，不会突然过曝。
fn tone(c: vec3<f32>) -> vec3<f32> {
    let v = sqrt(1. - exp(-c * 1.25));
    // 收拢亮部会让颜色发白，补回一点饱和度。
    return mix(vec3(dot(v, vec3(0.30, 0.59, 0.11))), v, 1.16);
}

// 输出线性亮度，色调映射留给后处理（post.wgsl）。
fn linear_output() -> bool { return g.range.z > 1.5; }

// 把显示空间的颜色换回亮度，与后处理的色调映射互逆。
fn untone(c: vec3<f32>) -> vec3<f32> {
    return -log(1. - min(c * c, vec3(0.9975))) / 1.25;
}

fn encode(c: vec3<f32>) -> vec4<f32> {
    let v = clamp(c, vec3(0.), vec3(1.));
    if linear_output() { return vec4(untone(v), 1.); }
    return vec4(select(v, pow(v, vec3(2.2)), g.range.z > 0.5), 1.);
}

// 整数哈希，结果与显卡的浮点精度无关。
fn cell_hash(c: vec2<i32>) -> f32 {
    var h = u32(c.x) * 0x8da6b343u ^ u32(c.y) * 0xd8163841u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.;
}

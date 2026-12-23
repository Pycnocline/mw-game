// 像素运动信息：每个像素的内容上一帧在哪。单位是整幅画面的宽高，指向上一帧，不含抖动。
// 静态世界由深度反推，移动方块、动态模型和会动的格子按上一帧的位置补画，半透明表面写进反应遮罩。
// 草叶和液面摆动的空间频率：约 0.9、0.8、0.7、0.5，取成每 4096 格整数个周期，换渲染原点时不跳。
const WAVES = vec4(587., 521., 456., 326.) * (6.28318530718 / 4096.);
struct Reprojection {
    world: mat4x4<f32>,   // 本帧裁剪坐标（深度先减一）→ 上一帧裁剪坐标
    sky: mat4x4<f32>,     // 同上，忽略视点平移
    raster: mat4x4<f32>,  // 主通道的绘制矩阵，以本帧视点为原点，含抖动
    now: mat4x4<f32>,     // 以本帧视点为原点，不含抖动
    was: mat4x4<f32>,     // 以上一帧视点为原点
    eye: vec4<f32>,       // w 是那一帧的时间，秒
    eye_was: vec4<f32>,
    size_jitter: vec4<f32>, // 绘制尺寸，抖动（裁剪坐标）
    planes: vec4<f32>,      // 近、远裁剪面
    aim: mat4x4<f32>,       // 本帧裁剪坐标（含抖动）→ 以视点为原点的位置
}
@group(0) @binding(0) var<uniform> r: Reprojection;
@group(0) @binding(1) var depths: texture_depth_2d;
// 云有多远（倒数）、飘多快，见 voxel/shaders/top/clouds.wgsl 的 cloud_pace。没有时是一个 0。
@group(0) @binding(2) var clouds: texture_2d<f32>;
// 打完光的画面，只用透明度：1 减去它是反光面对历史的不信任程度，见 top/reflection.wgsl 的 mirror_wary。
// 没有时也是一个 0。
@group(0) @binding(3) var painted: texture_2d<f32>;
@group(1) @binding(0) var<storage, read> origins: array<vec4<f32>>;
// 区块所在格子的摆放，见 voxel/spaces.rs。静止世界的恒为单位矩阵。
struct Space { now: mat4x4<f32>, was: mat4x4<f32> }
@group(1) @binding(7) var<uniform> space: Space;

// 物体一帧里移动超过这么多格，就当作前后不是同一个东西。
const LEAP = 4.;
// 玻璃对历史的不信任程度；水面自己会起伏，再高一些。
const TRANSLUCENT = 0.5;
const LIQUID = 0.64;

struct Sheet {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) wary: f32,
}

struct Moving {
    @builtin(position) clip: vec4<f32>,
    @location(0) now: vec4<f32>,
    @location(1) was: vec4<f32>,
    // 对历史的不信任程度，只有火苗用；接它的只有摆动那一遍。
    @location(2) @interpolate(flat) wary: f32,
}
struct Target {
    @location(0) motion: vec2<f32>,
    @location(1) reactive: vec4<f32>,
}

// 裁剪坐标之差换成画面比例，y 向下。
fn fraction(d: vec2<f32>) -> vec2<f32> {
    return d * vec2(0.5, -0.5);
}

@vertex fn screen(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return vec4(p, 0., 1.);
}

// 云每秒飘多远，与 clouds.wgsl 的 cloud_drift 一致，motion.rs 的测试核对。
fn cloud_drift(t: f32) -> vec2<f32> { return vec2(t * 1.6, t * 0.5); }

fn cloud_pace(at: vec2<f32>) -> vec2<f32> {
    let size = textureDimensions(clouds);
    return textureLoad(clouds, min(vec2<u32>(at / r.size_jitter.xy * vec2<f32>(size)), size - 1u), 0).xy;
}

// 镜头高过这里，云可能挡在地面前面，见 clouds.wgsl 的 aloft。
const ALOFT = 150.;

// 地面像素上看到的主要是不是前面的云：云挡住得越多、离得越近，这个数越大。
fn veiled(pace: vec2<f32>, ndc: vec2<f32>, d: f32) -> bool {
    if r.eye.y < ALOFT || pace.x <= 0. { return false; }
    let to = r.aim * vec4(ndc, d, 1.);
    return length(to.xyz / to.w) * pace.x > 1.;
}

// 天空像素上一帧在哪。日月和星星只随转头动，云还要算上人的移动和自己的飘动。
fn heavens(pace: vec2<f32>, ndc: vec2<f32>) -> vec4<f32> {
    if pace.x <= 0. { return r.sky * vec4(ndc, 0., 1.); }
    let far = r.aim * vec4(ndc, 0.5, 1.);
    // 各项都除以距离，远到无穷时就只剩方向。
    let drift = cloud_drift(r.eye.w - r.eye_was.w) * pace.y;
    let was = normalize(far.xyz / far.w) + (r.eye.xyz - r.eye_was.xyz) * pace.x + vec3(drift.x, 0., drift.y);
    return r.was * vec4(was, pace.x);
}

@fragment fn still(@builtin(position) at: vec4<f32>) -> Target {
    let d = textureLoad(depths, vec2<i32>(at.xy), 0);
    let ndc = (at.xy / r.size_jitter.xy * 2. - 1.) * vec2(1., -1.);
    let clip = vec4(ndc, d - 1., 1.);
    var back: vec4<f32>;
    let pace = cloud_pace(at.xy);
    if d >= 1. || veiled(pace, ndc, d) { back = heavens(pace, ndc); } else { back = r.world * clip; }
    var motion = vec2(0.);
    if back.w > 0. { motion = fraction(back.xy / back.w - (ndc - r.size_jitter.zw)); }
    let kept = textureLoad(painted, min(vec2<u32>(at.xy), textureDimensions(painted) - 1u), 0).a;
    return Target(motion, vec4(select(0., 1. - kept, kept > 0. && kept < 1.)));
}

fn moving(p: vec3<f32>, q: vec3<f32>, leap: bool) -> Moving {
    let q2 = select(q, p, leap);
    return Moving(
        r.raster * vec4(p - r.eye.xyz, 1.),
        r.now * vec4(p - r.eye.xyz, 1.),
        r.was * vec4(q2 - r.eye_was.xyz, 1.),
        0.);
}

fn orient(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2. * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

struct Cube {
    @location(0) corner: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) size: vec3<f32>,
    @location(5) turn: vec4<f32>,
    @location(6) center_was: vec3<f32>,
    @location(7) size_was: vec3<f32>,
    @location(8) turn_was: vec4<f32>,
}
@vertex fn cube(c: Cube) -> Moving {
    let p = c.center + orient(c.turn, c.corner * c.size);
    let q = c.center_was + orient(c.turn_was, c.corner * c.size_was);
    return moving(p, q, distance(c.center, c.center_was) > LEAP);
}

@vertex fn model(@location(0) p: vec3<f32>, @location(1) q: vec3<f32>) -> Moving {
    return moving(p, q, distance(p, q) > LEAP);
}

// 会动的格子里的方块。先后两次的摆放都在缓冲里，接不上的那一帧由渲染器跳过。
@vertex fn carried(@location(0) pos: vec3<f32>, @location(1) a: vec4<u32>,
                   @builtin(instance_index) inst: u32) -> Moving {
    if ((a.w >> 2u) & 1u) != 0u { return swinging(pos + origins[inst].xyz); }
    var p = vec4(pos + origins[inst].xyz, 1.);
    // 岩浆这类不透明的液面同样低一些。
    if ((a.w >> 2u) & 2u) != 0u { p.y -= 0.1; }
    return moving((space.now * p).xyz, (space.was * p).xyz, false);
}

// 成批的部件：同一个顶点套本帧和上一帧的姿态。
struct Part {
    @location(3) x: vec4<f32>,
    @location(4) y: vec4<f32>,
    @location(5) z: vec4<f32>,
    @location(7) x_was: vec4<f32>,
    @location(8) y_was: vec4<f32>,
    @location(9) z_was: vec4<f32>,
}
@vertex fn part(@location(0) pos: vec3<f32>, m: Part) -> Moving {
    let v = vec4(pos, 1.);
    let p = vec3(dot(m.x, v), dot(m.y, v), dot(m.z, v));
    let q = vec3(dot(m.x_was, v), dot(m.y_was, v), dot(m.z_was, v));
    return moving(p, q, distance(p, q) > LEAP);
}

// 只在这个表面就是画面上看到的那一层时写：镂空处和被挡住处保留背景的运动。
@fragment fn shifted(i: Moving) -> Target {
    let d = textureLoad(depths, vec2<i32>(i.clip.xy), 0);
    let seen = r.planes.x * r.planes.y / (r.planes.y - d * (r.planes.y - r.planes.x));
    if abs(seen - i.now.w) > 0.02 + 0.002 * i.now.w || i.was.w <= 0. { discard; }
    return Target(fraction(i.was.xy / i.was.w - i.now.xy / i.now.w), vec4(i.wary));
}

// 随风摆动后的位置。算式须与主着色器 surface.wgsl 的 placed 一致，motion.rs 的测试核对。
fn swung(at: vec3<f32>, t: f32) -> vec3<f32> {
    var p = at;
    p.x += sin(t * 1.7 + p.z * WAVES.x + p.y) * 0.04;
    p.z += cos(t * 1.3 + p.x * WAVES.y) * 0.04;
    return p;
}

fn swinging(p: vec3<f32>) -> Moving {
    let now = space.now * vec4(swung(p, r.eye.w), 1.);
    let was = space.was * vec4(swung(p, r.eye_was.w), 1.);
    return moving(now.xyz, was.xyz, false);
}

// 火苗每一帧都在变形，历史对不上：几乎只信这一帧。
const FLAME = 0.8;

// 不透明区块里只补画会摆动的面和火苗，其余移出画面。
@vertex fn sway(@location(0) pos: vec3<f32>, @location(1) a: vec4<u32>,
                @builtin(instance_index) inst: u32) -> Moving {
    let p = pos + origins[inst].xyz;
    // 标志 FLAME（32|发光）且不是液面，见 voxel/vertex.rs。
    if ((a.w >> 2u) & 38u) == 36u {
        var o = moving((space.now * vec4(p, 1.)).xyz, (space.was * vec4(p, 1.)).xyz, false);
        o.wary = FLAME;
        return o;
    }
    if ((a.w >> 2u) & 1u) == 0u { return Moving(vec4(2., 2., 2., 1.), vec4(1.), vec4(1.), 0.); }
    return swinging(p);
}

@vertex fn sheet(@location(0) pos: vec3<f32>, @location(1) a: vec4<u32>,
                 @builtin(instance_index) inst: u32) -> Sheet {
    var p = pos + origins[inst].xyz;
    let liquid = ((a.w >> 2u) & 2u) != 0u;
    // 液面比方块顶低一些，还会起伏，与主着色器一致；水位差一点，水边那条线就漏标。
    let t = r.eye.w;
    if liquid {
        p.y += sin(t * 1.1 + p.x * WAVES.z + p.z * WAVES.w) * 0.03 - 0.1;
    }
    return Sheet(r.raster * vec4((space.now * vec4(p, 1.)).xyz - r.eye.xyz, 1.), select(TRANSLUCENT, LIQUID, liquid));
}
@fragment fn wary(i: Sheet) -> Target {
    return Target(vec2(0.), vec4(i.wary));
}

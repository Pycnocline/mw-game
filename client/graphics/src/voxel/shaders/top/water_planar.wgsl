// 平面倒影：从主水面底下翻上来看的一张画面（镜头在水里时是从上面翻下去看），画法见 voxel/water/planar.rs。
struct PlanarView {
    eye_proj: mat4x4<f32>, // 以 eye 为原点
    rays: Lens,
    eye: vec4<f32>, // 倒过来的视点；w 是水面高度，没有这张时非常低
}
// 各处的水有几成像海、是什么水色，算法见 voxel/water/seas.rs。每格一个区块列，四个数挤在一起。
const SEA_MAP = 64;
struct Seas {
    corner: vec4<f32>, // 左上角是哪一列；z 是远海的水面高度，没有时非常高
    cells: array<vec4<u32>, SEA_MAP * SEA_MAP / 4>,
}
struct Planar {
    views: array<PlanarView, 2>,
    lively: array<vec4<f32>, 4>, // 几个高度的水面：x 高度，y 波纹是大海的几分之几
    sunk: vec4<f32>, // 镜头头顶的水：高度（不在水里时非常低）、天光、方块光，w 空着
    seas: Seas,
}
@group(2) @binding(8) var<uniform> planar: Planar;
@group(2) @binding(9) var planar_color: texture_2d_array<f32>;
@group(2) @binding(10) var planar_depth: texture_depth_2d_array;

// 没有东西挡着的反射光线当作在这么远处碰上。
const OPEN_SKY = 2000.;

// 灯在水里的倒影按多亮的灯算（开方后的倍数）。画面上的灯为了看清花纹压得不刺眼，
// 照这个亮度倒映、再被波纹打散，就淹没在天光里了。
const LAMP_LIFT = 1.7;

// 画倒影用的几何：和 solid_fs 一样，只是去掉水面这一边的部分。
@fragment fn planar_fs(i: Solid) -> Layers {
    var seen = solid_layers(i);
    seen.light.z = min(seen.light.z * LAMP_LIFT, 1.);
    return above_water(i, seen);
}
@fragment fn planar_frame_fs(i: Solid) -> Layers { return above_water(i, frame_layers(i)); }

fn above_water(i: Solid, seen: Layers) -> Layers {
    let to = from_eye(i.clip.xy * vec2(lens.right.w, lens.down.w), i.clip.z);
    // 往水面那一侧多留一个半像素，远处的水边才不会漏出一线天；远处的深度也分不清这么小的高低。
    let lap = 1.5 * length(lens.down.xyz) * lens.down.w * ahead_of(i.clip.z);
    let side = select(1., -1., g.eye_time.y > lens.corner.w);
    if (g.eye_time.y + to.y - lens.corner.w) * side < -lap { discard; }
    return seen;
}

// 最小的水塘波纹有多大，与 levels.rs 相同。
const STILL = 0.3;

// 这处水面的波纹有多大：1 是大海，水塘小得多。
fn liveliness(height: f32) -> f32 {
    var size = STILL;
    var near = 0.3;
    for (var k = 0; k < 4; k++) {
        let off = abs(height - planar.lively[k].x);
        if off < near {
            near = off;
            size = planar.lively[k].y;
        }
    }
    return size;
}
fn water_cell(c: vec2<i32>) -> vec4<f32> {
    let q = clamp(c, vec2(0), vec2(SEA_MAP - 1));
    let k = q.y * SEA_MAP + q.x;
    return unpack4x8unorm(planar.seas.cells[k / 4][k % 4]);
}
// 这个地方的水：x 有几成像海，yzw 是第 1 到 3 种水色各占几成。
fn water_at(place: vec3<f32>) -> vec4<f32> {
    let p = place.xz / 16. - 0.5 - planar.seas.corner.xy;
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    return mix(mix(water_cell(c), water_cell(c + vec2(1, 0)), f.x),
        mix(water_cell(c + vec2(0, 1)), water_cell(c + vec2(1, 1)), f.x), f.y);
}
// 河湖是 0，大海是 1。
fn sea_at(place: vec3<f32>) -> f32 { return water_at(place).x; }
// 四张波形图各剩几成。大浪要很长的风程，细波很快就长足；
// 比水塘大又不是海的多是河，水流搅得比同样风吹的海面还碎。
// 大海另加的起伏：长浪高，细波照旧，斜阳下才看得出一道道波纹。
const SWELL = vec4(0.45, 0.4, 0.15, 0.);
fn chop(size: f32, sea: f32) -> vec4<f32> {
    let t = clamp((size - STILL) / (1. - STILL), 0., 1.);
    // 晨雾里河面的波光全靠几格宽的波显出来，多加一两倍。
    let shown = 1. + vec4(0.4, 1.8, 2.2, 1.2) * misty() * risen();
    let stirred = vec4(0.3, 0.9, 1.4, 1.4) * shown * smoothstep(0., 0.35, t) * (1. - sea);
    return (STILL + (1. - STILL) * pow(vec4(t), vec4(1.2, 0.8, 0.35, 0.3))) * (0.85 + stirred + SWELL * sea);
}

// 这处水面该看哪一张倒影，都不合适时为 -1。
// 贴着高处水岸的一圈会高出八分之一格，流水会低一点，也算。
fn on_planar(height: f32) -> i32 {
    let off = abs(vec2(planar.views[0].eye.w, planar.views[1].eye.w) - height);
    if min(off.x, off.y) > 0.15 { return -1; }
    return select(0, 1, off.y < off.x);
}

fn planar_uv(k: i32, p: vec3<f32>) -> vec3<f32> {
    let c = planar.views[k].eye_proj * vec4(p - planar.views[k].eye.xyz, 1.);
    return vec3(vec2(c.x, -c.y) / max(c.w, 1e-3) * 0.5 + 0.5, c.w);
}

// 沿 `dir` 离开 `start` 的光线大约走多远碰上东西。`guess` 是先猜的距离。
fn planar_reach(k: i32, start: vec3<f32>, dir: vec3<f32>, guess: f32) -> f32 {
    let uv = clamp(planar_uv(k, start + dir * guess).xy, vec2(0.), vec2(0.9999));
    let depth = textureLoad(planar_depth, vec2<i32>(uv * vec2<f32>(textureDimensions(planar_depth))), k, 0);
    return planar_depth_reach(k, uv, depth, start, dir);
}
fn planar_depth_reach(k: i32, uv: vec2<f32>, depth: f32, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    if depth >= 1. { return OPEN_SKY; }
    let r = planar.views[k].rays;
    let ahead = r.planes.x * r.planes.y / (r.planes.y - depth * (r.planes.y - r.planes.x));
    let hit = planar.views[k].eye.xyz + (r.corner.xyz + r.right.xyz * uv.x + r.down.xyz * uv.y) * ahead;
    return max(dot(hit - start, dir), 0.);
}

// 平的水面沿 `dir` 大约多远碰上东西，给 planar_seen 当猜测。近处在附近一小片里取最近的：
// 只看一个像素的话，草叶和叶缝之间一会儿近一会儿是天，倒影会碎成一格一格。
// 远处的东西不这么做，不然礁石之间透光的缝会被填上。
fn planar_guess(k: i32, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    let uv = planar_uv(k, start).xy;
    let size = vec2<i32>(textureDimensions(planar_depth));
    let mid = vec2<i32>(clamp(uv, vec2(0.), vec2(0.9999)) * vec2<f32>(size));
    var depth = 1.;
    for (var n = 0; n < 9; n++) {
        let q = clamp(mid + (vec2(n % 3, n / 3) - 1) * GUESS_STEP, vec2(0), size - 1);
        depth = min(depth, textureLoad(planar_depth, q, k, 0));
    }
    let near = planar_depth_reach(k, uv, depth, start, dir);
    if near < GUESS_NEAR { return near; }
    return planar_reach(k, start, dir, 0.);
}
// 取样点隔几个像素；多近（格）才算近处。
const GUESS_STEP = 8;
const GUESS_NEAR = 48.;

// 画面 `uv` 处取颜色用到的四个像素里，最近的那样东西沿 `dir` 离 `start` 多远。
fn nearest_reach(k: i32, uv: vec2<f32>, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    let last = vec2<i32>(textureDimensions(planar_depth)) - 1;
    let corner = vec2<i32>(floor(uv * vec2<f32>(last + 1) - 0.5));
    var depth = 1.;
    for (var n = 0; n < 4; n++) {
        depth = min(depth, textureLoad(planar_depth, clamp(corner + vec2(n & 1, n >> 1u), vec2(0), last), k, 0));
    }
    return planar_depth_reach(k, uv, depth, start, dir);
}

struct Mirrored {
    color: vec4<f32>, // 已乘不透明度；a 为 0 的地方没有东西
    inside: f32,      // 0 表示落在这张画面外，不知道有没有
    reach: f32,       // 离水面多远
}

// 沿 `dir` 看到的倒影。
fn planar_seen(k: i32, start: vec3<f32>, dir: vec3<f32>, guess: f32) -> Mirrored {
    let reach = planar_reach(k, start, dir, guess);
    let at = planar_uv(k, start + dir * reach);
    if at.z <= 0. { return Mirrored(vec4(0.), 0., 0.); }
    let edge = min(at.xy, 1. - at.xy);
    let inside = smoothstep(0., 0.02, edge.x) * smoothstep(0., 0.02, edge.y);
    let color = textureSampleLevel(planar_color, panorama_sampler, at.xy, k, 0.);
    // 猜的距离和最后落点看见的可能不是同一样东西，盖雾要按落点的距离算，
    // 不然草叶缝里映出来的近处的草会当成在天边，蒙上一块灰。
    var away = reach;
    if color.a > 0. { away = nearest_reach(k, at.xy, start, dir); }
    return Mirrored(color * inside, inside, away);
}

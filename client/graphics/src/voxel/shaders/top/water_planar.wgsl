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
    // 晨雾里河面的波光全靠几格宽的波显出来，多加几倍，半格到一格宽的加得最多。
    let shown = 1. + vec4(0.2, 1.2, 3.4, 1.6) * misty() * risen();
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

// 画面 `uv` 处深 `depth` 的那样东西，沿 `dir` 离 `start` 多远。
fn planar_depth_reach(k: i32, uv: vec2<f32>, depth: f32, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    if depth >= 1. { return OPEN_SKY; }
    let r = planar.views[k].rays;
    let ahead = r.planes.x * r.planes.y / (r.planes.y - depth * (r.planes.y - r.planes.x));
    let hit = planar.views[k].eye.xyz + (r.corner.xyz + r.right.xyz * uv.x + r.down.xyz * uv.y) * ahead;
    return max(dot(hit - start, dir), 0.);
}

// 画面 `uv` 处的东西沿 `dir` 离 `start` 多远。
fn planar_look(k: i32, uv: vec2<f32>, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    let at = clamp(uv, vec2(0.), vec2(0.9999));
    let depth = textureLoad(planar_depth, vec2<i32>(at * vec2<f32>(textureDimensions(planar_depth))), k, 0);
    return planar_depth_reach(k, at, depth, start, dir);
}

// 光线在倒影画面里每走几个像素看一次，最多看几次。
const PLANAR_STRIDE = 6.;
const PLANAR_STEPS = 8.;
// 比这近（格）的东西挡住了光线的去处时就当它是那样东西：草丛后面多半还是草。
const PLANAR_CLUMP = 48.;

// 沿 `dir` 离开 `start` 的光线走多远碰上东西。每个波面各找各的：只按平的水面猜一次的话，
// 倒影的边会跟着平水面的边走，树干成了笔直的方条，不会被波纹打碎。
fn planar_reach(k: i32, start: vec3<f32>, dir: vec3<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(planar_depth));
    let near = planar_uv(k, start);
    let far = planar_uv(k, start + dir * OPEN_SKY);
    if near.z <= 0. || far.z <= near.z { return OPEN_SKY; }
    let path = (far.xy - near.xy) * size;
    let steps = clamp(ceil(length(path) / PLANAR_STRIDE), 1., PLANAR_STEPS);
    // 贴着岸脚和礁石脚：东西就在眼前，一步就会迈过去，先看脚下。
    let foot = planar_look(k, near.xy, start, dir);
    let at_foot = foot * far.z / (OPEN_SKY * near.z + foot * (far.z - near.z)) * length(path);
    if at_foot < PLANAR_STRIDE { return foot; }
    var before = 0.;
    var found = OPEN_SKY;
    for (var n = 1.; n <= steps; n += 1.) {
        let s = n / steps;
        let uv = mix(near.xy, far.xy, s);
        if any(uv < vec2(0.)) || any(uv >= vec2(1.)) { break; }
        found = planar_look(k, uv, start, dir);
        // 在画面上走了 s 成时，实际走了多远。
        let gone = s * OPEN_SKY * near.z / (far.z - s * (far.z - near.z));
        // 看见的东西在这一步之内。早就走过了的是从它背后经过，接着找。
        if found > 0. && found <= gone && found >= before * 0.7 { return found; }
        before = gone;
    }
    // 步子太大会漏：平的水面该映出的那样东西，落点对得上就还是它。
    if foot < OPEN_SKY {
        let again = planar_look(k, planar_uv(k, start + dir * foot).xy, start, dir);
        if abs(again - foot) < 0.15 * foot { return again; }
    }
    return select(OPEN_SKY, found, found < PLANAR_CLUMP);
}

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

// 远处的水面照实按波纹打散，礁石和树的倒影就只剩一片糊影，认不出形状。
// 这是画面上的取舍：越远，光线 `d` 越往平水面反射的方向 `still` 收，最多收到只剩 `GATHERED` 成。
const GATHERED = 0.35;
fn gathered(d: vec3<f32>, still: vec3<f32>, far: f32) -> vec3<f32> {
    return normalize(mix(still, d, mix(1., GATHERED, smoothstep(10., 45., far))));
}

// 沿 `dir` 看到的倒影。
fn planar_seen(k: i32, start: vec3<f32>, dir: vec3<f32>) -> Mirrored {
    let reach = planar_reach(k, start, dir);
    let at = planar_uv(k, start + dir * reach);
    if at.z <= 0. { return Mirrored(vec4(0.), 0., 0.); }
    let edge = min(at.xy, 1. - at.xy);
    let inside = smoothstep(0., 0.02, edge.x) * smoothstep(0., 0.02, edge.y);
    if reach >= OPEN_SKY { return Mirrored(vec4(0.), inside, reach); }
    let color = textureSampleLevel(planar_color, panorama_sampler, at.xy, k, 0.);
    // 盖雾按取颜色的四个像素里最近的算，不然草叶边上会蒙上一块灰。
    return Mirrored(color * inside, inside, nearest_reach(k, at.xy, start, dir));
}

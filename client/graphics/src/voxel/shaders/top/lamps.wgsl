// 近处的灯：每盏有六面小阴影图，照到的地方按方向打光、带灯的颜色，照不到的地方留在影子里。
// 其余的灯见 lamps_more.wgsl。图和清单由 voxel/lamp_maps.rs 准备。
const LAMP_COUNT = 8;
const LAMP_MORE = 56;
// 与 lamp_maps.rs 的 NEAR、FAR、EDGE 一致。
const LAMP_NEAR = 0.1;
const LAMP_FAR = 17.;
const LAMP_EDGE = 256.;
// 发光的部分半径多少格，决定影子边缘多软。
const LAMP_SIZE = 0.11;

struct NearLamp {
    at: vec4<f32>,    // 世界坐标，w 照得到的格数
    color: vec4<f32>, // 线性颜色，w 淡入程度，0 不用
    side: vec4<f32>,  // 嵌在地里、墙里的灯朝哪面发光，四面都照的是 0
}
struct NearLamps {
    faces: array<mat4x4<f32>, 6>, // 以灯为原点的六面投影
    lamps: array<NearLamp, LAMP_COUNT>,
    more: array<NearLamp, LAMP_MORE>, // 没有图的灯，`color.w` 是图那边没算到的几成，0 是清单到头
}
@group(2) @binding(0) var<uniform> near: NearLamps;
@group(2) @binding(1) var lamp_maps: texture_depth_2d_array;

fn lamp_face(v: vec3<f32>) -> u32 {
    let a = abs(v);
    if a.x >= a.y && a.x >= a.z { return select(1u, 0u, v.x > 0.); }
    if a.y >= a.z { return select(3u, 2u, v.y > 0.); }
    return select(5u, 4u, v.z > 0.);
}

// 从灯看过去，`v` 方向上落在图的哪里、多深。
fn lamp_place(v: vec3<f32>, face: u32) -> vec3<f32> {
    let c = near.faces[face] * vec4(v, 1.);
    let p = c.xyz / c.w;
    return vec3(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5, p.z);
}

// 相对灯 `v` 处看得见灯的多少，0..1。遮挡物离得越远影子边缘越软。
fn lamp_seen(k: i32, v: vec3<f32>) -> f32 {
    let away = length(v);
    let dir = v / away;
    let side = normalize(cross(dir, select(vec3(0., 1., 0.), vec3(1., 0., 0.), abs(dir.y) > 0.9)));
    let over = cross(side, dir);
    let a = abs(v);
    let ahead = max(a.x, max(a.y, a.z));
    var blocked = 0.;
    var blockers = 0.;
    for (var j = 0; j < 8; j++) {
        let r = sqrt((f32(j) + 0.5) / 8.) * LAMP_SIZE;
        let t = f32(j) * 2.399963;
        let q = v + (side * cos(t) + over * sin(t)) * r;
        let face = lamp_face(q);
        let s = lamp_place(q, face);
        let z = textureLoad(lamp_maps, vec2<i32>(clamp(s.xy, vec2(0.), vec2(0.999)) * LAMP_EDGE), k * 6 + i32(face), 0);
        let d = LAMP_NEAR * LAMP_FAR / (LAMP_FAR - z * (LAMP_FAR - LAMP_NEAR));
        if d < ahead - 0.06 { blocked += d; blockers += 1.; }
    }
    if blockers == 0. { return 1.; }
    let d = blocked / blockers;
    let spread = clamp(LAMP_SIZE * (ahead - d) / max(d, 0.2), 1.2 * ahead / LAMP_EDGE, 0.7);
    var open = 0.;
    for (var j = 0; j < 16; j++) {
        let r = sqrt((f32(j) + 0.5) / 16.) * spread;
        let t = f32(j) * 2.399963;
        let q = (v + (side * cos(t) + over * sin(t)) * r) * (1. - 0.03 / ahead);
        let face = lamp_face(q);
        let s = lamp_place(q, face);
        open += textureSampleCompareLevel(lamp_maps, shadow_cmp, s.xy, k * 6 + i32(face), s.z);
    }
    return open / 16.;
}

// 灯光在屋里弹来弹去，照到背着灯的墙上的那部分。
const LAMP_BOUNCE = 0.3;

fn bright_of(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

struct FromLamps {
    light: vec3<f32>, // 直接照到、已按材质反射的亮度，不含遮蔽
    rest: vec3<f32>,  // 这里的方块光换成多亮：来自这几盏灯的已经逐盏算过，只留一点四处弹开的，颜色随灯
}

// 没被挡住时灯有多亮，不分颜色。`d` 是离灯几格。
fn lamp_bright(lamp: NearLamp, d: f32) -> f32 {
    let edge = 1. - smoothstep(0.75, 1., d / (lamp.at.w + 1.));
    return edge * lamp.color.w / (1. + LAMP_FALL * d * d);
}

// 这里的方块光有几成是这盏灯照出来的。
fn lamp_known(lamp: NearLamp, to: vec3<f32>, block: f32) -> f32 {
    let steps = abs(to.x) + abs(to.y) + abs(to.z);
    let level = (lamp.at.w - steps) / 15.;
    return lamp.color.w * smoothstep(-0.13, -0.05, level - block);
}

// 四处弹开的光随哪盏灯的颜色：取按步数算最近的那盏。
struct Bounced {
    color: vec3<f32>,
    nearest: f32,
    hue: f32, // 认定是它的把握
}

// 几块挨着的灯合成一盏后，路程会差几格：颜色放宽了认，亮度才按 `lamp_known` 扣。
fn bounce_of(was: Bounced, lamp: NearLamp, to: vec3<f32>, block: f32) -> Bounced {
    let level = (lamp.at.w - abs(to.x) - abs(to.y) - abs(to.z)) / 15.;
    let hue = lamp.color.w * smoothstep(-0.40, -0.25, level - block);
    // 正在淡入淡出的灯两边清单里各有几成，加起来。
    if level == was.nearest { return Bounced(was.color, level, min(was.hue + hue, 1.)); }
    if level < was.nearest { return was; }
    return Bounced(lamp.color.rgb, level, hue);
}

// `eye_to` 是相对相机的位置，`face` 是几何面的法线，`block` 是方块光。
fn near_lamps(s: Skin, v: vec3<f32>, eye_to: vec3<f32>, face: vec3<f32>, block: f32, pixel: vec2<f32>) -> FromLamps {
    let world = eye_to + g.eye_time.xyz;
    var light = vec3(0.);
    var known = 0.;
    let all = lamp_light(block);
    var bounced = Bounced(vec3(1.), -1., 0.);
    // 方块光按走格子的步数衰减，斜着看得见灯的地方也可能是 0，不能拿它当照不到。
    if !on(FX_LAMP) { return FromLamps(light, all); }
    for (var k = 0; k < LAMP_COUNT; k++) {
        let lamp = near.lamps[k];
        if lamp.color.w <= 0. { continue; }
        let to = lamp.at.xyz - world;
        let d = length(to);
        if d > lamp.at.w + 1. { continue; }
        known = max(known, lamp_known(lamp, to, block));
        bounced = bounce_of(bounced, lamp, to, block);
        // 叶片透光，背面来的灯也要算。
        if dot(face, to) <= 0. && s.thin <= 0. { continue; }
        let bright = lamp_bright(lamp, d);
        if bright < 1e-4 { continue; }
        let side = face * select(-0.04, 0.04, dot(face, to) > 0.);
        light += material_direct(s, v, to / max(d, 1e-3), lamp.color.rgb * bright * lamp_seen(k, side - to));
    }
    let more = more_lamps(s, v, eye_to, face, block, pixel, bounced);
    // 同一盏灯可能两边各算了几成，加起来才是全部。
    known = min(known + more.known, 1.);
    let tint = more.bounced.color * (bright_of(all) / max(bright_of(more.bounced.color), 1e-4));
    return FromLamps(light + more.light, mix(all, tint, more.bounced.hue) * mix(1., LAMP_BOUNCE, known));
}

// 画阴影图。发光的面和灯自己那一格里的东西不挡自己的光。
struct LampFace {
    faces: mat4x4<f32>,
    at: vec4<f32>,
}
@group(3) @binding(0) var<uniform> casting: LampFace;

struct LampCaster {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) apart: vec3<f32>,
}

@vertex fn lamp_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> LampCaster {
    let flags = i.a.w >> 2u;
    var o: LampCaster;
    o.apart = i.pos + (origins[inst].xyz - casting.at.xyz);
    o.clip = select(casting.faces * vec4(o.apart, 1.), vec4(2., 2., 2., 1.), (flags & EMISSIVE) != 0u);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@fragment fn lamp_shadow_fs(i: LampCaster) {
    let a = abs(i.apart);
    if max(a.x, max(a.y, a.z)) < 0.499 || tile_alpha(i.uv, i.tile) < 0.5 { discard; }
}

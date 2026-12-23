// 各档共用的方块顶点和入口。受光与雾在 light.wgsl，水面在 water.wgsl。
// 每档自己的文件提供三个函数，档位之间只差在这里：
//   sunlit(s, world)               太阳照到多少，s 是阴影图坐标，world 是世界位置
//   cloud_layer(at, dir, back)     沿视线叠上云
//   mirrored_clouds(at, dir, back) 水面里看到的云，可以更省
// 空气里的光柱不在这里算，见 ../../shafts.wgsl。
// 草叶和液面摆动的空间频率：约 0.9、0.8、0.7、0.5，取成每 4096 格整数个周期，换渲染原点时不跳。
const WAVES = vec4(587., 521., 456., 326.) * (6.28318530718 / 4096.);
@group(1) @binding(0) var tiles: texture_2d_array<f32>;
@group(1) @binding(1) var tile_sampler: sampler;
@group(1) @binding(4) var tiles_more: texture_2d_array<f32>;

// 层号到 2048 换到第二页。层号整个三角形都一样，分支里取样的导数仍然对。
const PAGE: u32 = 2048u;
fn tile_color(uv: vec2<f32>, tile: u32) -> vec4<f32> {
    if tile >= PAGE { return textureSampleBias(tiles_more, tile_sampler, uv, tile - PAGE, g.range.w); }
    return textureSampleBias(tiles, tile_sampler, uv, tile, g.range.w);
}
fn tile_alpha(uv: vec2<f32>, tile: u32) -> f32 {
    if tile >= PAGE { return textureSampleLevel(tiles_more, tile_sampler, uv, tile - PAGE, 0.).a; }
    return textureSampleLevel(tiles, tile_sampler, uv, tile, 0.).a;
}
// 每次绘制一个区块原点，用首实例编号取。
@group(2) @binding(0) var<storage, read> origins: array<vec4<f32>>;
// 区块所在格子的摆放：格子坐标到世界坐标，这一帧和上一帧。静止世界的恒为单位矩阵。
// 编号让开 water.wgsl 在同一组里用的 1 到 6。
struct Space { now: mat4x4<f32>, was: mat4x4<f32>, ring: vec4<f32> }
@group(2) @binding(7) var<uniform> space: Space;
@group(3) @binding(0) var shadow_map: texture_depth_2d;
@group(3) @binding(1) var shadow_cmp: sampler_comparison;
@group(3) @binding(6) var far_map: texture_depth_2d;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) a: vec4<u32>, // 法线、u、v、环境遮蔽 | 标志 << 2
    @location(2) l: vec4<u32>, // 贴图低位、高位、方块光、天光
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) ambient: vec3<f32>, // 天光与方块光，已乘遮蔽，线性
    @location(3) sun: vec3<f32>,     // 没有被挡住时的太阳光，线性
    @location(4) world: vec3<f32>,
    @location(5) shadow: vec3<f32>,  // 阴影图坐标
    @location(6) @interpolate(flat) flags: u32,
    @location(7) sky: f32,
    @location(8) water: vec3<f32>,
    @location(9) @interpolate(flat) hurt: f32,
}

const SWAY = 1u;
// 叶簇：16 与水色共用，水不摆动，两位都在才是叶簇。
const CARD = 17u;
const LIQUID = 2u;
const EMISSIVE = 4u;
const FINE_UV = 8u;
// 夹在两格树叶之间的面。32 单独出现才算，见 mw-world 的 FLAG_INNER_LEAF。
const INNER_LEAF = 32u;
// 生物受击乘色：16 无摆动无液体时标出受伤强度，写入 ao 两位。
const HURT = 16u;
const HURT_TINT = vec3(1., 0.35, 0.35);
fn is_hurt(flags: u32) -> bool { return (flags & (HURT | SWAY | LIQUID)) == HURT; }
fn hurt_level(flags: u32, ao: u32) -> f32 { return select(0., f32(ao + 1u) * 0.25, is_hurt(flags)); }
fn hurt_rgb(rgb: vec3<f32>, s: f32) -> vec3<f32> { return rgb * mix(vec3(1.), HURT_TINT, s); }
// 标志 16|32：所在生态的水色（原色、热带、沼泽、寒带）。
const WATER_TONE = array<vec3<f32>, 4>(
    vec3(1., 1., 1.), vec3(0.62, 1.2, 0.98), vec3(0.9, 1.0, 0.55), vec3(0.66, 0.74, 1.04));
const AO = array<f32, 4>(1.0, 0.72, 0.50, 0.32);
const NORMALS = array<vec3<f32>, 6>(
    vec3(1., 0., 0.), vec3(-1., 0., 0.), vec3(0., 1., 0.),
    vec3(0., -1., 0.), vec3(0., 0., 1.), vec3(0., 0., -1.));
// 天光从上方来，朝下的面最暗；东西与南北略有差别，方块的棱才看得清。
const SKY_SIDE = array<f32, 6>(0.72, 0.72, 1.0, 0.42, 0.60, 0.60);

// 法线编号还原成方向：前六个贴着坐标轴，8 起是斜面，排布见 vertex.rs 的 turned_normal。
fn normal_of(code: u32) -> vec3<f32> {
    if code < 6u { return NORMALS[code]; }
    let k = code - 8u;
    let turn = f32(k % 30u) / 30. * 6.2831853;
    let rise = ((f32(k / 30u) + 0.5) / 8. - 0.5) * 3.14159265;
    return vec3(cos(turn) * cos(rise), sin(rise), sin(turn) * cos(rise));
}

// 248 起是弯在大环上的面：沿环、离开地面、绕截面，各有正反，由格子里的位置 p 定。换算同 mw-ring。
fn ring_normal(code: u32, p: vec3<f32>) -> vec3<f32> {
    let r = length(p.xy);
    let out = vec3(p.xy / r, 0.);
    let side = p.z - clamp(p.z, -space.ring.y, space.ring.y);
    let up = normalize(out * select(r - space.ring.x, sign(r - space.ring.x), side == 0.) + vec3(0., 0., side));
    let along = vec3(-out.y, out.x, 0.);
    var n = up;
    if code < 250u { n = along; } else if code >= 252u { n = cross(along, up); }
    return select(n, -n, (code & 1u) != 0u);
}

// 格子里的点、面朝的方向换到世界。
fn settled(p: vec3<f32>) -> vec3<f32> { return (space.now * vec4(p, 1.)).xyz; }
fn face_normal(i: In, inst: u32) -> vec3<f32> {
    var n: vec3<f32>;
    if i.a.x < 248u { n = normal_of(i.a.x); } else { n = ring_normal(i.a.x, i.pos + origins[inst].xyz); }
    return (space.now * vec4(n, 0.)).xyz;
}

// 斜面和转过的面按各轴分量混合相邻两档天光。
fn sky_side(n: vec3<f32>) -> f32 {
    let w = n * n;
    return w.x * SKY_SIDE[0] + w.z * SKY_SIDE[4] + w.y * select(SKY_SIDE[3], SKY_SIDE[2], n.y > 0.);
}

fn seen_by_sun(i: In, inst: u32, light: mat4x4<f32>) -> vec4<f32> {
    // 阴影图不是每帧重画，这里不加随风摆动，免得影子和树叶错开。
    // 叶簇不进阴影图：这一步没有透明测试，画进去会投出整块方形影子。
    // 火苗自己发光，不投影子。
    if ((i.a.w >> 2u) & CARD) == CARD || is_flame(i.a.w >> 2u) { return vec4(2., 2., 2., 1.); }
    return light * vec4(settled(i.pos + origins[inst].xyz), 1.);
}

@vertex fn shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    return seen_by_sun(i, inst, g.light_vp);
}

@vertex fn far_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    return seen_by_sun(i, inst, g.far_vp);
}

// 顶点的世界位置，带随风的摆动和水面的起伏。
fn placed(i: In, inst: u32) -> vec3<f32> {
    let flags = i.a.w >> 2u;
    var p = i.pos + origins[inst].xyz;
    let t = g.eye_time.w;
    if (flags & SWAY) != 0u {
        p.x += sin(t * 1.7 + p.z * WAVES.x + p.y) * 0.04;
        p.z += cos(t * 1.3 + p.x * WAVES.y) * 0.04;
    }
    if (flags & LIQUID) != 0u {
        p.y += sin(t * 1.1 + p.x * WAVES.z + p.z * WAVES.w) * 0.03 - 0.1;
    }
    return settled(p);
}

// 照到面上的太阳光，没有算阴影。`facing` 是面朝太阳的程度，`sky` 是这里的天光 0..1。
fn direct_sun(facing: f32, sky: f32) -> vec3<f32> {
    // 太阳贴近地平线时逐渐收掉直射光，正好接上阴影图停用的角度。
    let height = smoothstep(0.05, 0.16, g.sun.y);
    let sun_colour = mix(vec3(1.6, 1.47, 1.24), vec3(2.7, 1.2, 0.48), g.zenith.w);
    return sun_colour * facing * height * g.sun.w * sun_through() * smoothstep(0.35, 0.95, sky);
}

// 方块光 `block`（0..1）是什么颜色、多亮。
fn lamp_colour(block: f32) -> vec3<f32> {
    if on(FX_LAMP) {
        // 离灯越远越红，近处偏黄白。
        let b2 = block * block;
        return vec3(1.55, 0.95, 0.42) * vec3(b2, b2 * mix(1., block, 0.65), b2 * block);
    }
    return vec3(1.0, 0.86, 0.68) * block * block;
}

// 天光与灯光。`side` 是面朝天空的程度，`block` 是方块光 0..1，`ao` 是遮蔽。
fn ambient_light(side: f32, sky: f32, block: f32, ao: f32) -> vec3<f32> {
    let sky_colour = mix(mix(g.horizon.rgb, g.zenith.rgb, 0.45), vec3(0.62, 0.48, 0.66), g.zenith.w * 0.6);
    let day_sky = to_linear(sky_colour) * 1.35 + vec3(0.17, 0.18, 0.2) * g.sun.w
        // 阴天没有直射光，散射光补上一些，地面发灰而不是发黑。
        + vec3(0.24, 0.26, 0.29) * g.shadow.w;
    let night = vec3(0.042, 0.058, 0.105);
    let sky_light = (day_sky * g.sun.w + night) * sky * sky * side;
    return (sky_light + lamp_colour(block) + vec3(0.006, 0.007, 0.010)) * ao;
}

// 阴影图坐标。沿法线推开一个纹素，避免自己挡自己。
fn shadow_place(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let texel = 2. * g.shadow.z * g.shadow.y;
    let l = g.light_vp * vec4(p + n * texel, 1.);
    return vec3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z - texel * 0.0128);
}

// 会动的部件：形状共用，姿态按实例给，见 voxel/parts.rs。
struct Part {
    @location(3) x: vec4<f32>, // 变换的三行
    @location(4) y: vec4<f32>,
    @location(5) z: vec4<f32>,
    @location(6) light: vec4<f32>, // 方块光、天光
}

fn part_place(p: Part, at: vec3<f32>) -> vec3<f32> {
    let v = vec4(at, 1.);
    return vec3(dot(p.x, v), dot(p.y, v), dot(p.z, v));
}

fn part_normal(p: Part, n: vec3<f32>) -> vec3<f32> {
    return normalize(vec3(dot(p.x.xyz, n), dot(p.y.xyz, n), dot(p.z.xyz, n)));
}

// 顶点自带的光照换成这台机器所在处的。
fn part_lit(i: In, p: Part) -> In {
    var o = i;
    o.l = vec4(i.l.xy, vec2<u32>(round(p.light.xy * 255.)));
    return o;
}

@vertex fn part_shadow_vs(i: In, m: Part) -> @builtin(position) vec4<f32> {
    return g.light_vp * vec4(part_place(m, i.pos), 1.);
}

@vertex fn part_vs(i: In, m: Part) -> Out {
    return outward(part_lit(i, m), part_place(m, i.pos), part_normal(m, normal_of(i.a.x)));
}

@vertex fn vs(i: In, @builtin(instance_index) inst: u32) -> Out {
    return outward(i, placed(i, inst), face_normal(i, inst));
}

// 顶点在 p、朝向 n 时交给片元的全部内容。
fn outward(i: In, p: vec3<f32>, n: vec3<f32>) -> Out {
    let flags = i.a.w >> 2u;
    var o: Out;
    o.clip = on_film(p);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    // 水面的这两项是流向，贴图按位置铺。
    if (flags & (LIQUID | EMISSIVE)) == LIQUID { o.uv = i.pos.xz; }
    o.tile = i.l.x | (i.l.y << 8u);
    o.world = p;
    o.flags = flags;
    o.water = WATER_TONE[(flags >> 4u) & 3u];

    let block = select(f32(i.l.z) / 255., 1., (flags & EMISSIVE) != 0u);
    let sky = f32(i.l.w) / 255.;
    o.sky = sky;
    var facing = max(dot(n, g.sun.xyz), 0.);
    if (flags & SWAY) != 0u && on(FX_LEAVES) {
        // 叶片薄，背光的一面也透出光来。
        facing = mix(facing, 0.75, 0.5);
    }
    let hurt = is_hurt(flags);
    o.hurt = hurt_level(flags, i.a.w & 3u);
    let ao = select(AO[i.a.w & 3u], 1., hurt);
    o.ambient = ambient_light(sky_side(n), sky, block, ao);
    // 直射光也吃一点遮蔽，墙角不至于发平。
    o.sun = direct_sun(facing, sky) * mix(1., ao, 0.35);
    // 正交投影，坐标可以在顶点上算好再插值。
    o.shadow = shadow_place(p, n);
    return o;
}

// 算雾用的距离。大环比地形融得晚，见 `RingBend::CLEAR`。
fn hazy(to: vec3<f32>) -> vec3<f32> {
    return to / max(space.ring.z, 1.);
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = tile_color(i.uv, i.tile);
    let flame = is_flame(i.flags);
    var lit: vec3<f32>;
    if flame {
        let f = flame_color(i.uv, i.tile, i.world);
        if f.a <= 0. { discard; }
        lit = to_linear(f.rgb) * (0.75 + 0.7 * f.a);
    } else {
        if tex.a < 0.5 { discard; }
        lit = shade(i, vec4(hurt_rgb(tex.rgb, i.hurt), tex.a));
    }
    let shown = encode(haze(tone(lit), hazy(i.world - g.eye_time.xyz)));
    // 发光方块真正比白墙亮，后处理才有光晕可取；显示空间里装不下这部分。
    let glows = (i.flags & EMISSIVE) != 0u && on(FX_LAMP) && linear_output();
    return vec4(shown.rgb * select(1., 2.5, glows), 1.);
}

// 半透明方块里完全不透明的像素（玻璃的边框）先当实心的画，写了深度，前后次序才对。
@fragment fn rims(i: Out) -> @location(0) vec4<f32> {
    let tex = tile_color(i.uv, i.tile);
    if tex.a < 0.9 || (i.flags & LIQUID) != 0u { discard; }
    return vec4(encode(haze(tone(shade(i, tex)), hazy(i.world - g.eye_time.xyz))).rgb, 1.);
}

@fragment fn translucent(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // 冰和玻璃的背面不画：同一个区块里底面叠在顶面之上，隔着区块边界却是顶面叠在底面之上，
    // 交界处就多一条浅带。水面从水下也要看得见。
    if !front && (i.flags & LIQUID) == 0u { discard; }
    let tex = tile_color(i.uv, i.tile);
    let to = i.world - g.eye_time.xyz;
    var c = tone(shade(i, vec4(tex.rgb * i.water, tex.a)));
    var alpha = tex.a;
    if (i.flags & LIQUID) != 0u && (i.flags & EMISSIVE) == 0u && on(FX_WATER) {
        let seen = water(i, c, alpha, to);
        c = seen.rgb;
        alpha = seen.a;
    }
    let f = smoothstep(g.range.x, g.range.y, length(hazy(to)));
    c = haze(c, hazy(to));
    // 按亮度混合时，明亮的水底会比在显示空间里透得更多；收一收，水色两边看着一致。
    if linear_output() && (i.flags & LIQUID) != 0u { alpha = 1. - pow(1. - alpha, 1.6); }
    return vec4(encode(c).rgb, alpha * (1. - f * 0.6));
}

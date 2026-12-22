// 各档共用的方块着色：直射光、天光、灯火暖光、水面和雾。
// 每档自己的文件提供三个函数，档位之间只差在这里：
//   sunlit(s, world)               太阳照到多少，s 是阴影图坐标，world 是世界位置
//   cloud_layer(at, dir, back)     沿视线叠上云
//   mirrored_clouds(at, dir, back) 水面里看到的云，可以更省
// 空气里的光柱不在这里算，见 ../../shafts.wgsl。
@group(1) @binding(0) var tiles: texture_2d_array<f32>;
@group(1) @binding(1) var tile_sampler: sampler;
// 每次绘制一个区块原点，用首实例编号取。
@group(2) @binding(0) var<storage, read> origins: array<vec4<f32>>;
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
}

const SWAY = 1u;
// 叶簇：16 与水色共用，水不摆动，两位都在才是叶簇。
const CARD = 17u;
const LIQUID = 2u;
const EMISSIVE = 4u;
const FINE_UV = 8u;
// 标志 16|32：所在生态的水色（原色、热带、沼泽、寒带）。
const WATER_TONE = array<vec3<f32>, 4>(
    vec3(1., 1., 1.), vec3(0.62, 1.2, 0.98), vec3(0.9, 1.0, 0.55), vec3(0.66, 0.74, 1.04));
const AO = array<f32, 4>(1.0, 0.72, 0.50, 0.32);
const NORMALS = array<vec3<f32>, 6>(
    vec3(1., 0., 0.), vec3(-1., 0., 0.), vec3(0., 1., 0.),
    vec3(0., -1., 0.), vec3(0., 0., 1.), vec3(0., 0., -1.));
// 天光从上方来，朝下的面最暗；东西与南北略有差别，方块的棱才看得清。
const SKY_SIDE = array<f32, 6>(0.72, 0.72, 1.0, 0.42, 0.60, 0.60);

fn seen_by_sun(i: In, inst: u32, light: mat4x4<f32>) -> vec4<f32> {
    // 阴影图不是每帧重画，这里不加随风摆动，免得影子和树叶错开。
    // 叶簇不进阴影图：这一步没有透明测试，画进去会投出整块方形影子。
    if ((i.a.w >> 2u) & CARD) == CARD { return vec4(2., 2., 2., 1.); }
    return light * vec4(i.pos + origins[inst].xyz, 1.);
}

@vertex fn shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    return seen_by_sun(i, inst, g.light_vp);
}

@vertex fn far_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    return seen_by_sun(i, inst, g.far_vp);
}

@vertex fn vs(i: In, @builtin(instance_index) inst: u32) -> Out {
    let flags = i.a.w >> 2u;
    var p = i.pos + origins[inst].xyz;
    let t = g.eye_time.w;
    if (flags & SWAY) != 0u {
        p.x += sin(t * 1.7 + p.z * 0.9 + p.y) * 0.04;
        p.z += cos(t * 1.3 + p.x * 0.8) * 0.04;
    }
    if (flags & LIQUID) != 0u {
        p.y += sin(t * 1.1 + p.x * 0.7 + p.z * 0.5) * 0.03 - 0.1;
    }
    var o: Out;
    o.clip = g.view_proj * vec4(p, 1.);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    o.world = p;
    o.flags = flags;
    o.water = WATER_TONE[(flags >> 4u) & 3u];

    let n = NORMALS[i.a.x];
    let block = select(f32(i.l.z) / 255., 1., (flags & EMISSIVE) != 0u);
    let sky = f32(i.l.w) / 255.;
    o.sky = sky;
    let dusk = g.zenith.w;
    // 太阳贴近地平线时逐渐收掉直射光，正好接上阴影图停用的角度。
    let height = smoothstep(0.05, 0.16, g.sun.y);
    var facing = max(dot(n, g.sun.xyz), 0.);
    if (flags & SWAY) != 0u && on(FX_LEAVES) {
        // 叶片薄，背光的一面也透出光来。
        facing = mix(facing, 0.75, 0.5);
    }
    let sun_colour = mix(vec3(1.6, 1.47, 1.24), vec3(2.7, 1.2, 0.48), dusk);
    o.sun = sun_colour * facing * height * g.sun.w * sun_through() * smoothstep(0.35, 0.95, sky);
    let sky_colour = mix(mix(g.horizon.rgb, g.zenith.rgb, 0.45), vec3(0.62, 0.48, 0.66), dusk * 0.6);
    let day_sky = to_linear(sky_colour) * 1.35 + vec3(0.17, 0.18, 0.2) * g.sun.w
        // 阴天没有直射光，散射光补上一些，地面发灰而不是发黑。
        + vec3(0.24, 0.26, 0.29) * g.shadow.w;
    let night = vec3(0.042, 0.058, 0.105);
    let sky_light = (day_sky * g.sun.w + night) * sky * sky * SKY_SIDE[i.a.x];
    var lamp = vec3(1.0, 0.86, 0.68) * block * block;
    if on(FX_LAMP) {
        // 离灯越远越红，近处偏黄白。
        let b2 = block * block;
        lamp = vec3(1.55, 0.95, 0.42) * vec3(b2, b2 * mix(1., block, 0.65), b2 * block);
    }
    let ao = AO[i.a.w & 3u];
    o.ambient = (sky_light + lamp + vec3(0.006, 0.007, 0.010)) * ao;
    // 直射光也吃一点遮蔽，墙角不至于发平。
    o.sun *= mix(1., ao, 0.35);
    // 正交投影，坐标可以在顶点上算好再插值。沿法线推开一个纹素，避免自己挡自己。
    let texel = 2. * g.shadow.z * g.shadow.y;
    let l = g.light_vp * vec4(p + n * texel, 1.);
    o.shadow = vec3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z - texel * 0.0128);
    return o;
}

fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    var light = i.ambient;
    // 背着太阳的面和夜里不用查阴影。
    if i.sun.r > 0. { light += i.sun * sunlit(i.shadow, i.world); }
    // 岩浆、灯这类自己发光的方块比周围亮一截。
    let glow = select(1., 1.6, (i.flags & EMISSIVE) != 0u && on(FX_LAMP));
    return to_linear(tex.rgb) * light * glow;
}

fn haze(c: vec3<f32>, to: vec3<f32>) -> vec3<f32> {
    let d = length(to);
    let f = smoothstep(g.range.x, g.range.y, d);
    // 雾带之前先有一层薄霭，远山发淡，近处不受影响。
    let thin = 0.22 * smoothstep(0.15, 1., d / g.range.y);
    let amount = max(f, thin);
    if amount <= 0. { return c; }
    return mix(c, sky_glow(to / max(d, 1e-3)), amount);
}

// 阴影图边缘淡出成全亮，不留一道线。
fn shadow_edge(s: vec3<f32>) -> f32 {
    // 沿光线方向也有尽头，超出的地方图里没有东西可比。
    return max(smoothstep(0.85, 1., max(abs(s.x - 0.5), abs(s.y - 0.5)) * 2.), smoothstep(0.95, 1., s.z));
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    if tex.a < 0.5 { discard; }
    let shown = encode(haze(tone(shade(i, tex)), i.world - g.eye_time.xyz));
    // 发光方块真正比白墙亮，后处理才有光晕可取；显示空间里装不下这部分。
    let glows = (i.flags & EMISSIVE) != 0u && on(FX_LAMP) && linear_output();
    return vec4(shown.rgb * select(1., 2.5, glows), 1.);
}

@fragment fn translucent(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    let to = i.world - g.eye_time.xyz;
    var c = tone(shade(i, vec4(tex.rgb * i.water, tex.a)));
    var alpha = tex.a;
    if (i.flags & LIQUID) != 0u && (i.flags & EMISSIVE) == 0u && on(FX_WATER) {
        let w = i.world;
        let t = g.eye_time.w;
        // 波纹随距离收小，远处水面像镜子，也不会闪。
        let calm = 0.016 / (1. + length(to) * 0.03);
        let n = normalize(vec3(
            (sin(w.x * 1.7 + w.z * 0.6 + t) + sin(w.x * 0.6 - w.z * 1.1 + t * 0.7)) * calm, 1.,
            (cos(w.z * 1.3 - w.x * 0.4 + t * 1.2) + sin(w.z * 0.7 + w.x * 0.9 - t * 0.8)) * calm));
        let v = normalize(to);
        var r = reflect(v, n);
        r.y = abs(r.y);
        let facing = abs(dot(v, n));
        // 洞里的水看不到天，反光按天光减掉。
        let graze = (1. - facing) * (1. - facing);
        let mirror = (0.04 + 0.96 * graze * graze) * i.sky * i.sky;
        let glint = pow(max(dot(r, g.sun.xyz), 0.), 350.) * sunlit(i.shadow, i.world) * smoothstep(0.02, 0.1, g.sun.y) * sun_through();
        var mirrored = sky_glow(r);
        // 俯看时反光很弱，云的倒影看不出来，省掉。
        if mirror > 0.06 { mirrored = mirrored_clouds(w, r, mirrored); }
        mirrored += vec3(1., 0.85, 0.6) * glint;
        c = mix(c * vec3(0.62, 0.80, 0.92), mirrored, mirror);
        alpha = mix(max(alpha, 0.72), 1., mirror);
    }
    let f = smoothstep(g.range.x, g.range.y, length(to));
    c = haze(c, to);
    // 按亮度混合时，明亮的水底会比在显示空间里透得更多；收一收，水色两边看着一致。
    if linear_output() && (i.flags & LIQUID) != 0u { alpha = 1. - pow(1. - alpha, 1.6); }
    return vec4(encode(c).rgb, alpha * (1. - f * 0.6));
}

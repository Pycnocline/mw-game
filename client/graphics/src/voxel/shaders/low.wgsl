// 低档的方块着色：太阳阴影一次采样，灯火暖光，水面反天空。放在 frame.wgsl、sky.wgsl 之后。
@group(1) @binding(0) var tiles: texture_2d_array<f32>;
@group(1) @binding(1) var tile_sampler: sampler;
// 每次绘制一个区块原点，用首实例编号取。
@group(2) @binding(0) var<storage, read> origins: array<vec4<f32>>;
@group(3) @binding(0) var shadow_map: texture_depth_2d;
@group(3) @binding(1) var shadow_cmp: sampler_comparison;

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
}

const SWAY = 1u;
const LIQUID = 2u;
const EMISSIVE = 4u;
const FINE_UV = 8u;
const AO = array<f32, 4>(1.0, 0.72, 0.50, 0.32);
const NORMALS = array<vec3<f32>, 6>(
    vec3(1., 0., 0.), vec3(-1., 0., 0.), vec3(0., 1., 0.),
    vec3(0., -1., 0.), vec3(0., 0., 1.), vec3(0., 0., -1.));
// 天光从上方来，朝下的面最暗；东西与南北略有差别，方块的棱才看得清。
const SKY_SIDE = array<f32, 6>(0.72, 0.72, 1.0, 0.42, 0.60, 0.60);

@vertex fn shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    // 阴影图不是每帧重画，这里不加随风摆动，免得影子和树叶错开。
    return g.light_vp * vec4(i.pos + origins[inst].xyz, 1.);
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
    o.sun = sun_colour * facing * height * g.sun.w * smoothstep(0.35, 0.95, sky);
    let sky_colour = mix(mix(g.horizon.rgb, g.zenith.rgb, 0.45), vec3(0.62, 0.48, 0.66), dusk * 0.6);
    let day_sky = to_linear(sky_colour) * 1.35 + vec3(0.17, 0.18, 0.2) * g.sun.w;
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
    // 正交投影，坐标可以在顶点上算好再插值。沿法线推开一点，避免自己挡自己。
    let l = g.light_vp * vec4(p + n * 0.09, 1.);
    o.shadow = vec3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z - 0.0012);
    return o;
}

// 1 为照到太阳。阴影图边缘淡出成全亮，不留一道线。
fn sunlit(s: vec3<f32>) -> f32 {
    if g.shadow.x < 0.5 || !on(FX_SHADOW) { return 1.; }
    let edge = max(abs(s.x - 0.5), abs(s.y - 0.5)) * 2.;
    let v = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, s.z);
    return mix(v, 1., smoothstep(0.85, 1., edge));
}

fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    let light = i.ambient + i.sun * sunlit(i.shadow);
    // 岩浆、灯这类自己发光的方块比周围亮一截。
    let glow = select(1., 1.6, (i.flags & EMISSIVE) != 0u && on(FX_LAMP));
    return to_linear(tex.rgb) * light * glow;
}

fn haze(c: vec3<f32>, to: vec3<f32>) -> vec3<f32> {
    let d = length(to);
    let f = smoothstep(g.range.x, g.range.y, d);
    // 雾带之前先有一层薄霭，远山发淡，近处不受影响。
    let thin = 0.22 * smoothstep(0.15, 1., d / g.range.y);
    return mix(c, sky_glow(to / max(d, 1e-3)), max(f, thin));
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    if tex.a < 0.5 { discard; }
    return encode(haze(tone(shade(i, tex)), i.world - g.eye_time.xyz));
}

@fragment fn translucent(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    let to = i.world - g.eye_time.xyz;
    var c = tone(shade(i, tex));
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
        let mirror = (0.04 + 0.96 * pow(1. - facing, 4.)) * i.sky * i.sky;
        let glint = pow(max(dot(r, g.sun.xyz), 0.), 350.) * sunlit(i.shadow) * smoothstep(0.02, 0.1, g.sun.y);
        let mirrored = block_clouds(w, r, sky_glow(r)) + vec3(1., 0.85, 0.6) * glint;
        c = mix(c * vec3(0.62, 0.80, 0.92), mirrored, mirror);
        alpha = mix(max(alpha, 0.72), 1., mirror);
    }
    let f = smoothstep(g.range.x, g.range.y, length(to));
    return vec4(encode(haze(c, to)).rgb, alpha * (1. - f * 0.6));
}

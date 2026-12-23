// 立体云：在一层有厚度的空气里沿视线步进。形状由低频的平面噪声决定哪里有云，
// 再用另一层雕出团块；明暗由朝太阳方向的几步密度决定。
// 天空用的那一份先画进三分之一分辨率贴图（clouds_fs），水面倒影直接少步数算。
@group(3) @binding(2) var cloud_noise: texture_3d<f32>;
@group(3) @binding(3) var cloud_repeat: sampler;
@group(3) @binding(4) var cloud_sheet: texture_2d<f32>;
@group(3) @binding(5) var cloud_clamp: sampler;

const CLOUD_LOW = 250.;
const CLOUD_HIGH = 420.;
// 每格的消光系数。
const CLOUD_THICK = 0.055;

// 云的图案每次取噪声时在平面上怎么转、多大、飘多快，由 clouds/grains.rs 列出；名字和次序有测试核对。
struct Grain { across: vec4<f32>, along: vec4<f32> } // xy 是两个方向的系数，z 是相位
@group(3) @binding(9) var<uniform> cloud_grains: array<Grain, 22>;
const GRAIN_COVER_WIDE = 0;
const GRAIN_COVER_SMALL = 1;
const GRAIN_BODY = 2;
const GRAIN_FLUFF = 3;
const GRAIN_MASS_WIDE = 4;
const GRAIN_MASS_SMALL = 5;
const GRAIN_MASS_EDGE = 6;
const GRAIN_HEAP = 7;
const GRAIN_PUFF = 8;
const GRAIN_CURL = 9;
const GRAIN_VEIL = 10;
const GRAIN_SLIT = 11;
const GRAIN_BEND = 12;
const GRAIN_HAIR = 13;
const GRAIN_THREAD = 14;
const GRAIN_FIELD = 15;
const GRAIN_TWIST = 16;
const GRAIN_SCALE_BIG = 17;
const GRAIN_SCALE_BODY = 18;
const GRAIN_SCALE_EDGE = 19;
const GRAIN_MASS_BAND = 20;
const GRAIN_SLIT_FINE = 21;

// 平面上一点在第 k 种图案里的噪声坐标，已经算上飘移。
fn grain_at(k: i32, p: vec2<f32>) -> vec2<f32> {
    let q = cloud_grains[k];
    return vec2(dot(q.across.xy, p) + q.across.z, dot(q.along.xy, p) + q.along.z);
}

// 取云的噪声，每 1 重复一次。先折回 0..1：坐标数值大了，有的显卡取样时小数位不够，
// 离出生点一万格的云就碎成一块块菱形。软件渲染看不出来，别处不要直接取 cloud_noise。
fn cloud_grain(at: vec3<f32>) -> vec4<f32> { return textureSampleLevel(cloud_noise, cloud_repeat, fract(at), 0.); }

// 横竖两个方向用第 k 种图案，另给第三个坐标。
fn flat_grain(k: i32, p: vec2<f32>, level: f32) -> vec4<f32> { return cloud_grain(vec3(grain_at(k, p), level)); }
fn deep_grain(k: i32, p: vec3<f32>, tall: f32) -> vec4<f32> { return cloud_grain(vec3(grain_at(k, p.xz), p.y / tall).xzy); }

// 云从开始到现在飘了多远。算图案不用它，见 grain_at。
fn cloud_drift() -> vec2<f32> { return vec2(g.eye_time.w * 1.6, g.eye_time.w * 0.5); }

// 平面上一点有多少云，0 没有，1 最厚。阴天时盖满。
fn cloud_cover(p: vec2<f32>) -> f32 {
    // 两层各转一个角度，周期错开，看不出重复。
    let a = flat_grain(GRAIN_COVER_WIDE, p, 0.3).r;
    let b = flat_grain(GRAIN_COVER_SMALL, p, 0.7).r;
    let n = a * 0.55 + b * 0.45;
    let grey = g.shadow.w;
    return smoothstep(0.42 - 0.45 * grey, 0.66 - 0.36 * grey, n);
}

// 云里一点的浓度，0..1。
fn cloud_density(p: vec3<f32>, cover: f32) -> f32 {
    let h = (p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW);
    // 底面平，顶面圆；云越厚长得越高。
    let top = mix(0.22, 1., cover);
    let shape = cover * smoothstep(0., 0.10, h) * (1. - smoothstep(top * 0.45, top, h));
    if shape <= 0.02 { return 0.; }
    let body = deep_grain(GRAIN_BODY, p, 300.).r;
    let solid = body - (1. - shape);
    if solid <= 0. { return 0.; }
    // 细节只啃边缘，越往上越蓬松。
    let fluff = deep_grain(GRAIN_FLUFF, p, 85.).g;
    return clamp((solid - (1. - fluff) * 0.22) * 3.5, 0., 1.);
}

// 从 `at` 朝太阳穿过多少云。路不长，沿用起点那里的云量。
fn cloud_depth_to_sun(at: vec3<f32>, cover: f32, steps: i32) -> f32 {
    var sum = 0.;
    var far = 0.;
    var stride = 14.;
    for (var k = 0; k < steps; k++) {
        let p = at + g.sun.xyz * (far + stride * 0.5);
        sum += cloud_density(p, cover) * stride;
        far += stride;
        stride *= 2.2;
    }
    return sum;
}

// 沿视线看到的云：rgb 是已乘覆盖率的显示颜色，a 是覆盖率。`jitter` 0..1 错开起点。
fn march_clouds(at: vec3<f32>, dir: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    if abs(dir.y) < 0.015 { return vec4(0.); }
    let a = (CLOUD_LOW - at.y) / dir.y;
    let b = (CLOUD_HIGH - at.y) / dir.y;
    let near = max(min(a, b), 0.);
    let far = min(max(a, b), near + 1100.);
    if far <= near || near > 9000. { return vec4(0.); }

    let up = smoothstep(-0.10, 0.10, g.sun.y);
    let toward = max(dot(dir, g.sun.xyz), 0.);
    // 对着太阳的云边发亮。
    let silver = 0.85 + 1.1 * pow(toward, 12.);
    let sun = mix(vec3(2.1, 2.0, 1.86), vec3(2.6, 1.15, 0.62), g.zenith.w) * up * silver * sun_through();
    let sky = mix(g.horizon.rgb, g.zenith.rgb, 0.35);
    let grey = vec3(dot(sky, vec3(0.30, 0.59, 0.11)));
    let day = to_linear(mix(sky, grey, 0.45)) * mix(1.1, 1.0, g.shadow.w) + vec3(0.004, 0.005, 0.009);
    // 晨昏时四周都是霞光，背光面也带粉。
    let ambient = mix(day, vec3(0.46, 0.21, 0.27) * up, g.zenith.w * 0.75);

    let stride = (far - near) / f32(steps);
    var light = vec3(0.);
    var clear = 1.;
    for (var k = 0; k < steps; k++) {
        let p = at + dir * (near + (f32(k) + jitter) * stride);
        let amount = cloud_cover(p.xz);
        let d = cloud_density(p, amount);
        if d <= 0. { continue; }
        let depth = cloud_depth_to_sun(p, amount, sun_steps) * CLOUD_THICK;
        // 云里多次散射，深处不会全黑：用一条衰减更慢的曲线补上。
        let lit = max(exp(-depth), 0.32 * exp(-depth * 0.22));
        let h = clamp((p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        let c = sun * lit + ambient * (0.55 + 0.65 * h);
        let through = exp(-d * stride * CLOUD_THICK);
        light += clear * (1. - through) * c;
        clear *= through;
        if clear < 0.02 { clear = 0.; break; }
    }
    let cover = 1. - clear;
    if cover <= 0. { return vec4(0.); }
    // 远处的云融进地平线的霭里。
    let seen = cover * exp(-near / 5200.) * smoothstep(0.015, 0.07, abs(dir.y));
    return vec4(tone(light / cover) * seen, seen);
}

// 三分之一分辨率的云图，区块渲染器在主通道之前画。
@fragment fn clouds_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    // 相邻 2×2 格各差四分之一步，天空取样时正好平均掉。
    let cell = vec2<i32>(s.clip.xy) & vec2(1);
    let jitter = f32(cell.x) * 0.5 + f32(cell.y) * 0.25 + 0.125;
    return march_clouds(g.eye_time.xyz, dir, 24, 3, jitter);
}

fn cloud_layer(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = cloud_seen(at, dir);
    return back * (1. - s.a) + s.rgb;
}

// 云图上朝 `dir` 那一点。
fn cloud_seen(at: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    let c = on_film(at + dir);
    let uv = vec2(c.x, -c.y) / c.w * 0.5 + 0.5;
    let texel = 0.5 / vec2<f32>(textureDimensions(cloud_sheet));
    return 0.25 * (textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(1., 1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(-1., 1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(1., -1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(-1., -1.), 0.));
}

// 波纹会打散细节，倒影少走几步就够。
fn mirrored_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = march_clouds(at, dir, 8, 1, 0.5);
    return back * (1. - s.a) + s.rgb;
}

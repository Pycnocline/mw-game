// 体积光（光柱）：半分辨率沿视线步进高档阴影图，再按深度放大、加法叠到场景上。
// 调浓度和颜色只改下面几个常量。
// 场景深度是多重采样时，`scene_depth` 那一行换成多重采样类型（见 shafts.rs）。
const STEPS = 14;
// 场景深度的采样数，多重采样时由 shafts.rs 换成实际值。
const SAMPLES = 1;
const STRENGTH = 0.011;
// 白天淡金，晨昏偏橙。
const DAY = vec3<f32>(1.0, 0.9, 0.7);
const DUSK = vec3<f32>(1.0, 0.62, 0.34);
// 天空与没有东西的像素记成这么远，放大时不会和近处混在一起。
const NOWHERE = 10000.0;

// 与区块着色器同一块缓冲，字段顺序一致。
struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun: vec4<f32>,         // xyz 指向太阳，w 昼光 0..1
    fog: vec4<f32>,
    range: vec4<f32>,       // x 雾起点，y 雾终点，z 颜色写法：1 目标是 sRGB，2 线性亮度
    zenith: vec4<f32>,      // w 黄昏强度
    horizon: vec4<f32>,
    light_vp: mat4x4<f32>,
    shadow: vec4<f32>,      // x 阴影图有效，z 覆盖半径，w 阴天的程度
    far_vp: mat4x4<f32>,
    far: vec4<f32>,
    eye_proj: mat4x4<f32>,
    inv_eye_proj: mat4x4<f32>,
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var scene_depth: texture_depth_2d;
// 步进通道用。
@group(1) @binding(1) var shadow_map: texture_depth_2d;
@group(1) @binding(2) var shadow_cmp: sampler_comparison;
// 叠加通道用：r 光柱亮度，g 到视点的距离。
@group(1) @binding(3) var halved: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return vec4(p, 0., 1.);
}

// 绘制分辨率像素 `p` 的第 `sample` 个采样看到的世界位置；w 是到视点的距离。
fn seen(p: vec2<i32>, sample: i32) -> vec4<f32> {
    // 单采样时第三个参数是层级，只会传 0。
    let depth = textureLoad(scene_depth, p, sample);
    let size = vec2<f32>(textureDimensions(scene_depth));
    let uv = (vec2<f32>(p) + 0.5) / size;
    let far = g.inv_eye_proj * vec4(uv.x * 2. - 1., 1. - uv.y * 2., depth, 1.);
    let to = far.xyz / far.w;
    let d = select(length(to), NOWHERE, depth >= 1.);
    return vec4(to + g.eye_time.xyz, d);
}

fn sunlit(p: vec3<f32>) -> f32 {
    let l = g.light_vp * vec4(p, 1.);
    let uv = vec2(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    if any(uv < vec2(0.)) || any(uv > vec2(1.)) || l.z > 1. { return 1.; }
    return textureSampleCompareLevel(shadow_map, shadow_cmp, uv, max(l.z - 0.002, 0.));
}

@fragment fn march(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(scene_depth)) - 1;
    let hit = seen(min(cell * 2, last), 0);
    let d = hit.w;
    if d >= NOWHERE { return vec4(0., d, 0., 0.); }
    let eye = g.eye_time.xyz;
    let dir = normalize(hit.xyz - eye);
    let len = min(d, g.shadow.z * 0.9);
    let step = len / f32(STEPS);
    // 相邻 2×2 格的起点各差四分之一步，放大时一平均就相当于四倍步数。
    let jitter = fract(f32(cell.x) * 0.5 + f32(cell.y) * 0.25) + 0.125;
    var lit = 0.;
    for (var k = 0; k < STEPS; k++) {
        lit += sunlit(eye + dir * ((f32(k) + jitter) * step));
    }
    let phase = 0.35 + 0.65 * pow(max(dot(dir, g.sun.xyz), 0.), 4.);
    return vec4(lit * step * STRENGTH * phase * g.sun.w * (1. - g.shadow.w), d, 0., 0.);
}

@fragment fn add(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    // 轮廓上的像素只有一部分采样是物体：按这个比例叠加，不然会描出一道边。
    var d = NOWHERE;
    var covered = 0.;
    for (var s = 0; s < SAMPLES; s++) {
        let at_sample = seen(p, s).w;
        if at_sample < NOWHERE {
            d = min(d, at_sample);
            covered += 1.;
        }
    }
    if covered == 0. { discard; }
    let centre = vec2<f32>(p) * 0.5;
    let near = vec2<i32>(floor(centre));
    let last = vec2<i32>(textureDimensions(halved)) - 1;
    var sum = 0.;
    var weight = 0.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let q = clamp(near + vec2(x, y), vec2(0), last);
            let s = textureLoad(halved, q, 0);
            let w2 = clamp(vec2(1.5) - abs(vec2<f32>(near + vec2(x, y)) - centre), vec2(0.), vec2(1.));
            // 深度差得远的格子属于别的物体，几乎不取。
            let w = w2.x * w2.y * (exp(-abs(s.g - d) / (0.03 * d + 0.25)) + 0.00001);
            sum += s.r * w;
            weight += w;
        }
    }
    // 雾和薄霭里的光柱跟着地表一起淡掉（与 surface.wgsl 的 `haze` 同一条曲线），
    // 雾尽头之外没有，远处地形不会被剪出白边。
    let faded = max(smoothstep(g.range.x, g.range.y, d), 0.22 * smoothstep(0.15, 1., d / g.range.y));
    let c = mix(DAY, DUSK, g.zenith.w) * (sum / weight) * (1. - faded) * (covered / f32(SAMPLES));
    // 光柱本来就是多出来的光，线性输出时直接相加；系数按画面调到与显示空间里差不多浓，暗处不发灰。
    if g.range.z > 1.5 { return vec4(c * 0.3, 0.); }
    let v = clamp(c, vec3(0.), vec3(1.));
    return vec4(select(v, pow(v, vec3(2.2)), g.range.z > 0.5), 0.);
}

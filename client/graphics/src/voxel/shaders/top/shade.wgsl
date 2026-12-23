// 云投在地上和空气里的影子：以相机为中心的一张图，记着主光穿过云层还剩多少。
// 图铺在云底那个平面上，任意一点先顺着主光的方向移到云底，再取。
@group(3) @binding(7) var shade_map: texture_2d<f32>;

// 从中心到边有多少格。
const SHADE_REACH = 1024.;

fn shade_place(p: vec3<f32>) -> vec2<f32> {
    return p.xz + g.sun.xz * ((CLOUD_LOW - p.y) / g.sun.y);
}

// 按整格挪动，格子钉在飘着的云上：相机走动、云飘动时每一格看到的都是同一小块云，影子和光柱不会忽明忽暗。
// 画水中倒影时视点翻到了水下，要抬回原处。
fn shade_centre() -> vec2<f32> {
    let eye = g.eye_time.xyz + vec3(0., lens.planes.z, 0.);
    let drift = cloud_drift();
    return floor((shade_place(eye) + drift) / 8.) * 8. - drift;
}

@fragment fn shade_fs(s: Sky) -> @location(0) vec4<f32> {
    const STEPS = 12;
    let at = shade_centre() + s.ndc * vec2(1., -1.) * SHADE_REACH;
    let stride = min((MASS_TOP - CLOUD_LOW) / g.sun.y, 1300.) / f32(STEPS);
    var depth = 0.;
    for (var k = 0; k < STEPS; k++) {
        let p = vec3(at.x, CLOUD_LOW, at.y) + g.sun.xyz * ((f32(k) + 0.5) * stride);
        depth += mass_density(p, mass_cover(p.xz), stride) * stride;
    }
    // 云里散射出来的光仍有一些往下走，云影不是全黑。
    let t = max(exp(-depth * CLOUD_THICK), 0.14 * exp(-depth * CLOUD_THICK * 0.12));
    return vec4(t, 0., 0., 1.);
}

// 太阳贴近地平线时，光有多少从云层底下斜着照进来，0..1。
fn under_clouds() -> f32 { return 1. - smoothstep(0.18, 0.50, g.sun.y); }

// 云层本身让主光漏到 `p` 多少，0..1。空气里的光柱看它。
fn cloud_gap(p: vec3<f32>) -> f32 {
    if p.y >= MASS_TOP { return 1.; }
    let grey = day.cloud.w;
    if !on(FX_CLOUDS) { return 1. - 0.75 * grey; }
    let q = (shade_place(p) - shade_centre()) / SHADE_REACH;
    let t = textureSampleLevel(shade_map, cloud_clamp, q * 0.5 + 0.5, 0.).r;
    // 图外当作半遮。
    let inside = 1. - smoothstep(0.85, 1., max(abs(q.x), abs(q.y)));
    let above = smoothstep(CLOUD_LOW, MASS_TOP, p.y);
    return mix(mix(mix(0.6, 0.25, grey), t, inside), 1., above);
}

// 雨天云洞正下方的地面比云薄的地方再亮几倍。
const HOLE_GAIN = 9.;
const HOLE_TINT = vec3(1.34, 1.06, 0.52);

// 主光照到地面和物体上还剩多少；雨天云洞正下方大于 1。
fn cloud_shade(p: vec3<f32>) -> f32 {
    let grey = day.cloud.w;
    let gap = cloud_gap(p);
    if grey <= 0. { return gap; }
    // 阴天漏下来的光斑边界收紧，亮处更亮；太阳贴近地平线时，光从云层底下斜着照进来，云挡不住。
    // 云洞正下方再亮一截：周围都沉在云影里，草坡被一束光扫亮才显得出来。
    let spot = smoothstep(0.08, 0.55, gap) + HOLE_GAIN * smoothstep(0.5, 0.95, gap) * (1. - under_clouds());
    return mix(gap, max(spot, 0.62 * under_clouds()), grey);
}

// 照到物体上的主光剩多少，带颜色：云洞漏下的日光没有被厚云搅匀，比四周的青灰暖。
fn ground_shade(p: vec3<f32>) -> vec3<f32> {
    let hole = day.cloud.w * (1. - under_clouds()) * smoothstep(0.3, 0.8, cloud_gap(p));
    return cloud_shade(p) * mix(vec3(1.), HOLE_TINT, hole);
}

// 清晨和雨天贴着水面和谷底的雾一团浓一团淡，`p` 是视线尽头。平均仍是 1。
fn drifts(p: vec2<f32>, d: f32) -> f32 {
    let dawn = smoothstep(0.002, 0.006, day.haze.x) * (1. - day.cloud.w) * (1. - day.haze.z) * day.haze.w * smoothstep(40., 140., d);
    let wet = day.cloud.w * (1. - under_clouds()) * smoothstep(80., 220., d);
    let part = max(dawn, wet);
    if part <= 0. { return 1.; }
    // 雨后的山谷里浓淡差得更多，一团团白雾之间露得出林子。
    return mix(1., mix(1., smoothstep(0.3, 0.7, flat_grain(GRAIN_SLIT, p, 0.3).r) * 2., mix(0.55, 0.62, wet)), part);
}

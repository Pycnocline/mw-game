// 云投在地上和空气里的影子：以相机为中心的一张图，记着主光穿过云层还剩多少。
// 图铺在云底那个平面上，任意一点先顺着主光的方向移到云底，再取。
@group(3) @binding(7) var shade_map: texture_2d<f32>;

// 从中心到边有多少格。
const SHADE_REACH = 1024.;

fn shade_place(p: vec3<f32>) -> vec2<f32> {
    return p.xz + g.sun.xz * ((CLOUD_LOW - p.y) / g.sun.y);
}

// 按整格挪动，相机走动时影子边缘不闪。画水中倒影时视点翻到了水下，要抬回原处。
fn shade_centre() -> vec2<f32> {
    let eye = g.eye_time.xyz + vec3(0., lens.planes.z, 0.);
    return floor(shade_place(eye) / 8.) * 8.;
}

@fragment fn shade_fs(s: Sky) -> @location(0) vec4<f32> {
    const STEPS = 12;
    let at = shade_centre() + s.ndc * vec2(1., -1.) * SHADE_REACH;
    let stride = min((CLOUD_HIGH - CLOUD_LOW) / g.sun.y, 1300.) / f32(STEPS);
    var depth = 0.;
    for (var k = 0; k < STEPS; k++) {
        let p = vec3(at.x, CLOUD_LOW, at.y) + g.sun.xyz * ((f32(k) + 0.5) * stride);
        depth += mass_density(p, mass_cover(p.xz)) * stride;
    }
    // 云里散射出来的光仍有一些往下走，云影不是全黑。
    let t = max(exp(-depth * CLOUD_THICK), 0.14 * exp(-depth * CLOUD_THICK * 0.12));
    return vec4(t, 0., 0., 1.);
}

// 主光到 `p` 之前穿过云还剩多少，0..1。
fn cloud_shade(p: vec3<f32>) -> f32 {
    if p.y >= CLOUD_HIGH { return 1.; }
    if !on(FX_CLOUDS) { return 1. - 0.75 * day.cloud.w; }
    let q = (shade_place(p) - shade_centre()) / SHADE_REACH;
    let t = textureSampleLevel(shade_map, cloud_clamp, q * 0.5 + 0.5, 0.).r;
    // 图外当作半遮。
    let inside = 1. - smoothstep(0.85, 1., max(abs(q.x), abs(q.y)));
    let above = smoothstep(CLOUD_LOW, CLOUD_HIGH, p.y);
    return mix(mix(mix(0.6, 0.25, day.cloud.w), t, inside), 1., above);
}

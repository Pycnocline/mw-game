// 高档：天空和方块着色与低档共用（见 shaders/），这里只有阴影怎么取样。
// 立体云在 shaders/clouds.wgsl，光柱是单独的半分辨率通道，见 ../shafts.wgsl。

// 影子离投下它的东西越远越虚：每隔一格，边缘宽出这么多格。
const SPREAD = 0.035;
// 边缘最多虚到多少个纹素。
const WIDEST = 5.;
const TAPS = 16;

// 近处：先在四周探一圈，全亮或全暗就不再细算；只有影子边缘才量遮挡物的距离。
fn near_sun(s: vec3<f32>) -> f32 {
    let t = g.shadow.y;
    let r = t * WIDEST * 0.7;
    let probe = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(-r, -r), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(r, -r), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(-r, r), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(r, r), s.z);
    if probe < 0.001 || probe > 4.999 { return probe / 5.; }
    let size = vec2<i32>(textureDimensions(shadow_map));
    let at = vec2<i32>(s.xy * vec2<f32>(size));
    var depth = 0.;
    var found = 0.;
    for (var k = 0; k < 9; k++) {
        let p = at + (vec2(k % 3, k / 3) - 1) * 3;
        let d = textureLoad(shadow_map, clamp(p, vec2(0), size - 1), 0);
        if d < s.z {
            depth += d;
            found += 1.;
        }
    }
    // 阴影图的深度范围是覆盖半径的四倍，换算成格。
    let gap = (s.z - depth / max(found, 1.)) * 4. * g.shadow.z;
    let texel = 2. * g.shadow.z * t;
    let width = clamp(gap * SPREAD / texel, 1., WIDEST) * t;
    var lit = 0.;
    for (var k = 0; k < TAPS; k++) {
        // 向日葵排列，各个方向都均匀，没有横竖条纹。
        let a = f32(k) * 2.399963;
        let d = sqrt((f32(k) + 0.5) / f32(TAPS)) * width;
        lit += textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(cos(a), sin(a)) * d, s.z);
    }
    return lit / f32(TAPS);
}

// 远处：范围大三倍、纹素也粗，取四次把边缘抹匀。
fn far_sun(world: vec3<f32>) -> f32 {
    if g.far.x < 0.5 { return 1.; }
    // 朝太阳推开半格，免得自己挡自己。
    let l = g.far_vp * vec4(world + g.sun.xyz * 0.5, 1.);
    let s = vec3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z);
    let t = g.far.y * 0.75;
    let v = textureSampleCompareLevel(far_map, shadow_cmp, s.xy + vec2(-t, -t), s.z)
        + textureSampleCompareLevel(far_map, shadow_cmp, s.xy + vec2(t, -t), s.z)
        + textureSampleCompareLevel(far_map, shadow_cmp, s.xy + vec2(-t, t), s.z)
        + textureSampleCompareLevel(far_map, shadow_cmp, s.xy + vec2(t, t), s.z);
    return mix(v / 4., 1., shadow_edge(s));
}

fn sunlit(s: vec3<f32>, world: vec3<f32>) -> f32 {
    if g.shadow.x < 0.5 { return 1.; }
    let edge = shadow_edge(s);
    if edge <= 0. { return near_sun(s); }
    let far = far_sun(world);
    if edge >= 1. { return far; }
    return mix(near_sun(s), far, edge);
}

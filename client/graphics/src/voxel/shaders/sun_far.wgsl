// 太阳的影子：远处那张怎么取样，近处和远处怎么接上。高档和最高档共用，近处的 near_sun 各写各的。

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

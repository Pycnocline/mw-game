// 最高档的云：形状与高档相同（../clouds.wgsl），光照换成多次散射的近似，写线性亮度。

// 光偏离原方向多少；各向同性时为 1。
fn lobe(c: f32, forward: f32) -> f32 {
    let g2 = forward * forward;
    return (1. - g2) / pow(max(1. + g2 - 2. * forward * c, 1e-3), 1.5);
}

// 穿过 `depth` 光学厚度后还有多亮。每多散射一次，光更弱、更钝，也钻得更深。
fn cloud_glow(depth: f32, c: f32) -> f32 {
    var sum = 0.;
    var strength = 1.;
    var reach = 1.;
    var sharp = 1.;
    for (var k = 0; k < 4; k++) {
        // 向前的一瓣给出对着太阳的亮边，向后的一瓣让背着太阳的云不发黑。
        let phase = mix(lobe(c, -0.35 * sharp), min(lobe(c, 0.82 * sharp), 9.), 0.55);
        sum += strength * phase * exp(-depth * reach);
        strength *= 0.55;
        reach *= 0.38;
        sharp *= 0.5;
    }
    return sum * 0.36;
}

// rgb 是已乘覆盖率的线性亮度，a 是覆盖率。
fn lit_clouds(at: vec3<f32>, dir: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    if abs(dir.y) < 0.015 { return vec4(0.); }
    let a = (CLOUD_LOW - at.y) / dir.y;
    let b = (CLOUD_HIGH - at.y) / dir.y;
    let near = max(min(a, b), 0.);
    let far = min(max(a, b), near + 1100.);
    if far <= near || near > 9000. { return vec4(0.); }
    let c = dot(dir, g.sun.xyz);
    let above = sky_on(vec3(0., 1., 0.));
    let below = sky_on(vec3(0., -1., 0.)) * 0.7 + above * 0.3;
    let sun = day.cloud.rgb * (1. - 0.9 * day.cloud.w);
    let stride = (far - near) / f32(steps);
    var light = vec3(0.);
    var clear = 1.;
    for (var k = 0; k < steps; k++) {
        let p = at + dir * (near + (f32(k) + jitter) * stride);
        let amount = cloud_cover(p.xz);
        let d = cloud_density(p, amount);
        if d <= 0. { continue; }
        let depth = cloud_depth_to_sun(p, amount, sun_steps) * CLOUD_THICK;
        let h = clamp((p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        let shade = sun * cloud_glow(depth, c) + mix(below, above, h) * mix(0.85, 0.45, d * (1. - h));
        let through = exp(-d * stride * CLOUD_THICK);
        light += clear * (1. - through) * shade;
        clear *= through;
        if clear < 0.01 { clear = 0.; break; }
    }
    let cover = 1. - clear;
    // 远处的云融进地平线的霭里。
    let seen = exp(-near / 5200.) * smoothstep(0.015, 0.07, abs(dir.y));
    return vec4(light, cover) * seen;
}

@fragment fn lit_clouds_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w - g.eye_time.xyz);
    let cell = vec2<i32>(s.clip.xy) & vec2(1);
    let jitter = f32(cell.x) * 0.5 + f32(cell.y) * 0.25 + 0.125;
    return lit_clouds(g.eye_time.xyz, dir, 40, 5, jitter);
}

fn reflected_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = lit_clouds(at, dir, 10, 2, 0.5);
    return back * (1. - s.a) + s.rgb;
}

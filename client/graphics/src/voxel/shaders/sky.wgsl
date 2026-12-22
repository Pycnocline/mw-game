// 天空颜色：白天是地平线到天顶的渐变，晨昏叠上金、粉、紫三段晚霞。
// 云由各档的 cloud_layer 给出。雾也取这里的颜色，远处地形因此直接融进它背后的天空。

fn sky_glow(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0., 1.);
    var c = mix(g.horizon.rgb, g.zenith.rgb, sqrt(up));
    let toward = dot(dir, g.sun.xyz);
    if on(FX_SKY) {
        // 只看水平方向上离太阳多近，决定地平线偏金还是偏粉。
        let side = dot(normalize(dir.xz + vec2(1e-4, 0.)), normalize(g.sun.xz + vec2(1e-4, 0.)));
        let turn = side * 0.5 + 0.5;
        let near = turn * turn * turn;
        let low = mix(vec3(0.80, 0.52, 0.62), vec3(1.0, 0.66, 0.42), near);
        let mid = mix(vec3(0.56, 0.42, 0.66), vec3(0.80, 0.50, 0.58), near);
        let high = vec3(0.27, 0.27, 0.58);
        let dusk = mix(mix(low, mid, smoothstep(0., 0.28, up)), high, smoothstep(0.12, 0.75, up));
        // 太阳落到地平线下以后，晚霞跟着暗下去。
        let lit = smoothstep(-0.28, 0.06, g.sun.y);
        c = mix(c, dusk * lit, g.zenith.w * 0.88 * lit);
    }
    let s = max(toward, 0.);
    let s2 = s * s;
    let s10 = s2 * s2 * s2 * s2 * s2;
    let s20 = s10 * s10;
    return c + vec3(1., 0.72, 0.42) * (s10 * 0.16 + s20 * s20 * s20 * 0.12) * g.sun.w * sun_through();
}

fn sun_disc(dir: vec3<f32>) -> vec3<f32> {
    let s = max(dot(dir, g.sun.xyz), 0.);
    return vec3(1., 0.86, 0.62) * smoothstep(0.9993, 0.9996, s) * 1.5 * max(1. - g.shadow.w * 1.25, 0.);
}

struct Sky { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> }

@vertex fn sky_vs(@builtin(vertex_index) k: u32) -> Sky {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return Sky(vec4(p, 1., 1.), p);
}

@fragment fn sky_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w - g.eye_time.xyz);
    let c = cloud_layer(g.eye_time.xyz, dir, sky_glow(dir) + sun_disc(dir) * step(0., dir.y));
    // 不到一级灰度的抖动，消掉缓慢渐变里的色带。
    let grain = fract(52.9829189 * fract(dot(s.clip.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    return encode(c + grain / 255.);
}

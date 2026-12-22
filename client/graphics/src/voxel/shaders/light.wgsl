// 方块受光与空气：把顶点给出的天光、灯光和直射光合起来，再按距离融进天色。
fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    var light = i.ambient;
    let held = held_level(i.world);
    if held > 0. { light += lamp_colour(held); }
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

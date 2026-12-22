// 从水下往上看水面：正上方透出弯折的天，斜着看全反射，映出水底。结构和常数在 water.wgsl。

// `at` 是水面坐标和一个像素的跨度。返回还没融进天空的颜色。
fn water_from_below(i: Water, frame: mat3x3<f32>, to: vec3<f32>, at: vec4<f32>) -> vec3<f32> {
    let far = length(to);
    // 朝眼睛翻过来：y 指向水里。
    let v = (-to / far) * frame * vec3(1., -1., 1.);
    let s = slope_at(at.xy, length(at.zw));
    let calm = select(0., select(0.3, liveliness(i.world.y), i.wet == 1u), on(FX_WATER));
    var n = normalize(vec3(s.at.x * calm, 1., s.at.y * calm));
    // 太斜时波面会背对眼睛，扶正一些。
    n = normalize(n + v * max(0.02 - dot(n, v), 0.));
    let flip = vec3(1., -1., 1.);

    // 映出的水底：画面里找不到就是水自己的颜色。
    var mirrored = water_body(i, 30.);
    if on(FX_WATER) {
        var r = reflect(-v, n);
        r.y = max(r.y, 0.002);
        let echo = screen_echo(to, frame * (normalize(r) * flip), grain(i.clip.xy) * 0.9 + 0.1);
        mirrored = mix(mirrored, without_sky(echo.color, to), echo.seen);
    }

    let out = refract(-v, n, 1. / INTO_WATER);
    var c = mirrored;
    if dot(out, out) > 0.5 {
        // 出水后偏离直视方向多少，就在画面里挪多少；挪到近处的东西上就作废。
        let d = frame * (out * flip);
        let moved = g.view_proj * vec4(i.world + (d - to / far) * min(far, 6.) * 0.5, 1.);
        var uv = clamp(vec2(moved.x, -moved.y) / max(moved.w, 0.05) * 0.5 + 0.5, vec2(0.), vec2(0.9999));
        let size = vec2<f32>(textureDimensions(behind_depth));
        if ahead_of(textureLoad(behind_depth, vec2<i32>(uv * size), 0)) < ahead_of(i.clip.z) { uv = i.clip.xy / size; }
        c = mix(without_sky(behind_at(uv), to), mirrored, fresnel(-dot(out, n)));
    }
    let extinct = ABSORB / i.tone + SCATTER;
    return c * exp(-extinct * far) + water_body(i, far);
}

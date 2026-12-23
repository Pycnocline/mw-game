// 最高档高处的云：薄薄的鳞片云和丝状云，各当一张纸。受光和公用的函数在 clouds.wgsl。

// 高处的薄云离镜头太近时淡掉，穿过去的一刻不会闪一下。
fn sheet_near(height: f32, y: f32) -> f32 { return smoothstep(0., 80., abs(height - y)); }

// 高处的薄云。`above` 是天光。
fn high_clouds(at: vec3<f32>, dir: vec3<f32>, c: f32, above: vec3<f32>) -> vec4<f32> {
    let open = 1. - day.cloud.w;
    let steep = abs(dir.y);
    if steep < 0.01 || open < 0.02 { return vec4(0.); }
    let sun = cloud_sun() * sheet_light();
    // 金色的傍晚薄一些，露出蓝天，积云才是主角。
    let veils = (day.weather.z - 0.5) * 0.36 - 0.07 * golden();
    // 丝状云：顺着风拉得很长，薄得透光。
    let up = max((1700. - at.y) / dir.y, 1.);
    let w = at.xz + dir.xz * up;
    let bend = flat_grain(GRAIN_BEND, w, 0.55).r;
    let hair = cloud_grain(vec3(grain_at(GRAIN_HAIR, w) + vec2(0., bend * 0.5), 0.12));
    let thread = cloud_grain(vec3(grain_at(GRAIN_THREAD, w) + vec2(0., bend), 0.8));
    let wisp = smoothstep(0.42, 0.95, hair.r * 0.65 + thread.r * 0.35 + veils * 0.6) * smoothstep(0.35, 0.65, bend);
    let far = exp(-up / 16000.) * smoothstep(0.01, 0.08, steep) * open * select(0., sheet_near(1700., at.y), up > 1.);
    let thin = (1. - exp(-wisp * 0.8)) * far;
    var out = vec4((sun * cloud_glow(0.1, c) * 0.9 + above * 0.4) * thin, thin);
    cloud_pace = vec2(1., 3.) * thin / up;
    // 鳞片云：成片的小团，朝着日光的一侧亮。
    let mid = (950. - at.y) / dir.y;
    let q = at.xz + dir.xz * mid;
    let field = smoothstep(0.55, 0.70, flat_grain(GRAIN_FIELD, q, 0.4).r + veils);
    if field > 0. && mid > 0. {
        let here = scale_at(q, mid) * field;
        let toward = scale_at(q + g.sun.xz * 26., mid) * field;
        let cover = (1. - exp(-here * 2.2)) * exp(-mid / 11000.) * smoothstep(0.01, 0.07, steep) * open * sheet_near(950., at.y);
        let light = sun * cloud_glow(0.15 + toward * mix(1.7, 3., burning()), c) + above * 0.45;
        out = out * (1. - cover) + vec4(light, 1.) * cover;
        cloud_pace = mix(cloud_pace, vec2(1., 1.7) / mid, cover);
    }
    return out;
}

fn scale_at(q: vec2<f32>, away: f32) -> f32 {
    // 三层大小不同、各转一个角度的团叠起来，顺风的方向拉长。只轻轻扭一点，扭多了像指纹。
    let twist = flat_grain(GRAIN_TWIST, q, 0.9).rg - 0.5;
    let r = q + twist * 130.;
    let big = flat_grain(GRAIN_SCALE_BIG, r, 0.35).r;
    let body = flat_grain(GRAIN_SCALE_BODY, r, 0.2).r;
    let edge = flat_grain(GRAIN_SCALE_EDGE, r, 0.6).r;
    // 远处小团小于一个像素，抹成平均值，不闪。
    let fine = mix(edge, 0.5, smoothstep(2500., 7000., away));
    return smoothstep(0.40, 0.78, big * 0.34 + body * 0.40 + fine * 0.26);
}

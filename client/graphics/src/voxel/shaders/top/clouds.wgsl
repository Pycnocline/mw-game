// 最高档的云，写线性亮度。低处是有厚度的团块，沿用 ../clouds.wgsl 的雕刻办法，
// 哪里有云另算；高处是薄薄的鳞片云和丝状云，各当一张纸。光照用多次散射的近似。

// 低云的团块最高长到这里。
const MASS_TOP = 520.;

// 这条视线上的云每前进一帧在画面上挪多少，由两项算出，都按挡住了几成累加：
// x 是距离的倒数，y 再乘上飘的快慢（低云为 1）。没有云是 0，等于无穷远。
var<private> cloud_pace: vec2<f32>;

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
    // 太阳低时光从侧面进来，要横穿整团云，散射几次也钻不透，背光那半边沉下去，云才有厚度。
    let fade = mix(0.33, 0.44, (1. - smoothstep(0.10, 0.45, g.sun.y)) * (1. - day.cloud.w));
    for (var k = 0; k < 4; k++) {
        // 向前的一瓣给出对着太阳的亮边，向后的一瓣让背着太阳的云不发黑。
        let phase = mix(lobe(c, -0.35 * sharp), min(lobe(c, 0.82 * sharp), 9.), 0.55);
        sum += strength * phase * exp(-depth * reach);
        strength *= 0.6;
        reach *= fade;
        sharp *= 0.5;
    }
    return sum * 0.36;
}

// 积云少的日子，云又低又长，像一条条带子；多的日子才一堆堆翻上去。
fn flatness() -> f32 { return (1. - smoothstep(0.30, 0.62, day.weather.y)) * (1. - day.cloud.w); }

// 低云在平面上一点有多厚，0 没有。晴天是散开的团块；阴天连成片但留着薄处和缝，
// 日光从那里漏下来；雷雨时缝也合上。
fn mass_cover(p: vec2<f32>) -> f32 {
    let q = p + cloud_drift();
    let a = cloud_grain(vec3(q * mat2x2(0.8, 0.6, -0.6, 0.8) / 2700., 0.3)).r;
    let b = cloud_grain(vec3(q / 980., 0.7)).r;
    // 再揉一层细的，团块才不是圆的。
    let c = cloud_grain(vec3(q * mat2x2(0.6, -0.8, 0.8, 0.6) / 370., 0.1)).r;
    let n = a * 0.44 + b * 0.38 + c * 0.18;
    let grey = day.cloud.w;
    let storm = day.weather.x;
    // 晴天有多少积云天天不同。
    let more = (day.weather.y - 0.5) * 0.24 * (1. - grey) + 0.2 * storm;
    return smoothstep(mix(0.50, 0.16, grey) - more, mix(0.68, 0.72, grey) - more, n);
}

// 团块：底面平，顶上一簇簇翻起来。大团定轮廓，两层小团从外往里啃，越靠顶啃得越碎。
// `stride` 是取样一步多长，比步子还小的团看不准，抹平，不然云上会出一圈圈波纹。
fn heap(p: vec3<f32>, cover: f32, stride: f32) -> f32 {
    let h = (p.y - CLOUD_LOW) / (MASS_TOP - CLOUD_LOW);
    // 中间一大片一样高，只在边上矮下去，云顶才是一堆圆包而不是尖的。
    let top = mix(0.12, 1., smoothstep(0.05, 0.75, cover) * (0.55 + 0.45 * cover)) * mix(1., 0.42, flatness());
    let shape = sqrt(cover) * smoothstep(0., 0.04, h) * (1. - smoothstep(top * 0.35, top, h));
    if shape <= 0.02 { return 0.; }
    let q = p + vec3(cloud_drift(), 0.).xzy;
    let body = cloud_grain(q / vec3(310., 210., 310.)).r;
    let solid = body - (1. - shape) * 0.9;
    if solid <= 0. { return 0.; }
    let puff = cloud_grain(q / 118.).g;
    let curl = mix(cloud_grain(q / 43.).g, 0.5, smoothstep(12., 30., stride));
    let bite = (1. - puff) * 0.34 + (1. - curl) * mix(0.26, 0.16, day.cloud.w);
    return clamp((solid - bite * mix(0.55, 1., clamp(h * 2., 0., 1.))) * mix(11., 6., day.cloud.w), 0., 1.);
}

fn mass_density(p: vec3<f32>, cover: f32, stride: f32) -> f32 {
    let lump = heap(p, cover, stride);
    let grey = day.cloud.w;
    if grey <= 0. { return lump; }
    // 阴天在团块之间铺一层厚薄不匀的幕，薄的地方透亮。
    let h = (p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW);
    let body = cloud_grain((p + vec3(cloud_drift(), 0.).xzy) / vec3(520., 260., 520.)).r;
    let veil = smoothstep(0., 0.15, h) * (1. - smoothstep(0.25, 0.6, h)) * mix(0.10, 0.9, cover) * body;
    return max(lump, veil * 0.38 * grey);
}

// 从 `at` 朝日月穿过多少云。低太阳时光斜着走很远，每一步都重看那里有没有云。
fn mass_depth_to_sun(at: vec3<f32>, steps: i32) -> f32 {
    var sum = 0.;
    var far = 0.;
    var stride = 14.;
    for (var k = 0; k < steps; k++) {
        let p = at + g.sun.xyz * (far + stride * 0.5);
        if p.y > MASS_TOP { break; }
        sum += mass_density(p, mass_cover(p.xz), stride) * stride;
        far += stride;
        stride *= 2.;
    }
    return sum * CLOUD_THICK;
}

// 厚云透下来的光偏什么颜色：白天青灰，太阳低时像隔着一层奶油。与 mw-scene 的 tint.rs 同一条公式。
fn overcast_tint() -> vec3<f32> {
    return mix(vec3(1.01, 1.02, 0.76), vec3(0.71, 1.02, 1.27), smoothstep(0.36, 0.64, g.sun.y));
}

// 厚云把日光的颜色搅匀，只留一点原来的。
fn through_grey(light: vec3<f32>) -> vec3<f32> {
    let grey = dot(light, vec3(0.2126, 0.7152, 0.0722)) * overcast_tint();
    return mix(light, grey, 0.85 * day.cloud.w);
}

fn cloud_sun() -> vec3<f32> {
    // 太阳低时云边烧成金色：色调曲线会冲淡很亮的颜色，再补浓一次。
    let low = (1. - smoothstep(0.12, 0.40, g.sun.y)) * smoothstep(0.6, 1., day.blush.g) * (1. - day.cloud.w);
    let pale = vec3(dot(day.cloud.rgb, vec3(0.2126, 0.7152, 0.0722)));
    // 天边已经发红时也往金色带一点，不然云是粉的。
    let warm = (1. - smoothstep(0.12, 0.40, g.sun.y)) * smoothstep(0., 0.05, g.sun.y) * day.sun_light.w;
    let gold = max(mix(pale, day.cloud.rgb, 1. + 0.55 * low), vec3(0.)) * mix(vec3(1.), mix(vec3(1., 1.19, 0.48), vec3(0.97, 1.22, 0.32), low), warm);
    return through_grey(gold) * (1. - 0.35 * day.cloud.w) * (1. - 0.75 * day.weather.x);
}

// 高处的薄云。`above` 是天光。
fn high_clouds(at: vec3<f32>, dir: vec3<f32>, c: f32, above: vec3<f32>) -> vec4<f32> {
    let open = 1. - day.cloud.w;
    if dir.y < 0.01 || open < 0.02 { return vec4(0.); }
    let sun = cloud_sun();
    let veils = (day.weather.z - 0.5) * 0.36;
    // 丝状云：顺着风拉得很长，薄得透光。
    let up = (1700. - at.y) / dir.y;
    let w = (at.xz + dir.xz * up + cloud_drift() * 3.) * mat2x2(0.94, 0.34, -0.34, 0.94);
    let bend = cloud_grain(vec3(w / 9000., 0.55)).r;
    let hair = cloud_grain(vec3(w.x / 7000., w.y / 1500. + bend * 0.5, 0.12));
    let thread = cloud_grain(vec3(w.x / 2600., w.y / 420. + bend, 0.8));
    let wisp = smoothstep(0.42, 0.95, hair.r * 0.65 + thread.r * 0.35 + veils * 0.6) * smoothstep(0.35, 0.65, bend);
    let far = exp(-up / 16000.) * smoothstep(0.01, 0.08, dir.y) * open;
    let thin = (1. - exp(-wisp * 0.8)) * far;
    var out = vec4((sun * cloud_glow(0.1, c) * 0.9 + above * 0.4) * thin, thin);
    cloud_pace = vec2(1., 3.) * thin / up;
    // 鳞片云：成片的小团，朝着日光的一侧亮。
    let mid = (950. - at.y) / dir.y;
    let q = at.xz + dir.xz * mid + cloud_drift() * 1.7;
    let field = smoothstep(0.55, 0.70, cloud_grain(vec3(q / 7600., 0.4)).r + veils);
    if field > 0. {
        let here = scale_at(q, mid) * field;
        let toward = scale_at(q + g.sun.xz * 26., mid) * field;
        let cover = (1. - exp(-here * 2.2)) * exp(-mid / 11000.) * smoothstep(0.01, 0.07, dir.y) * open;
        let light = sun * cloud_glow(0.15 + toward * 1.7, c) + above * 0.45;
        out = out * (1. - cover) + vec4(light, 1.) * cover;
        cloud_pace = mix(cloud_pace, vec2(1., 1.7) / mid, cover);
    }
    return out;
}

fn scale_at(q: vec2<f32>, away: f32) -> f32 {
    // 三层大小不同、各转一个角度的团叠起来，顺风的方向拉长。只轻轻扭一点，扭多了像指纹。
    let twist = cloud_grain(vec3(q / 2300., 0.9)).rg - 0.5;
    let r = (q + twist * 130.) * mat2x2(0.94, 0.34, -0.34, 0.94);
    let big = cloud_grain(vec3(r.x / 1500., r.y / 820., 0.35)).r;
    let body = cloud_grain(vec3(r.x / 560., r.y / 270., 0.2)).r;
    let s = r * mat2x2(0.8, 0.6, -0.6, 0.8);
    let edge = cloud_grain(vec3(s.x / 210., s.y / 130., 0.6)).r;
    // 远处小团小于一个像素，抹成平均值，不闪。
    let fine = mix(edge, 0.5, smoothstep(2500., 7000., away));
    return smoothstep(0.40, 0.78, big * 0.34 + body * 0.40 + fine * 0.26);
}

// rgb 是已乘覆盖率的线性亮度，a 是覆盖率。
fn lit_clouds(at: vec3<f32>, dir: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    cloud_pace = vec2(0.);
    if abs(dir.y) < 0.004 { return vec4(0.); }
    let c = dot(dir, g.sun.xyz);
    let above = sky_on(vec3(0., 1., 0.));
    let high = high_clouds(at, dir, c, above);
    let a = (CLOUD_LOW - at.y) / dir.y;
    let b = (MASS_TOP - at.y) / dir.y;
    let near = max(min(a, b), 0.);
    let far = min(max(a, b), near + 1100.);
    if far <= near || near > 16000. { return high; }
    // 阴天的云底晒不到天光，偏暗偏蓝。
    let below = (sky_on(vec3(0., -1., 0.)) * 0.7 + above * 0.3) * mix(vec3(1.), 0.40 * mix(overcast_tint(), overcast_tint() * overcast_tint(), 0.8), day.cloud.w);
    // 阴天只有太阳附近的云透亮，离得远的沉下去。太阳低时光从侧面钻进云底，亮的一片更宽。
    let wide = under_clouds();
    let sun = cloud_sun() * mix(1., 0.13 + 0.09 * wide + mix(2.7, 3.8, wide) * pow(smoothstep(0.4 - 0.4 * wide, 1., c), 2.6), day.cloud.w);
    let stride = (far - near) / f32(steps);
    var light = vec3(0.);
    var clear = 1.;
    var nearness = 0.;
    for (var k = 0; k < steps; k++) {
        let away = near + (f32(k) + jitter) * stride;
        let p = at + dir * away;
        let amount = mass_cover(p.xz);
        let d = mass_density(p, amount, stride);
        if d <= 0. { continue; }
        let depth = mass_depth_to_sun(p, sun_steps);
        let h = clamp((p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        // 阴天厚的地方透不下多少日光，云腹沉成蓝灰，只有薄处亮。
        let lit = sun * mix(1., 1. - 0.75 * smoothstep(0.15, 0.75, amount), day.cloud.w);
        let shade = lit * cloud_glow(depth, c) + mix(below, above, h) * mix(0.85, 0.45, d * (1. - h));
        let through = exp(-d * stride * CLOUD_THICK);
        light += clear * (1. - through) * shade;
        nearness += clear * (1. - through) / max(away, 1.);
        clear *= through;
        if clear < 0.01 { clear = 0.; break; }
    }
    let cover = 1. - clear;
    // 远处的云融进地平线的霭里。
    let seen = exp(-near / 7000.) * smoothstep(0.004, 0.035, abs(dir.y));
    let low = vec4(light, cover) * seen;
    cloud_pace = nearness * seen + cloud_pace * (1. - low.a);
    return low + high * (1. - low.a);
}

struct CloudSheet {
    @location(0) color: vec4<f32>,
    @location(1) pace: vec2<f32>, // 见 cloud_pace，运动信息通道读它
}

// 云图的这一格会不会被取用：只有天空和融进天空的远处才取，见 `into_sky`。
// 一格会被周围 6×6 个像素取到。
// `middle` 是这一格中心在画面上的位置，0..1。云图的边长是画面的一半向上取整，宽高是单数时
// 一格不正好盖两个像素，不能拿格子编号去乘。
fn clouds_wanted(middle: vec2<f32>, dir: vec3<f32>) -> bool {
    // 站在云底以下往下看，没有云。
    if g.eye_time.y < CLOUD_LOW && dir.y < -0.004 { return false; }
    let size = vec2<f32>(textureDimensions(depth_map));
    // 雾的起点按直线距离算，深度按沿视线方向算，换算后再近一点，宁可多画。
    let ahead = 0.95 * g.range.x / length(lens.corner.xyz + lens.right.xyz * middle.x + lens.down.xyz * middle.y);
    let near = lens.planes.x;
    let far = lens.planes.y;
    let depth = min((far - near * far / max(ahead, near)) / (far - near), 1.);
    for (var k = 0; k < 9; k++) {
        let at = middle + (vec2(f32(k % 3), f32(k / 3)) - 1.) * 2. / size;
        if any(textureGatherCompare(depth_map, shadow_cmp, at, depth) > vec4(0.)) { return true; }
    }
    return false;
}

@fragment fn lit_clouds_fs(s: Sky) -> CloudSheet {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    if !clouds_wanted(s.ndc * vec2(0.5, -0.5) + 0.5, dir) { return CloudSheet(vec4(0.), vec2(0.)); }
    let cell = vec2<i32>(s.clip.xy) & vec2(1);
    let jitter = f32(cell.x) * 0.5 + f32(cell.y) * 0.25 + 0.125;
    let color = lit_clouds(g.eye_time.xyz, dir, 56, 5, jitter);
    return CloudSheet(color, cloud_pace);
}

fn reflected_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = lit_clouds(at, dir, 10, 2, 0.5);
    return back * (1. - s.a) + s.rgb;
}

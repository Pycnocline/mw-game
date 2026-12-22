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
    let low = mix(0.33, 0.44, (1. - smoothstep(0.10, 0.45, g.sun.y)) * (1. - day.cloud.w));
    // 月光弱，眼睛分不出云里的深浅；照太阳的算法，云心会比夜空还黑，像贴上去的剪影。
    let fade = mix(low, 0.18, day.moon_light.w * (1. - day.cloud.w));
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
    let b = flat_grain(GRAIN_MASS_SMALL, p, 0.7).r;
    // 再揉一层细的，团块才不是圆的。
    let c = flat_grain(GRAIN_MASS_EDGE, p, 0.1).r;
    // 大的轮廓只取用得上的那种：阴雨天和积云多的日子没有长条，不多取一次。
    let banded = flatness();
    var n = 0.;
    if banded < 1. { n = (flat_grain(GRAIN_MASS_WIDE, p, 0.3).r * 0.44 + b * 0.38 + c * 0.18) * (1. - banded); }
    // 又低又长的云顺着风连成一条条，越近地平线叠得越密。
    if banded > 0. { n += (flat_grain(GRAIN_MASS_BAND, p, 0.45).r * 0.62 + b * 0.22 + c * 0.16) * banded; }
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
    // 云底中间平，边上收上去；一刀切平的话，头顶的云会露出笔直的硬边。
    let foot = 0.12 * (1. - cover) * (1. - day.cloud.w);
    let shape = sqrt(cover) * smoothstep(foot, foot + 0.05, h) * (1. - smoothstep(top * 0.35, top, h));
    if shape <= 0.02 { return 0.; }
    let body = deep_grain(GRAIN_HEAP, p, 210.).r;
    let solid = body - (1. - shape) * 0.9;
    if solid <= 0. { return 0.; }
    let puff = deep_grain(GRAIN_PUFF, p, 118.).g;
    let curl = mix(deep_grain(GRAIN_CURL, p, 43.).g, 0.5, smoothstep(12., 30., stride));
    let bite = (1. - puff) * 0.34 + (1. - curl) * mix(0.26, 0.16, day.cloud.w);
    return clamp((solid - bite * mix(0.55, 1., clamp(h * 2., 0., 1.))) * mix(11., 6., day.cloud.w), 0., 1.);
}

fn mass_density(p: vec3<f32>, cover: f32, stride: f32) -> f32 {
    let lump = heap(p, cover, stride);
    let grey = day.cloud.w;
    if grey <= 0. { return lump; }
    // 阴天在团块之间铺一层厚薄不匀的幕，薄的地方透亮。
    let h = (p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW);
    let body = deep_grain(GRAIN_VEIL, p, 260.).r;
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

// 镜头在云底以下多少格起，按“看得见云的侧面和顶面”来画；再低就是站在地上的画法。
const CLOUD_RISE = 100.;

// 镜头升到云里或云上了吗，0..1。从地面飞上来时平滑过渡。
fn aloft(y: f32) -> f32 { return smoothstep(CLOUD_LOW - CLOUD_RISE, CLOUD_LOW, y); }

// 视线穿过云层的那一段：从多远到多远。云里和云上看得更远，云海才铺得到天边。
fn cloud_span(at: vec3<f32>, dir: vec3<f32>) -> vec2<f32> {
    let rise = select(-1., 1., dir.y >= 0.) * max(abs(dir.y), 1e-4);
    let a = (CLOUD_LOW - at.y) / rise;
    let b = (MASS_TOP - at.y) / rise;
    let near = max(min(a, b), 0.);
    return vec2(near, min(max(a, b), near + cloud_reach(at.y)));
}

fn cloud_reach(y: f32) -> f32 { return mix(1100., 5000., aloft(y)); }

// 高处的薄云离镜头太近时淡掉，穿过去的一刻不会闪一下。
fn sheet_near(height: f32, y: f32) -> f32 { return smoothstep(0., 80., abs(height - y)); }

// 高处的薄云。`above` 是天光。
fn high_clouds(at: vec3<f32>, dir: vec3<f32>, c: f32, above: vec3<f32>) -> vec4<f32> {
    let open = 1. - day.cloud.w;
    let steep = abs(dir.y);
    if steep < 0.01 || open < 0.02 { return vec4(0.); }
    let sun = cloud_sun();
    let veils = (day.weather.z - 0.5) * 0.36;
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
        let light = sun * cloud_glow(0.15 + toward * 1.7, c) + above * 0.45;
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

// rgb 是已乘覆盖率的线性亮度，a 是覆盖率。
fn lit_clouds(at: vec3<f32>, dir: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    cloud_pace = vec2(0.);
    let over = aloft(at.y);
    if over <= 0. && abs(dir.y) < 0.004 { return vec4(0.); }
    let c = dot(dir, g.sun.xyz);
    let above = sky_on(vec3(0., 1., 0.));
    let high = high_clouds(at, dir, c, above);
    let span = cloud_span(at, dir);
    let near = span.x;
    let far = span.y;
    if far <= near || near > 16000. { return high; }
    // 阴天的云底晒不到天光，偏暗偏蓝。
    let below = (sky_on(vec3(0., -1., 0.)) * 0.7 + above * 0.3) * mix(vec3(1.), 0.66 * mix(overcast_tint(), overcast_tint() * overcast_tint(), 0.8), day.cloud.w);
    // 阴天只有太阳附近的云透亮，离得远的沉下去。太阳低时光从侧面钻进云底，亮的一片更宽。
    let wide = under_clouds();
    let sun = cloud_sun() * mix(1., 0.22 + 0.15 * wide + mix(3.6, 5.2, wide) * pow(smoothstep(0.4 - 0.4 * wide, 1., c), 2.6), day.cloud.w);
    // 从云里往外看时，近处走得密、远处走得疏。
    let bend = over * exp(-near / 400.);
    let reach = cloud_reach(at.y);
    var light = vec3(0.);
    var clear = 1.;
    var nearness = 0.;
    var kept = 0.;
    for (var k = 0; k < steps; k++) {
        let part = (f32(k) + jitter) / f32(steps);
        let along = (far - near) * mix(part, part * part, bend);
        let stride = (far - near) / f32(steps) * mix(1., 2. * part, bend);
        let away = near + along;
        let p = at + dir * away;
        let amount = mass_cover(p.xz);
        // 走到头时渐渐变薄，不会齐齐切断。
        let d = mass_density(p, amount, stride) * (1. - over * smoothstep(0.6, 1., along / reach));
        if d <= 0. { continue; }
        let depth = mass_depth_to_sun(p, sun_steps);
        let h = clamp((p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        // 阴天厚的地方透不下多少日光，云腹沉成蓝灰，只有薄处亮。
        let lit = sun * mix(1., 1. - 0.75 * smoothstep(0.15, 0.75, amount), day.cloud.w);
        let shade = lit * cloud_glow(depth, c) + mix(below, above, h) * mix(0.85, 0.45, d * (1. - h));
        let through = exp(-d * stride * CLOUD_THICK);
        // 云里和云上看过去，远的那些也要各自融进霭里。
        let haze = mix(1., exp(-along / 7000.), over);
        light += clear * (1. - through) * shade * haze;
        kept += clear * (1. - through) * haze;
        nearness += clear * (1. - through) / max(away, 1.);
        clear *= through;
        if clear < 0.01 { clear = 0.; break; }
    }
    let cover = mix(1. - clear, kept, over);
    // 远处的云融进地平线的霭里。
    let seen = exp(-near / 7000.) * mix(smoothstep(0.004, 0.035, abs(dir.y)), 1. - smoothstep(9000., 16000., near), over);
    let low = vec4(light, cover) * seen;
    // 往下看时高处的薄云挡在前面。
    if dir.y < 0. {
        cloud_pace += nearness * seen * (1. - high.a);
        return high + low * (1. - high.a);
    }
    cloud_pace = nearness * seen + cloud_pace * (1. - low.a);
    return low + high * (1. - low.a);
}

struct CloudSheet {
    @location(0) color: vec4<f32>,
    @location(1) pace: vec2<f32>, // 见 cloud_pace，运动信息通道读它
}

// 云图的这一格会不会被取用：在地上只有天空和融进天空的远处才取，见 `into_sky`。
// 一格会被周围 6×6 个像素取到。
// `middle` 是这一格中心在画面上的位置，0..1。云图的边长是画面的一半向上取整，宽高是单数时
// 一格不正好盖两个像素，不能拿格子编号去乘。
fn clouds_wanted(middle: vec2<f32>, dir: vec3<f32>) -> bool {
    // 站在云底以下往下看，没有云。
    if g.eye_time.y < CLOUD_LOW && dir.y < -0.004 { return false; }
    // 镜头升高以后云会挡在地面前面，每一格都用得上，见 air.wgsl 的 cloud_between。
    if aloft(g.eye_time.y) > 0. { return true; }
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

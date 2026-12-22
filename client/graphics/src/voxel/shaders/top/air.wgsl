// 最高档的雾和光柱。雾挡住多少光有公式，逐像素直接算；雾本身有多亮要看日月照不照得到，
// 半分辨率沿视线一步步走，再放大。草叶这类细东西的轮廓因此是清楚的。
// 深度和天光取自打光通道的同一组贴图。
@group(2) @binding(0) var air_half: texture_2d<f32>;

const AIR_STEPS = 24;
// 天空那边低处的雾算到这么远。
const AIR_REACH = 1500.;
// 一直照亮、一直走到天边时，光柱那个积分有多大。
const AIR_SHAFT_SPAN = 305.;

// 光照到空气里的 `p` 了吗。只取一次，靠步数和放大抹匀。
fn air_sunlit(p: vec3<f32>) -> f32 {
    return max(cloud_gap(p), 0.14 * day.cloud.w * under_clouds()) * air_unshaded(p);
}

// 同上，只看地形和树挡不挡，不管云。
fn air_unshaded(p: vec3<f32>) -> f32 {
    if g.shadow.x < 0.5 { return 1.; }
    let l = g.light_vp * vec4(p, 1.);
    let s = vec3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z - 0.002);
    let edge = shadow_edge(s);
    var near = 1.;
    if edge < 1. { near = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, s.z); }
    if edge <= 0. || g.far.x < 0.5 { return near; }
    let m = g.far_vp * vec4(p, 1.);
    let f = vec3(m.x * 0.5 + 0.5, 0.5 - m.y * 0.5, m.z - 0.001);
    let away = shadow_edge(f);
    var far = 1.;
    if away < 1. { far = mix(textureSampleCompareLevel(far_map, shadow_cmp, f.xy, f.z), 1., away); }
    return mix(near, far, edge);
}

// 4×4 格里每格的起点都不同，放大时取满 4×4 格，条纹正好互相抵消。
fn air_jitter(c: vec2<i32>) -> f32 {
    let x = vec2<u32>(c) & vec2(3u);
    let a = x.x ^ x.y;
    let k = ((a & 1u) << 3u) | ((x.y & 1u) << 2u) | (a & 2u) | ((x.y & 2u) >> 1u);
    return (f32(k) + 0.5) / 16.;
}

// 空气里的 `p` 露天几成：体素网格里每格存着天光，进屋几格就暗下来，屋里不会有室外的雾。
// 没有网格或还没写进来时用 `there`，视线尽头那个面的天光。
fn air_open(p: vec3<f32>, there: f32) -> f32 {
    var sky = there;
    let v = vec3<i32>(floor(p));
    if tracing.steps > 0. && !grid_waiting(v) { sky = f32((grid_cell(v) >> 16u) & 15u) / 15.; }
    return sky * sky * sky * sky;
}

// 往上散开的一层雾，从最浓的高度累加到 `y`，相当于多少格最浓的雾。
fn layer_below(y: f32, deep: f32) -> f32 {
    let h = y - day.mist.z;
    return select(deep * (1. - exp(-h / deep)), h, h < 0.);
}

// 这一层在从高度 `low` 出发、一共升高 `rise` 的光线上平均有多浓，最浓处为 1。
fn layer_share(low: f32, rise: f32, deep: f32) -> f32 {
    if abs(rise) > 0.05 { return (layer_below(low + rise, deep) - layer_below(low, deep)) / rise; }
    return exp(-max(low - day.mist.z, 0.) / deep);
}

// 高度 `y` 处每格挡掉多少光，不含到处都有的那层。
fn layers_at(y: f32) -> f32 {
    let h = max(y - day.mist.z, 0.);
    return day.mist.y * exp(-h / day.mist.w) + day.haze.x * exp(-h / day.haze.y);
}

// 一条视线上的雾：方向、走多远、到处都有的那层算多浓。
struct Ray {
    dir: vec3<f32>,
    reach: f32,
    even: f32,
    open: f32, // 融进天空的程度
    thin: f32, // 低处的雾留几成，近处的雨雾薄
}

// 大环在这么多倍远的地方才融进天空，与 `RingBend::CLEAR` 相同。
const LOFTY_CLEAR = 4.;

// `p` 是这条视线在画面上的像素。
fn air_ray(to: vec3<f32>, p: vec2<i32>) -> Ray {
    let code = u32(round(textureLoad(albedo_map, p, 0).a * 255.));
    return air_way(to, select(1., LOFTY_CLEAR, code == LOFTY));
}

// `far` 是融进天空的距离放远几倍。
fn air_way(to: vec3<f32>, far: f32) -> Ray {
    let d = length(to);
    // 加载范围的边缘已经融进天空，雾也跟着过渡到天空的算法，看不出接缝。
    let open = smoothstep(g.range.x, g.range.y, d / far);
    // 雨雾近处薄、远处厚：脚边的草坡颜色干净，几十格外才一层层淡下去。
    // 高处的空气干净得多，从云上看得清地面。
    let high = mix(1., 0.35, aloft(g.eye_time.y));
    // 傍晚的尘霾也一样，近处的暗部才压得住；清晨的雾贴着地面，近处也有。
    let dusk = under_clouds() * (1. - smoothstep(0., 0.0015, day.haze.x) * (1. - day.haze.z)) * day.haze.w;
    let near = mix(1., smoothstep(0., mix(260., 160., day.cloud.w), d), max(0.85 * day.cloud.w, 0.95 * dusk));
    // 天空的颜色里已含整层空气，只补低处的雾。
    return Ray(to / d, mix(min(d, g.range.y * far), AIR_REACH, open), day.mist.x * near * (1. - open) * high, open, near * high);
}

// 从高度 `low` 出发走完这条光线，背后的东西还剩多少。
fn air_clear(ray: Ray, low: f32) -> f32 {
    let rise = ray.dir.y * ray.reach;
    let layers = day.mist.y * layer_share(low, rise, day.mist.w) + day.haze.x * layer_share(low, rise, day.haze.y);
    return exp(-(ray.even + layers * ray.thin) * ray.reach);
}

// 云层里的细缝：同一束日光经过的点取到同一处，所以连成一道道光柱。
fn slit(p: vec3<f32>) -> f32 {
    return smoothstep(0.45, 0.58, flat_grain(GRAIN_SLIT, shade_place(p), 0.6).r);
}

// 朝 `dir` 看去雾有多亮：四面的光，和日月直接照到时另加的光。
struct AirGlow {
    around: vec3<f32>, // 前面没有挡着日月时
    shaded: vec3<f32>, // 站在山影里时：山后的霞光被山挡着，透不到这里
    beam: vec3<f32>,
}

// 云影里的空气靠细缝还能照到几成。
const CLOUD_LEAK = 0.28;

// 光柱落在地面景物前面时另乘的颜色。
const VALLEY_SHAFT = vec3(1.5, 1.15, 0.9);

// 晨霾比照着它的日光暗这么多，树影和远坡才分得出层次。
const MORNING_DIM = 0.6;

// 只留亮度，换成微微偏暖的白。
fn milk(c: vec3<f32>, part: f32) -> vec3<f32> {
    return mix(c, dot(c, vec3(0.2126, 0.7152, 0.0722)) * vec3(1.06, 1., 0.93), part);
}

// `sky` 是这里露天几成，`open` 是这条光线融进天空几成。
fn air_glow(dir: vec3<f32>, sky: f32, open: f32) -> AirGlow {
    // 四面的天光，加上从正前方透过来的，远处才接得上地平线。
    let ahead = sky_behind(vec3(dir.x, select(max(dir.y, 0.03), dir.y, dir.y < -0.03 && aloft(g.eye_time.y) > 0.), dir.z));
    var level = sky_on(vec3(0., 1., 0.)) * 0.65 + sky_on(vec3(0., -1., 0.)) * 0.35;
    // 晨霾里日光弹了许多次，整片都染上日光的颜色，影子里也有。
    let warm = smoothstep(0., 0.005, day.haze.x) * (1. - day.cloud.w);
    level = mix(level, day.main_light.rgb * 0.21, 0.65 * warm);
    let c = dot(dir, g.sun.xyz);
    // 厚云底下的雾不会比云亮。太阳低时日光从云底下斜穿过来，朝太阳那边的雾亮成一片。
    let lit = mix(1.15, 1.9, under_clouds() * smoothstep(0.3, 1., c));
    // 雨雾里的光弹了许多次，比云的青灰更中性；天空那边仍是云的颜色。
    let veil = overcast_tint();
    let milky = max(0.5 * day.cloud.w * (1. - open), 0.45 * warm);
    let calm = mix(1., MORNING_DIM, warm);
    let tone = sky * calm * mix(vec3(1.), lit * veil, day.cloud.w);
    // 山影里只剩那一侧天空的平均亮度，太阳周围最亮的那一块不算。
    let side = min(sky_on(normalize(vec3(dir.x, max(dir.y, 0.3), dir.z))), ahead);
    // 对着光看雾最亮。
    let phase = 0.25 * mix(lobe(c, -0.1), min(lobe(c, 0.76), mix(mix(3.5, 2., day.haze.z), 14., day.cloud.w)), 0.55);
    return AirGlow(milk(mix(level, ahead, 0.6) * tone, milky), milk(mix(level, side, 0.6) * tone, milky),
        through_grey(day.main_light.rgb) * phase * calm * mix(0.4, 1., day.haze.w));
}

// 这条视线上的雾平均有多亮。
@fragment fn march_air_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(at.xy);
    let size = vec2<i32>(textureDimensions(depth_map));
    let p = min(cell * 2, size - 1);
    let depth = textureLoad(depth_map, p, 0);
    let to = from_eye((vec2<f32>(p) + 0.5) / vec2<f32>(size), depth);
    let ray = air_ray(to, p);
    let dir = ray.dir;
    let there = max(textureLoad(light_map, p, 0).x, ray.open);
    let glow = air_glow(dir, 1., ray.open);
    let c = dot(dir, g.sun.xyz);
    let grey = day.cloud.w;
    let jitter = air_jitter(cell);
    var light = 0.;
    var around = 0.;
    var shaded = 0.;
    var total = 1e-6;
    var clear = 1.;
    // 阴天另算远处照到几成：相机站在云缝的亮处时，近处的雾会把远处一道道光柱盖住。
    var shafts = 0.;
    var spanned = 0.;
    // 厚云里还有许多比云影图更细的缝，远处低空总有几道光漏下来；往高处看是云本身，不加。
    let leak = CLOUD_LEAK * (1. - under_clouds()) * (1. - smoothstep(0.08, 0.32, dir.y));
    for (var k = 0; k < AIR_STEPS; k++) {
        // 近处密、远处疏。
        let a = (f32(k) + jitter) / f32(AIR_STEPS);
        let q = g.eye_time.xyz + dir * (ray.reach * a * a);
        let stride = ray.reach * 2. * a / f32(AIR_STEPS);
        let thick = ray.even + layers_at(q.y) * ray.thin;
        let through = exp(-thick * stride);
        let share = clear * (1. - through);
        // 洞里没有天光，雾不该自己亮；日光也照不进来，这样挡住阴影图漏进来的那一点。
        let skylit = air_open(q, there);
        let bare = air_unshaded(q);
        let seen = bare * max(cloud_gap(q), 0.14 * grey * under_clouds()) * smoothstep(0., 0.2, skylit);
        light += share * seen;
        around += share * skylit * bare;
        shaded += share * skylit * (1. - bare);
        let away = ray.reach * a * a;
        let far = stride * smoothstep(30., 120., away) * exp(-away / 380.);
        spanned += far;
        if grey > 0. { shafts += far * max(smoothstep(0.10, 0.7, seen), leak * bare) * slit(q); }
        total += share;
        clear *= through;
    }
    // 雨从云底一直落到地面，光柱在雨里也看得见，不靠低处的雾。
    let fall = min(ray.reach, max(CLOUD_LOW - g.eye_time.y, 1.) / max(dir.y, 0.02));
    // 照到几成按走过的这一段算，再按这一段占整条光柱多少打折：山谷前面有光柱，
    // 近处的东西挡在光柱中间时，也不会比它背后的雾还亮。
    let rain = grey * (1. - exp(-0.0016 * fall)) * smoothstep(0.10, 0.45, shafts / max(spanned, 1.)) * sqrt(min(spanned / AIR_SHAFT_SPAN, 1.));
    // 雨滴比雾更散，侧着看也亮。往高处渐隐，不把云冲白。
    let wet_phase = 0.30 * mix(1.2, min(lobe(c, 0.65), 8.), 0.6);
    return vec4((glow.beam * light + glow.around * around + glow.shaded * shaded) / total, wet_phase * rain * mix(1.8, 0.66, smoothstep(0., 0.40, dir.y)));
}

// 云在 `p` 处能占几成：载具里面和照不到天的屋里没有云，到边上平滑过渡。
fn cloud_room(p: vec3<f32>) -> f32 {
    var room = smoothstep(0.1, 0.6, air_open(p, 1.));
    if g.cabin_half.w > 0. {
        let out = abs((g.cabin * vec4(p, 1.)).xyz) - g.cabin_half.xyz;
        room *= smoothstep(-2., 0., max(out.x, max(out.y, out.z)));
    }
    return room;
}

const CLOUD_BEFORE_STEPS = 8;

// 从 `near` 到 `far` 这一段视线上的云挡住几成。近处走得密。
fn cloud_before(dir: vec3<f32>, near: f32, far: f32, jitter: f32) -> f32 {
    var sum = 0.;
    for (var k = 0; k < CLOUD_BEFORE_STEPS; k++) {
        let part = (f32(k) + jitter) / f32(CLOUD_BEFORE_STEPS);
        let p = g.eye_time.xyz + dir * (near + (far - near) * part * part);
        let stride = (far - near) * 2. * part / f32(CLOUD_BEFORE_STEPS);
        let d = mass_density(p, mass_cover(p.xz), stride);
        if d > 0. { sum += d * stride * cloud_room(p); }
    }
    return 1. - exp(-sum * CLOUD_THICK);
}

// 镜头在云里或云上时，挡在 `to` 那个东西前面的云。云图只有整条视线上的云，所以颜色取云图的，
// 挡住多少另量到这个东西为止；远得快穿出云层时直接用云图，和旁边的天空接得上。
// `gone` 是这个东西融进天空的程度，融得越多越要和旁边天空上的云一样。
fn cloud_between(to: vec3<f32>, gone: f32, jitter: f32) -> vec4<f32> {
    let eye = g.eye_time.xyz;
    let over = aloft(eye.y);
    if over <= 0. || !on(FX_CLOUDS) { return vec4(0.); }
    let d = length(to);
    let dir = to / d;
    let span = cloud_span(eye, dir);
    if span.y <= span.x || d <= span.x { return vec4(0.); }
    let sheet = cloud_seen(eye, dir);
    if sheet.a <= 0.002 { return vec4(0.); }
    let whole = max(smoothstep(0.5, 1., (d - span.x) / (span.y - span.x)) * smoothstep(100., 200., d), gone);
    if whole >= 1. { return sheet * over; }
    let part = min(cloud_before(dir, span.x, min(d, span.y), jitter) / sheet.a, 1.);
    return sheet * over * mix(part, 1., whole);
}

@fragment fn cover_air_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(depth_map)) - 1;
    let depth = textureLoad(depth_map, p, 0);
    let here = ahead_of(depth);
    let first = (p - 1) / 2 - vec2(1);
    let edge = vec2<i32>(textureDimensions(air_half)) - 1;
    var sum = vec4(0.);
    var weight = 0.;
    for (var k = 0; k < 16; k++) {
        let q = clamp(first + vec2(k & 3, k >> 2u), vec2(0), edge);
        let there = ahead_of(textureLoad(depth_map, min(q * 2, last), 0));
        // 深度差得远的格子属于别的东西，少取。
        let w = exp(-abs(there - here) / (0.05 * here + 0.3)) + 1e-5;
        sum += textureLoad(air_half, q, 0) * w;
        weight += w;
    }
    let to = from_eye(at.xy / vec2<f32>(textureDimensions(depth_map)), depth);
    let ray = air_ray(to, p);
    let clear = air_clear(ray, g.eye_time.y);
    let air = sum / weight;
    // 云洞漏下的光柱落在山谷前面时发白，比背后的天暖；衬着云时仍是云的颜色。
    let shaft = through_grey(day.main_light.rgb) * mix(VALLEY_SHAFT, vec3(1.), ray.open);
    let mist = air.rgb * (1. - clear) + shaft * air.a;
    // 天空像素上的云已经画好了。
    if depth >= 1. { return vec4(mist, clear); }
    // 加载范围之外的远景不经过打光通道，没有融进过天空，升高后在这里补上；几何贴图在那里是空的。
    var gone = 0.;
    if all(textureLoad(albedo_map, p, 0) == vec4(0.)) {
        let d = length(to);
        // 画得到的范围以外只剩零星几个方向上的海面，不管多高都融掉，不然天边会立着几根竖条。
        gone = max(smoothstep(mix(g.range.x, g.range.y, 0.4), g.range.y, d) * aloft(g.eye_time.y), smoothstep(0.85, 1., d / g.range.y));
    }
    let cloud = cloud_between(to, gone, air_jitter(p));
    let behind = mist + sky_behind(normalize(to)) * (clear * gone);
    // 近处的云挡在贴地的雾前面；融进天空的远景要和旁边的天空一样，是雾挡在云前面。
    let front = behind * (1. - cloud.a) + cloud.rgb;
    let back = mist + (sky_behind(normalize(to)) * gone * (1. - cloud.a) + cloud.rgb) * clear;
    return vec4(mix(front, back, gone), clear * (1. - gone) * (1. - cloud.a));
}

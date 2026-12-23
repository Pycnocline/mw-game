// 最高档的雾和光柱。雾挡住多少光有公式，逐像素直接算；雾本身有多亮要看日月照不照得到，
// 半分辨率沿视线一步步走，再放大。草叶这类细东西的轮廓因此是清楚的。
// 深度和天光取自打光通道的同一组贴图。
@group(2) @binding(0) var air_half: texture_2d<f32>;

const AIR_STEPS = 24;
// 天空那边低处的雾算到这么远。
const AIR_REACH = 1500.;
// 雨幕从地面起多厚，平着看最多隔着多少格。
const CURTAIN = vec2(60., 420.);
const AIR_SHAFT_SPAN = 305.; // 一直照亮、一直走到天边时，光柱那个积分有多大
// 光柱从这么远开始算（30 到 120 格渐显的中点）。
const AIR_SHAFT_NEAR = 75.;
const AIR_SHAFT_FADE = 380.; // 再往远每走这么多格淡到约三分之一
const SHAFT_GAIN = 3.; // 光柱多快亮到顶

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

// 清晨和雨天贴着水面和谷底的雾一团浓一团淡，`p` 是视线尽头。平均仍是 1。
fn drifts(p: vec2<f32>, d: f32) -> f32 {
    let dawn = smoothstep(0.002, 0.006, day.haze.x) * (1. - day.cloud.w) * (1. - day.haze.z) * day.haze.w * smoothstep(40., 140., d);
    let part = max(dawn, day.cloud.w * (1. - under_clouds()) * smoothstep(80., 220., d));
    if part <= 0. { return 1.; }
    return mix(1., 0.45 + 1.1 * smoothstep(0.3, 0.7, flat_grain(GRAIN_SLIT, p, 0.3).r), part);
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
    // 太阳低的阴天朝着光看，近处的雾也亮得看得见，漫过树的边缘。
    let toward = 1.6 * day.cloud.w * under_clouds() * smoothstep(0.75, 1., dot(to, g.sun.xyz) / d) * smoothstep(4., 30., d);
    let near = mix(1., smoothstep(0., mix(260., 160., day.cloud.w), d), max(0.85 * day.cloud.w, 0.95 * dusk)) + toward * (1. - open);
    // 天空的颜色里已含整层空气，只补低处的雾。云洞下的雨例外：天边也隔着雨幕，不补的话远山比背后的乌云还亮。
    let rise = max(to.y / d, 0.);
    let curtain = day.cloud.w * (1. - under_clouds()) * min(CURTAIN.x / max(rise * AIR_REACH, 1.), CURTAIN.y / AIR_REACH) * (1. - smoothstep(0.12, 0.34, rise));
    let even = day.mist.x * near * mix(1., curtain, open) * high;
    return Ray(to / d, mix(min(d, g.range.y * far), AIR_REACH, open), even, open, near * high * mix(drifts(g.eye_time.xz + to.xz, d), 1., open));
}

// 从高度 `low` 出发走完这条光线，背后的东西还剩多少。
fn air_clear(ray: Ray, low: f32) -> f32 {
    let rise = ray.dir.y * ray.reach;
    let layers = day.mist.y * layer_share(low, rise, day.mist.w) + day.haze.x * layer_share(low, rise, day.haze.y);
    return exp(-(ray.even + layers * ray.thin) * ray.reach);
}

// 云层里的细缝：同一束日光经过的点取到同一处，所以连成一道道光柱。
fn slit(p: vec3<f32>) -> f32 {
    let at = shade_place(p);
    return smoothstep(0.42, 0.62, flat_grain(GRAIN_SLIT, at, 0.6).r * 0.6 + flat_grain(GRAIN_SLIT_FINE, at, 0.2).r * 0.4);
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
const MORNING_DIM = 0.42;
// 金色的傍晚，山前面的雾比天边暗这么多，远山一层层是暗金的剪影，不是一片亮黄。
const DUSK_VEIL = 0.28;
// 晨雾里近处也隔着薄薄一层：最多盖住几成，走出多少格就盖足。
const NEAR_MIST = vec2(0.23, 14.);
// 太阳低的阴天，雾另外亮这么多。
const LOW_MIST = 0.4;
// 天边烧红时低空的霾另乘的颜色：日光斜穿厚厚的尘，只剩红光，也比上面的云暗。
const RUDDY_HAZE = vec3(0.78, 0.54, 0.42);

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
    // 清早和傍晚的阴天，天边一圈雾比头顶的云亮。
    let low = 1. - smoothstep(0.36, 0.58, g.sun.y);
    let lit = mix(1.15 + LOW_MIST * low, 1.9 + LOW_MIST * low, under_clouds() * smoothstep(0.3, 1., c));
    // 雨雾里的光弹了许多次，比云的青灰更中性；天空那边仍是云的颜色。
    let veil = overcast_tint();
    let milky = max(0.5 * day.cloud.w * (1. - open * mix(smoothstep(0.05, 0.25, dir.y), 1., under_clouds())), 0.75 * warm);
    let calm = mix(1., MORNING_DIM, warm) * mix(1., DUSK_VEIL, golden() * (1. - open));
    let ruddy = mix(vec3(1.), RUDDY_HAZE, burning());
    let tone = sky * calm * mix(vec3(1.), lit * veil, day.cloud.w) * ruddy;
    // 山影里只剩那一侧天空的平均亮度，太阳周围最亮的那一块不算。
    let side = min(sky_on(normalize(vec3(dir.x, max(dir.y, 0.3), dir.z))), ahead);
    // 对着光看雾最亮。
    let phase = 0.25 * mix(lobe(c, -0.1), min(lobe(c, 0.76), mix(mix(3.5, 2., day.haze.z), 14., day.cloud.w)), 0.55);
    return AirGlow(milk(mix(level, ahead, 0.6) * tone, milky), milk(mix(level, side, 0.6) * tone, milky),
        through_grey(day.main_light.rgb) * ruddy * phase * calm * mix(0.4, 1., day.haze.w));
}

// 这条视线上的雾平均有多亮；阴天另把光柱照到这一段的几成放在 a 里，成像留到放大之后再算：
// 每格的起点不同，先抹匀再过曲线，才不会在光柱里留下一行行细纹。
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
        let far = stride * smoothstep(30., 120., away) * exp(-away / AIR_SHAFT_FADE);
        spanned += far;
        if grey > 0. { shafts += far * max(smoothstep(0.05, 0.9, seen), leak * bare) * slit(q); }
        total += share;
        clear *= through;
    }
    return vec4((glow.beam * light + glow.around * around + glow.shaded * shaded) / total, shafts / max(spanned, 1.));
}

// 阴天这条视线上的光柱有多亮。`lit` 是走过的这一段里照到几成。
fn rain_shafts(ray: Ray, lit: f32) -> f32 {
    if day.cloud.w <= 0. { return 0.; }
    let dir = ray.dir;
    // 雨从云底一直落到地面，光柱在雨里也看得见，不靠低处的雾。
    let fall = min(ray.reach, max(CLOUD_LOW - g.eye_time.y, 1.) / max(dir.y, 0.02));
    // 再按这一段占整条光柱多少打折：山谷前面有光柱，近处的东西挡在光柱中间时，也不会比它背后的雾还亮。
    let spanned = AIR_SHAFT_FADE * (exp(-AIR_SHAFT_NEAR / AIR_SHAFT_FADE) - exp(-max(ray.reach, AIR_SHAFT_NEAR) / AIR_SHAFT_FADE));
    // 整片都照到的地方收住，不亮成一堵白墙。
    let lean = max(lit - 0.12, 0.);
    let rain = day.cloud.w * (1. - exp(-0.0016 * fall)) * (1. - exp(-SHAFT_GAIN * lean)) * sqrt(min(spanned / AIR_SHAFT_SPAN, 1.));
    // 雨滴比雾更散，侧着看也亮。往高处渐隐，不把云冲白。
    let wet_phase = 0.30 * mix(1.2, min(lobe(dot(dir, g.sun.xyz), 0.65), 8.), 0.6);
    // 仰头看时光柱只剩短短一截，留着就成了天上一条条断开的亮带。
    return wet_phase * rain * mix(1.8, 0.66, smoothstep(0., 0.40, dir.y)) * (1. - smoothstep(0.42, 0.62, dir.y));
}

@fragment fn cover_air_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(depth_map)) - 1;
    let depth = textureLoad(depth_map, p, 0);
    let here = ahead_of(depth);
    // 正好盖住 4×4 格的方窗，位置随像素连续移动：边上两排按盖住的部分算，块与块之间没有台阶。
    let place = at.xy * 0.5 - 2.;
    let first = vec2<i32>(floor(place));
    let part = place - floor(place);
    let edge = vec2<i32>(textureDimensions(air_half)) - 1;
    var sum = vec4(0.);
    var weight = 0.;
    for (var k = 0; k < 25; k++) {
        let cell = vec2(k % 5, k / 5);
        let q = clamp(first + cell, vec2(0), edge);
        let covered = select(select(vec2(1.), part, cell == vec2(4)), 1. - part, cell == vec2(0));
        let there = ahead_of(textureLoad(depth_map, min(q * 2, last), 0));
        // 深度差得远的格子属于别的东西，少取。
        let w = covered.x * covered.y * (exp(-abs(there - here) / (0.05 * here + 0.3)) + 1e-5);
        sum += textureLoad(air_half, q, 0) * w;
        weight += w;
    }
    let to = from_eye(at.xy / vec2<f32>(textureDimensions(depth_map)), depth);
    let ray = air_ray(to, p);
    let air = sum / weight;
    let dewy = smoothstep(0., 0.005, day.haze.x) * (1. - day.cloud.w) * (1. - max(burning(), golden()));
    let veiled = select(NEAR_MIST.x, 0., depth >= 1.) * dewy * (1. - exp(-here / NEAR_MIST.y));
    let clear = air_clear(ray, g.eye_time.y) * (1. - veiled);
    // 云洞漏下的光柱落在山谷前面时发白，比背后的天暖；衬着云时仍是云的颜色。
    let shaft = through_grey(day.main_light.rgb) * mix(VALLEY_SHAFT, vec3(1.), ray.open);
    let mist = air.rgb * (1. - clear) + shaft * rain_shafts(ray, air.a);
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

// 最高档的雾和光柱。雾挡住多少光有公式，逐像素直接算；雾本身有多亮要看日月照不照得到，
// 半分辨率沿视线一步步走，再放大。草叶这类细东西的轮廓因此是清楚的。
// 深度和天光取自打光通道的同一组贴图。
@group(2) @binding(0) var air_half: texture_2d<f32>;

const AIR_STEPS = 24;
// 天空那边低处的雾算到这么远。
const AIR_REACH = 1500.;

// 光照到空气里的 `p` 了吗。只取一次，靠步数和放大抹匀。
fn air_sunlit(p: vec3<f32>) -> f32 {
    let clouds = cloud_shade(p);
    if g.shadow.x < 0.5 { return clouds; }
    let l = g.light_vp * vec4(p, 1.);
    let s = vec3(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5, l.z - 0.002);
    let edge = shadow_edge(s);
    var near = 1.;
    if edge < 1. { near = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, s.z); }
    if edge <= 0. || g.far.x < 0.5 { return clouds * near; }
    let m = g.far_vp * vec4(p, 1.);
    let f = vec3(m.x * 0.5 + 0.5, 0.5 - m.y * 0.5, m.z - 0.001);
    let away = shadow_edge(f);
    var far = 1.;
    if away < 1. { far = mix(textureSampleCompareLevel(far_map, shadow_cmp, f.xy, f.z), 1., away); }
    return clouds * mix(near, far, edge);
}

// 4×4 格里每格的起点都不同，放大时取满 4×4 格，条纹正好互相抵消。
fn air_jitter(c: vec2<i32>) -> f32 {
    let x = vec2<u32>(c) & vec2(3u);
    let a = x.x ^ x.y;
    let k = ((a & 1u) << 3u) | ((x.y & 1u) << 2u) | (a & 2u) | ((x.y & 2u) >> 1u);
    return (f32(k) + 0.5) / 16.;
}

// 低处的雾从最浓的高度往上累加到 `y`，相当于多少格最浓的雾。
fn mist_below(y: f32) -> f32 {
    let h = y - day.mist.z;
    return select(day.mist.w * (1. - exp(-h / day.mist.w)), h, h < 0.);
}

// 一条视线上的雾：方向、走多远、到处都有的那层算多浓。
struct Ray {
    dir: vec3<f32>,
    reach: f32,
    even: f32,
    open: f32, // 融进天空的程度
}

fn air_ray(to: vec3<f32>) -> Ray {
    let d = length(to);
    // 加载范围的边缘已经融进天空，雾也跟着过渡到天空的算法，看不出接缝。
    let open = smoothstep(g.range.x, g.range.y, d);
    // 天空的颜色里已含整层空气，只补低处的雾。
    return Ray(to / d, mix(min(d, g.range.y), AIR_REACH, open), day.mist.x * (1. - open), open);
}

// 走完这条视线，背后的东西还剩多少。
fn air_clear(ray: Ray) -> f32 {
    let low = g.eye_time.y;
    let rise = ray.dir.y * ray.reach;
    var share = exp(-max(low - day.mist.z, 0.) / day.mist.w);
    if abs(rise) > 0.05 { share = (mist_below(low + rise) - mist_below(low)) / rise; }
    return exp(-(ray.even + day.mist.y * share) * ray.reach);
}

// 这条视线上的雾平均有多亮。
@fragment fn march_air_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(at.xy);
    let size = vec2<i32>(textureDimensions(depth_map));
    let p = min(cell * 2, size - 1);
    let depth = textureLoad(depth_map, p, 0);
    let to = from_eye((vec2<f32>(p) + 0.5) / vec2<f32>(size), depth);
    let ray = air_ray(to);
    let dir = ray.dir;
    // 洞里没有天光，雾不该自己亮。
    let sky = max(smoothstep(0., 0.3, textureLoad(light_map, p, 0).x), ray.open);
    // 四面的天光，加上从正前方透过来的，远处才接得上地平线。
    let ahead = sky_toward(vec3(dir.x, max(dir.y, 0.03), dir.z));
    let level = sky_on(vec3(0., 1., 0.)) * 0.65 + sky_on(vec3(0., -1., 0.)) * 0.35;
    // 厚云底下的雾不会比云亮。
    let around = mix(level, ahead, 0.6) * sky * (1. - 0.35 * day.cloud.w);
    let c = dot(dir, g.sun.xyz);
    // 对着光看雾最亮。
    let phase = 0.25 * mix(lobe(c, -0.1), min(lobe(c, 0.76), 14.), 0.55);
    let beam = day.main_light.rgb * phase;
    let jitter = air_jitter(cell);
    var light = 0.;
    var total = 1e-6;
    var clear = 1.;
    for (var k = 0; k < AIR_STEPS; k++) {
        // 近处密、远处疏。
        let a = (f32(k) + jitter) / f32(AIR_STEPS);
        let q = g.eye_time.xyz + dir * (ray.reach * a * a);
        let stride = ray.reach * 2. * a / f32(AIR_STEPS);
        let thick = ray.even + day.mist.y * exp(-max(q.y - day.mist.z, 0.) / day.mist.w);
        let through = exp(-thick * stride);
        let share = clear * (1. - through);
        light += share * air_sunlit(q);
        total += share;
        clear *= through;
    }
    return vec4(beam * light / total + around, 1.);
}

@fragment fn cover_air_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(depth_map)) - 1;
    let depth = textureLoad(depth_map, p, 0);
    let here = ahead_of(depth);
    let first = (p - 1) / 2 - vec2(1);
    let edge = vec2<i32>(textureDimensions(air_half)) - 1;
    var sum = vec3(0.);
    var weight = 0.;
    for (var k = 0; k < 16; k++) {
        let q = clamp(first + vec2(k & 3, k >> 2u), vec2(0), edge);
        let there = ahead_of(textureLoad(depth_map, min(q * 2, last), 0));
        // 深度差得远的格子属于别的东西，少取。
        let w = exp(-abs(there - here) / (0.05 * here + 0.3)) + 1e-5;
        sum += textureLoad(air_half, q, 0).rgb * w;
        weight += w;
    }
    let clear = air_clear(air_ray(from_eye(at.xy / vec2<f32>(textureDimensions(depth_map)), depth)));
    return vec4(sum / weight * (1. - clear), clear);
}

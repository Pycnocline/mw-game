// 太阳和月亮在水面上的碎光。`Slope` 和 `fresnel` 在 water.wgsl。
//
// 像素里看不清的细浪不抹成一片亮，而是分给一格格小波面：每格随机朝一个方向，朝向正好时才闪。
// 朝向按细浪的方差抽取，平均亮度与抹匀时相同。格子钉在水面上，镜头移动时闪点不跟着跑。

// 晨雾最浓时，雾把日光散开多少，折合成坡度方差。
const VEILED = 0.06;
// 全阴时隔着薄云看太阳，圆盘散成一片柔光，折合成坡度方差。
const CLOUDED = 0.0015;
// 雾里亮起来的不只是太阳那一点，水面多映出的亮光折成日光的几成。
const SILVERY = 0.4;

// 日光被晨雾散开几成。傍晚的尘霾和雨天的雾也记在 haze.x 里，但都没有晨雾浓（见 client/src/voxel/mist.rs），
// 不能算：雨天的水面会多出一片刺眼的亮斑。月光路不受影响。
fn misty() -> f32 {
    return smoothstep(0.0026, 0.0038, day.haze.x) * (1. - smoothstep(0.1, 0.5, day.cloud.w)) * day.haze.w;
}

// 晨雾里水面（河湖和海都算）映的多半是四面发白的雾，不是金色的太阳：颜色去掉八成，成一片银光。
// 隔着云的太阳也没那么黄，去掉不到一半。
fn silvered(light: vec3<f32>) -> vec3<f32> {
    let plain = dot(light, vec3(0.2126, 0.7152, 0.0722)) * vec3(1.02, 1., 1.02);
    return mix(light, plain, max(0.8 * misty(), 0.45 * veiled_sun()));
}

// 太阳被薄云遮散几成。
fn veiled_sun() -> f32 { return day.cloud.w * day.haze.w; }

// 雾和薄云散开的日光来自太阳四周一大片天，水里映着树和灯的地方（盖住 `covered` 成）就映不到它。
// 隔着云的太阳本来就暗，再收掉大半，不然水面糊成一块白。
fn unveiled(covered: f32) -> f32 {
    return (1. - covered * max(misty(), veiled_sun())) * (1. - 0.85 * veiled_sun());
}

// 主光圆盘折合成的坡度方差：圆盘越大，碎光越散。
fn light_spread() -> f32 {
    let wide = select(day.moon.w, day.sun.w, day.haze.w > 0.5);
    return wide * wide / 16. + VEILED * misty() + CLOUDED * veiled_sun();
}

// 日月光路横着收窄多少，近处和天边。横向的偏差按这么多倍算；照实算太宽，往天边也收得不明显。
const NARROW = vec2(1.35, 3.2);

// 波面把主光反射进眼睛的亮度。`v` 指向眼睛，`l` 指向光源，都以水面朝外的方向为 y。
fn glitter(s: Slope, v: vec3<f32>, l: vec3<f32>, spread: f32) -> f32 {
    let h = normalize(v + l);
    if h.y <= 0.01 || l.y <= 0. { return 0.; }
    // 太阳不是一个点，半径也算进方差里。
    let var_ = s.rest + spread;
    let across = normalize(vec2(-l.z, l.x) + vec2(1e-5, 0.));
    let tilt = -h.xz / h.y;
    let far = 1. - smoothstep(0.02, 0.32, v.y);
    let want = tilt + across * dot(tilt, across) * (mix(NARROW.x, NARROW.y, far) - 1.) * (1. - misty()) - s.at;
    let p = exp(-dot(want, want) / (2. * var_)) / (6.2831853 * var_);
    // 掠射时波峰挡住波谷，露出来的面积不会小到零。
    let c = max(v.y, 0.);
    let seen = 0.5 * c + 0.5 * sqrt(c * c + 0.637 * var_);
    let h2 = h.y * h.y;
    return p * fresnel(dot(v, h)) / (4. * h2 * h2 * max(seen, 1e-3));
}

// 细浪里分给小波面的一份，其余仍然抹匀，单个闪点才有大小。
const FACET = 0.9;
// 闪点的半径，以格为单位；`FACET_FILL` 是它平均盖住一格的多少。
const FACET_SIZE = 0.24;
const FACET_FILL = 6.2831853 * FACET_SIZE * FACET_SIZE;

// 日出换主光时雾和云从不认月亮变成认太阳，会跳一下，所以多出来的效果等太阳升起来再慢慢加。
fn risen() -> f32 { return smoothstep(0.02, 0.2, g.sun.y); }

// 晨雾里朝着太阳那边，河面的波成片地亮，一道一道，跟着真的波走，不分格子。背着太阳看没有。
fn wave_dash(s: Slope, v: vec3<f32>, l: vec3<f32>) -> f32 {
    let toward = normalize(v.xz + vec2(1e-5, 0.));
    let sunward = smoothstep(-0.2, 0.6, -dot(toward, normalize(l.xz + vec2(1e-5, 0.))));
    return 0.4 * smoothstep(0.05, 0.18, dot(s.at, toward)) * pow(1. - clamp(v.y, 0., 1.), 3.) * sunward * risen();
}

// 边长为 `size` 的一格小波面，闪给眼睛的亮度。
fn facet(s: Slope, p: vec2<f32>, size: f32, v: vec3<f32>, l: vec3<f32>, spread: f32) -> f32 {
    let q = p / size;
    let cell = vec2<i32>(floor(q));
    // 格子按世界位置编号，换渲染原点时闪点不变。
    let id = (cell + g.origin.xz * i32(4096. / size)) * 4 + vec2(i32(round(log2(size))) * 7919, 0);
    let a = cell_hash(id);
    let b = cell_hash(id + vec2(1, 0));
    let mid = vec2(cell_hash(id + vec2(2, 0)), cell_hash(id + vec2(3, 0))) * 0.4 + 0.3;
    let off = fract(q) - mid;
    let dot_ = exp(-dot(off, off) / (2. * FACET_SIZE * FACET_SIZE)) / FACET_FILL;
    // 小波面随浪转动，浪越短转得越快。
    let turn = 6.2831853 * a + g.eye_time.w * min(sqrt(20. / size), 7.) * (0.6 + 0.8 * b);
    let lean = sqrt(-2. * log(max(b, 1e-5)) * s.rest * FACET);
    let own = Slope(s.at + lean * vec2(cos(turn), sin(turn)), s.rest * (1. - FACET));
    return dot_ * glitter(own, v, l, spread);
}

// 宽 `width` 的一块水面。取相邻两种大小的格子按远近过渡，走近时闪点不会突然换一批。
fn glints(s: Slope, p: vec2<f32>, width: f32, v: vec3<f32>, l: vec3<f32>, spread: f32, sea: f32) -> f32 {
    // 日光被雾或云散开后哪个小波面都亮，没有单个的闪点，再一格格画就只剩格子的花纹，所以按平均算。
    let mist = max(smoothstep(0., 0.6, misty()), smoothstep(0., 0.5, veiled_sun()));
    var even = 0.;
    if mist > 0. { even = glitter(s, v, l, spread) + misty() * (1. - sea) * wave_dash(s, v, l); }
    if mist >= 1. { return even; }
    let level = log2(max(width, 0.004) * 1.5);
    let size = exp2(floor(level));
    return mix(mix(facet(s, p, size, v, l, spread), facet(s, p, size * 2., v, l, spread), fract(level)), even, mist);
}

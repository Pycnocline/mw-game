// 雨打在水面上：近处一圈圈涟漪，远处看不清单个的圈，只剩水面发毛。

// 全阴时水里映的天整片压暗，只有太阳附近特别亮的云照旧，水面才有明有暗，不是一块白。
// 亮到头顶天空的 1 / GLOOM 倍（约 29 倍）才不压，最多压到 GLOOMIEST。这是画面上的取舍。
const GLOOM = 0.035;
const GLOOMIEST = 0.05;
fn gloomy(c: vec3<f32>) -> vec3<f32> {
    let part = bright_of(c) / max(bright_of(sky_on(vec3(0., 1., 0.))), 1e-4);
    return c * mix(1., clamp(pow(part * GLOOM, 1.35), GLOOMIEST, 1.), veiled_sun() * risen());
}

// 雨最大时涟漪让坡度多出多少方差，单个方向。
const PELTED = 0.0020;
// 小涟漪的深浅，和积水里的一样；荡得开的大圈另算，见 WIDE。
const PELT = 1.;

// 下雨多半有风：雨最大时四张波形图各再高几成。水塘的长波起来，才会把天上的亮块拉弯。
const GUSTY = vec4(1.6, 2.2, 1.2, 0.3);

// 大些的河湖本来就有浪，雨点砸下来反而把几格以内的波压平，只留长波，四周的倒影才成形。
const BEATEN = vec4(1.2, 0.5, 0.35, 0.3);

// 下雨时四张波形图各剩几倍。`size` 见 liveliness；海不变。
fn gusts(rain: f32, size: f32, sea: f32) -> vec4<f32> {
    return mix(vec4(1.), mix(1. + GUSTY, BEATEN, smoothstep(STILL, 0.6, size)), rain * (1. - sea));
}

// 这里淋着多大的雨，0..1。只有露天的水面才有。
fn rain_on(i: Water) -> f32 {
    if i.wet != 1u || !on(FX_RAIN) { return 0.; }
    return smoothstep(0.5, 0.9, g.shadow.w) * smoothstep(0.93, 0.99, i.light.x);
}

// 大些的雨点砸出的圈能荡开几格远：一格 `WIDE` 宽的地方同时有两圈，活 `WIDE_LIFE` 秒，
// 圈上三四道细波，波长 `WIDE_WAVE` 格，坡度最多 `WIDE_STEEP`。
const WIDE = 2.;
const WIDE_LIFE = 3.2;
const WIDE_WAVE = 0.22;
const WIDE_STEEP = 0.17;

// 这些圈在 `spot` 处的坡度。
fn wide_rings(spot: Spot) -> vec2<f32> {
    let home = vec2<f32>(spot.base - (spot.base / i32(WIDE)) * i32(WIDE)) + spot.local;
    let cell = floor(home / WIDE);
    var sum = vec2(0.);
    for (var n = 0; n < 9; n++) {
        let c = cell + vec2(f32(n % 3), f32(n / 3)) - 1.;
        let id = spot.base / i32(WIDE) + vec2<i32>(c);
        let seed = cell_hash(id * 4);
        // 每格先后两圈，前一圈荡到一半后一圈才起。
        for (var e = 0; e < 2; e++) {
            let turn = g.eye_time.w / WIDE_LIFE + seed + 0.5 * f32(e);
            let age = fract(turn);
            let again = i32(floor(turn)) % 64 * 131 + e * 17;
            let mid = (c + vec2(cell_hash(id * 4 + vec2(1, again)), cell_hash(id * 4 + vec2(2, again)))) * WIDE;
            let off = home - mid;
            let away = max(length(off), 1e-3);
            let edge = age * WIDE * 0.95;
            // 波峰挤在圈的外沿往里一小段。
            let back = (edge - away) / (3. * WIDE_WAVE) - 1.;
            let ring = exp(-2. * back * back) * sin(6.2831853 * (away - edge) / WIDE_WAVE);
            sum += off / away * ring * (1. - age * age) * smoothstep(0., 0.12, age);
        }
    }
    return sum * WIDE_STEEP;
}

// `at` 是水面上的点，相对相机；`width` 是取样代表的宽度（格）。
fn pelted(s: Slope, at: vec2<f32>, away: f32, width: f32, rain: f32) -> Slope {
    // 一圈波纹约十分之一格宽，像素比它宽就只留统计上的起伏。
    let clear = (1. - smoothstep(0.03, 0.09, width)) * (1. - smoothstep(5., 14., away));
    var out = s;
    let broad = (1. - smoothstep(0.05, 0.12, width)) * (1. - smoothstep(12., 30., away));
    if broad > 0. {
        let eye = floor(g.eye_time.xz);
        out.at += wide_rings(Spot(vec2<i32>(eye) + g.origin.xz * 4096, at + (g.eye_time.xz - eye))) * broad * rain;
    }
    if clear > 0. {
        let eye = floor(g.eye_time.xz);
        let spot = Spot(vec2<i32>(eye) + g.origin.xz * 4096, at + (g.eye_time.xz - eye));
        // 法线往哪边偏，坡度就往反方向。
        let rings = drops(spot, 0.) + drops(Spot(spot.base + vec2(19, 7), spot.local), 0.);
        out.at -= rings.xz * PELT * clear * rain;
    }
    out.rest += PELTED * rain * (1. - clear);
    return out;
}

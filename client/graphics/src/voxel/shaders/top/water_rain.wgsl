// 雨打在水面上：近处一圈圈涟漪，远处看不清单个的圈，只剩水面发毛。

// 全阴时水里映的天整片压暗，只有太阳附近特别亮的云照旧，水面才有明有暗，不是一块白。
// 亮到头顶天空的 1 / GLOOM 倍（约 33 倍）才不压，最多压到 GLOOMIEST。这是画面上的取舍。
const GLOOM = 0.03;
const GLOOMIEST = 0.05;
fn gloomy(c: vec3<f32>) -> vec3<f32> {
    let part = bright_of(c) / max(bright_of(sky_on(vec3(0., 1., 0.))), 1e-4);
    return c * mix(1., clamp(part * GLOOM, GLOOMIEST, 1.), veiled_sun() * risen());
}

// 雨最大时涟漪让坡度多出多少方差，单个方向。
const PELTED = 0.0020;
// 涟漪比积水里的深多少：水更深，溅得更开。
const PELT = 1.6;

// 下雨多半有风：雨最大时四张波形图各再高几成。水塘的长波起来，才会把天上的亮块拉弯。
const GUSTY = vec4(1.6, 2.2, 1.2, 0.3);

// 大些的河湖本来就有浪，雨点砸下来反而把短波压平，长波照旧，四周的倒影才成形。
const BEATEN = vec4(1.4, 1.1, 0.35, 0.3);

// 下雨时四张波形图各剩几倍。`size` 见 liveliness；海不变。
fn gusts(rain: f32, size: f32, sea: f32) -> vec4<f32> {
    return mix(vec4(1.), mix(1. + GUSTY, BEATEN, smoothstep(STILL, 0.6, size)), rain * (1. - sea));
}

// 这里淋着多大的雨，0..1。只有露天的水面才有。
fn rain_on(i: Water) -> f32 {
    if i.wet != 1u || !on(FX_RAIN) { return 0.; }
    return smoothstep(0.5, 0.9, g.shadow.w) * smoothstep(0.93, 0.99, i.light.x);
}

// `at` 是水面上的点，相对相机；`width` 是取样代表的宽度（格）。
fn pelted(s: Slope, at: vec2<f32>, away: f32, width: f32, rain: f32) -> Slope {
    // 一圈波纹约十分之一格宽，像素比它宽就只留统计上的起伏。
    let clear = (1. - smoothstep(0.03, 0.09, width)) * (1. - smoothstep(5., 14., away));
    var out = s;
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

// 雨打在水面上：近处一圈圈涟漪，远处看不清单个的圈，只剩水面发毛。

// 雨最大时涟漪让坡度多出多少方差，单个方向。
const PELTED = 0.0035;
// 涟漪比积水里的深多少：水更深，溅得更开。
const PELT = 4.5;

// 这里淋着多大的雨，0..1。只有露天的水面才有。
fn rain_on(i: Water) -> f32 {
    if i.wet != 1u || !on(FX_RAIN) { return 0.; }
    return smoothstep(0.5, 0.9, g.shadow.w) * smoothstep(0.93, 0.99, i.light.x);
}

// `at` 是水面上的点，相对相机；`width` 是取样代表的宽度（格）。
fn pelted(s: Slope, at: vec2<f32>, away: f32, width: f32, rain: f32) -> Slope {
    // 一圈波纹约十分之一格宽，像素比它宽就只留统计上的起伏。
    let clear = (1. - smoothstep(0.03, 0.09, width)) * (1. - smoothstep(12., 30., away));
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

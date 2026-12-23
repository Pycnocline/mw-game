// 最高档近处的太阳影子。离投影的东西越远越虚，虚化的宽度沿边缘连续变化。
// 取样图案每个像素、每一帧各转一个角度，由时域抗锯齿抹匀；没有时域累积时每帧相同。

// 离投影的东西每远一格，边缘宽出这么多格。
const SUN_SPREAD = 0.035;
// 边缘最窄和最宽多少个纹素。窄于两个纹素，斜边上就看得出阴影图的格子。
const SUN_NARROW = 2.;
const SUN_WIDE = 6.;
const SUN_SEARCH = 12;
const SUN_TAPS = 16;

// 正在着色的像素。不设也能用，只是整个画面用同一个角度。
var<private> sun_pixel: vec2<f32>;

fn sun_turn() -> f32 {
    if g.origin.w == 0 { return 0.; }
    let p = sun_pixel + 5.588238 * f32(g.origin.w);
    return 6.2831853 * fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

// 圆盘上均匀铺开的 `count` 个点里的第 `k` 个，整个图案转 `turn`。
fn sun_spot(k: i32, count: i32, turn: f32) -> vec2<f32> {
    let a = f32(k) * 2.399963 + turn;
    return vec2(cos(a), sin(a)) * sqrt((f32(k) + 0.5) / f32(count));
}

fn near_sun(s: vec3<f32>) -> f32 {
    let t = g.shadow.y;
    let turn = sun_turn();
    let size = vec2<f32>(textureDimensions(shadow_map));
    var depth = 0.;
    var found = 0.;
    for (var k = 0; k < SUN_SEARCH; k++) {
        let at = (s.xy + sun_spot(k, SUN_SEARCH, turn) * SUN_WIDE * t) * size;
        let d = textureLoad(shadow_map, vec2<i32>(clamp(at, vec2(0.), size - 1.)), 0);
        if d < s.z {
            depth += d;
            found += 1.;
        }
    }
    // 最宽的范围里都没有东西挡着，就是全亮。
    if found == 0. { return 1.; }
    // 阴影图的深度范围是覆盖半径的四倍，换算成格。
    let gap = (s.z - depth / found) * 4. * g.shadow.z;
    let texel = 2. * g.shadow.z * t;
    let width = clamp(gap * SUN_SPREAD / texel, SUN_NARROW, SUN_WIDE) * t;
    var lit = 0.;
    for (var k = 0; k < SUN_TAPS; k++) {
        lit += textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + sun_spot(k, SUN_TAPS, turn) * width, s.z);
    }
    return lit / f32(SUN_TAPS);
}

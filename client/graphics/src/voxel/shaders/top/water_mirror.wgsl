// 把倒影拼起来：先看平面倒影，剩下的在画面里找，再没有就是天空，各自盖上雾。
//
// 主画面的雾在最后按深度盖上去，只管眼睛到水面这一段；从水面反射出去的那一段在这里算，
// 不然雾天的对岸在水里反而是黑的。雾有多浓、多亮和 air.wgsl 用同一套公式。

// 从水面 `start` 往 `dir` 走 `reach` 远（`OPEN_SKY` 表示一直到天上），远处的 `color` 盖上雾之后的样子。
// `share` 是这部分倒影占几成，`glow` 是 air_glow 的结果，`lit` 是日月照进雾里几成。
fn misted(color: vec3<f32>, share: f32, start: vec3<f32>, dir: vec3<f32>, reach: f32, glow: AirGlow, lit: f32) -> vec3<f32> {
    if share <= 0. { return color; }
    let clear = air_clear(air_way(dir * reach, 1.), start.y);
    return color * clear + (glow.around + glow.beam * lit) * (1. - clear) * share;
}

// 雾被照亮几成。不逐步走，只看半路上的云影；地上的影子按遮掉两成算。
fn mist_lit(start: vec3<f32>, dir: vec3<f32>) -> f32 {
    return 0.8 * max(cloud_gap(start + dir * 40.), 0.14 * day.cloud.w * under_clouds());
}

// 平面倒影里没有的远山，从雾的终点的几成开始算。开了远景时比一条光线能走的还远，等于不找。
const FAR_HILLS = 0.8;

// 沿 `r` 映出来的样子，都已乘过各自占的份额。`sky` 是天空那份，`planar` 是平面倒影那份（离水面 `reach` 远），
// `known` 是平面倒影盖住的份额。
fn mirrored_in(i: Water, to: vec3<f32>, r: vec3<f32>, sky: vec3<f32>, planar: vec4<f32>, known: f32, reach: f32) -> vec3<f32> {
    // 洞里的雾照不到日月，也没有天光。
    let outside = smoothstep(0., 0.3, i.light.x);
    let lit = mist_lit(i.world, r) * outside;
    let open = 1. - planar.a;
    let glow = air_glow(r, outside, open);
    // 洞里看不到天。
    var c = misted(sky * smoothstep(0.05, 0.6, i.light.x), open, i.world, r, OPEN_SKY, glow, lit);
    if open > 0.01 {
        // 平面倒影照不到的方向和里面没有的远山，到画面里找；近处它说没有就是没有。
        // 平面倒影盖满时只信远山，光线到不了那么远就不用找。
        let least = select(0., FAR_HILLS * g.range.y, known > 0.999);
        let echo = screen_echo(to, r, grain(i.clip.xy) * 0.9 + 0.1, least);
        let trust = max(1. - known, smoothstep(FAR_HILLS, 1., echo.away / g.range.y));
        let beyond = max(distance(echo.at, to), 0.1);
        let seen = misted(without_sky(echo.color, to) * open, open, i.world, r, beyond, glow, lit);
        c = mix(c, seen, echo.seen * trust);
    }
    if planar.a > 0. {
        let seen = without_sky(planar.rgb / planar.a, to) * planar.a;
        c += misted(seen, planar.a, i.world, r, reach, glow, lit);
    }
    return c;
}

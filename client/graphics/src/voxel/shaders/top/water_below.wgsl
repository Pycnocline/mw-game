// 从水下往上看水面：正上方透出弯折的天，斜着看全反射，映出水底。结构和常数在 water.wgsl。

// 沿长边最多取几次波形。
const TAPS_BELOW = 6;

// 水里 `at` 处映在水面上有多亮：`color` 是还没算水的样子，照下来和照回水面的光都要穿过水。
// `away` 是它离水面那一点多远。
fn under_seen(i: Water, color: vec3<f32>, at: vec3<f32>, away: f32, width: f32, glow: vec3<f32>) -> vec3<f32> {
    let extinct = extinct_of(i);
    let deep = max(i.world.y - at.y, 0.);
    let lit = exp(-extinct * 0.8 * deep) * caustic_on(at, deep, i.light, width);
    return color * lit * exp(-extinct * away) + glow * filled(i, away);
}

// `at` 是水面坐标，`major` 是一个像素在水面上的长边，`minor` 是短边的宽度。返回还没融进天空的颜色。
fn water_from_below(i: Water, frame: mat3x3<f32>, to: vec3<f32>, at: vec2<f32>, major: vec2<f32>, minor: f32) -> vec3<f32> {
    let far = length(to);
    // 朝眼睛翻过来：y 指向水里。
    let v = (-to / far) * frame * vec3(1., -1., 1.);
    let calm = select(vec4(0.), select(vec4(STILL), chop(liveliness(i.world.y), sea_at(i.world)), i.wet == 1u), on(FX_WATER));
    let flip = vec3(1., -1., 1.);
    let size = vec2<f32>(textureDimensions(behind_depth));
    let len = length(major);
    var level = -1;
    if is_sunk() && on(FX_WATER) && i.wet == 1u { level = on_planar(i.world.y); }
    let taps = select(1, clamp(i32(ceil(len / max(minor, 0.002))), 1, TAPS_BELOW), level >= 0);
    let width = 1.4 * max(minor, len / f32(taps));
    let pixel = far * length(lens.down.xyz) / size.y;
    // 看不到尽头的水。
    let glow = water_glow(i);
    let open = glow * filled(i, 60.);
    let flat_way = to / far * vec3(1., -1., 1.);
    var guess = OPEN_SKY;
    if level >= 0 { guess = planar_reach(level, i.world, flat_way, 0.); }

    var sum = vec3(0.);
    for (var k = 0; k < taps; k++) {
        let s = running(at + major * ((f32(k) + 0.5) / f32(taps) - 0.5), width, calm, select(vec2(0.), i.flow, on(FX_WATER)));
        var n = normalize(vec3(s.at.x, 1., s.at.y));
        // 太斜时波面会背对眼睛，扶正一些。
        n = normalize(n + v * max(0.02 - dot(n, v), 0.));

        // 映出的水底：找不到就是水自己的颜色。
        var mirrored = open;
        var r = reflect(-v, n);
        r.y = max(r.y, 0.002);
        let away = frame * (normalize(r) * flip);
        if level >= 0 {
            let reach = planar_reach(level, i.world, away, guess);
            let seen = planar_seen(level, i.world, away, guess);
            if seen.color.a > 0. {
                let c = without_sky(seen.color.rgb / seen.color.a, to);
                mirrored = mix(open, under_seen(i, c, i.world + away * reach, reach, pixel + 0.05 * reach, glow), seen.color.a);
            }
        } else if on(FX_WATER) {
            // 在画面里找很贵，镜头不在水里时只取一次。
            let echo = screen_echo(to, away, grain(i.clip.xy) * 0.9 + 0.1, 0.);
            if echo.seen > 0. {
                let reach = max(echo.away - far * 0.8, 0.);
                mirrored = mix(open, under_seen(i, without_sky(echo.color, to), i.world + away * reach, reach, pixel, glow), echo.seen);
            }
        }

        let out = refract(-v, n, 1. / INTO_WATER);
        var c = mirrored;
        if dot(out, out) > 0.5 {
            // 出水后偏离直视方向多少，就在画面里挪多少；挪到近处的东西上就作废。
            let d = frame * (out * flip);
            let moved = on_film(i.world + (d - to / far) * min(far, 6.) * 0.5);
            var uv = clamp(vec2(moved.x, -moved.y) / max(moved.w, 0.05) * 0.5 + 0.5, vec2(0.), vec2(0.9999));
            if ahead_of(textureLoad(behind_depth, vec2<i32>(uv * size), 0)) < ahead_of(i.clip.z) { uv = i.clip.xy / size; }
            c = mix(without_sky(behind_at(uv), to), mirrored, fresnel(-dot(out, n)));
        }
        sum += c;
    }
    let c = sum / f32(taps);
    // 镜头在水里时，眼睛到水面这一段由 water_sunk.wgsl 统一算。
    if is_sunk() { return c; }
    let extinct = extinct_of(i);
    return c * exp(-extinct * far) + glow * filled(i, far);
}

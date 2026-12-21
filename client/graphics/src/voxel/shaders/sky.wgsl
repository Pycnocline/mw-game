// 天空颜色：白天是地平线到天顶的渐变，晨昏叠上金、粉、紫三段晚霞。
// 雾也取这里的颜色，远处地形因此直接融进它背后的天空。

fn sky_glow(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0., 1.);
    var c = mix(g.horizon.rgb, g.zenith.rgb, pow(up, 0.5));
    let toward = dot(dir, g.sun.xyz);
    if on(FX_SKY) {
        // 只看水平方向上离太阳多近，决定地平线偏金还是偏粉。
        let side = dot(normalize(dir.xz + vec2(1e-4, 0.)), normalize(g.sun.xz + vec2(1e-4, 0.)));
        let near = pow(side * 0.5 + 0.5, 3.);
        let low = mix(vec3(0.80, 0.52, 0.62), vec3(1.0, 0.66, 0.42), near);
        let mid = mix(vec3(0.56, 0.42, 0.66), vec3(0.80, 0.50, 0.58), near);
        let high = vec3(0.27, 0.27, 0.58);
        let dusk = mix(mix(low, mid, smoothstep(0., 0.28, up)), high, smoothstep(0.12, 0.75, up));
        // 太阳落到地平线下以后，晚霞跟着暗下去。
        let lit = smoothstep(-0.28, 0.06, g.sun.y);
        c = mix(c, dusk * lit, g.zenith.w * 0.88 * lit);
    }
    let s = max(toward, 0.);
    return c + vec3(1., 0.72, 0.42) * (pow(s, 10.) * 0.16 + pow(s, 60.) * 0.12) * g.sun.w;
}

fn sun_disc(dir: vec3<f32>) -> vec3<f32> {
    let s = max(dot(dir, g.sun.xyz), 0.);
    return vec3(1., 0.86, 0.62) * smoothstep(0.9993, 0.9996, s) * 1.5;
}

const CLOUD_BASE = 192.;
const CLOUD_TOP = 197.;
const CLOUD_CELL = 18.;

// 这一格有没有云：四角哈希插值成大块，再加一点单格的毛边。
fn cloud_at(c: vec2<i32>) -> bool {
    let q = vec2<f32>(c) / 3.5;
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    let u = f * f * (3. - 2. * f);
    let n = mix(mix(cell_hash(i), cell_hash(i + vec2(1, 0)), u.x),
                mix(cell_hash(i + vec2(0, 1)), cell_hash(i + vec2(1, 1)), u.x), u.y);
    return n + (cell_hash(c + vec2(911, 357)) - 0.5) * 0.30 > 0.70;
}

// 一层有厚度的方块云。视线穿过云层时逐格走，最多四格，先碰到的面决定明暗。
fn block_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) || abs(dir.y) < 0.03 { return back; }
    let below = at.y < CLOUD_BASE;
    let t_in = (select(CLOUD_TOP, CLOUD_BASE, below) - at.y) / dir.y;
    let t_out = (select(CLOUD_BASE, CLOUD_TOP, below) - at.y) / dir.y;
    if t_in <= 0. { return back; }
    let drift = vec2(g.eye_time.w * 0.9, g.eye_time.w * 0.2);
    let start = (at.xz + drift + dir.xz * t_in) / CLOUD_CELL;
    let ray = dir.xz / CLOUD_CELL;
    var cell = vec2<i32>(floor(start));
    let walk = vec2<i32>(sign(ray));
    let inv = 1. / max(abs(ray), vec2(1e-6));
    var next = select(fract(start), 1. - fract(start), ray > vec2(0.)) * inv;
    // 0.0 底面或顶面，1.0 东西侧面，2.0 南北侧面。
    var side = 0.;
    var hit = false;
    for (var k = 0; k < 4; k++) {
        if cloud_at(cell) { hit = true; break; }
        if min(next.x, next.y) > t_out - t_in { break; }
        if next.x < next.y {
            cell.x += walk.x; next.x += inv.x; side = 1.;
        } else {
            cell.y += walk.y; next.y += inv.y; side = 2.;
        }
    }
    if !hit { return back; }
    let day = mix(vec3(0.86, 0.90, 0.97), vec3(0.97, 0.98, 1.), min(side, 1.));
    let rose = mix(vec3(0.86, 0.56, 0.62), vec3(1., 0.72, 0.62), min(side, 1.));
    let sunlit = smoothstep(-0.2, 0.1, g.sun.y);
    // 阴雨天地平线发灰，云跟着变暗。
    let weather = clamp(dot(g.horizon.rgb, vec3(0.34)) * 1.5, 0.12, 1.);
    var c = mix(day * weather, rose, g.zenith.w * 0.85) * mix(0.16, 1., sunlit);
    // 夜里云比天空略亮，不会成黑块。
    c = max(c, back * 1.25 + vec3(0.010, 0.012, 0.020));
    if side == 0. && !below { c *= 1.05; }
    let far = t_in * length(dir.xz);
    return mix(back, c, 0.82 * (1. - smoothstep(500., 1500., far)));
}

struct Sky { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> }

@vertex fn sky_vs(@builtin(vertex_index) k: u32) -> Sky {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return Sky(vec4(p, 1., 1.), p);
}

@fragment fn sky_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w - g.eye_time.xyz);
    let c = block_clouds(g.eye_time.xyz, dir, sky_glow(dir) + sun_disc(dir) * step(0., dir.y));
    // 不到一级灰度的抖动，消掉缓慢渐变里的色带。
    let grain = fract(52.9829189 * fract(dot(s.clip.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    return encode(c + grain / 255.);
}

// 透过水面看水底：折射、吸收和水自己的颜色。结构和常数在 water.wgsl。

// 一个像素最多分几份看水底。
const LOOKS = 4;

// 体素网格的槽位和格子，布局见 grid.rs；没有网格时绑的是很短的空缓冲。
@group(2) @binding(12) var<storage, read> wet_slots: array<GridSlot>;
@group(2) @binding(13) var<storage, read> wet_cells: array<u32>;
// 光在水里最多往前查这么多格，再远早已吸收完。
const SWUM_FAR = 24;
// 格子的标志，与 grid.rs 的 WATER 和 SPRIG 相同；材质编号为 0 时才算。
const GRID_WATER = 1u << 26u;
const GRID_SPRIG = 1u << 27u;

// 这一格的标志。看得穿的（空气、玻璃、栏杆）给 0。整格实心的给 0xffffffff：那是池底池壁，画面里的
// 深度已经量到了；没加载、还没写进来的也这样给。
fn wet_cell(v: vec3<i32>) -> u32 {
    let chunk = v >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    if any(wet_slots[slot].chunk != chunk) || wet_slots[slot].mask.z != 0u { return ~0u; }
    let l = v & vec3<i32>(15);
    let cell = wet_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
    if (cell & 0xffffu) == 0u { return cell & (GRID_WATER | GRID_SPRIG); }
    return select(~0u, 0u, (cell & GRID_SHAPED) != 0u);
}

// 从水面 `start` 朝 `dir` 看到 `most` 格远的东西，x 是其中几格在水里，y 是它有几成算在水外头。
// 透过水池的侧面能看到池子外头，那一段是空气，不能按水吸收。
fn swum(start: vec3<f32>, dir: vec3<f32>, most: f32) -> vec2<f32> {
    let all = vec2(most, 0.);
    if arrayLength(&wet_slots) < u32(GRID_SPAN.x * GRID_SPAN.y * GRID_SPAN.z) { return all; }
    // 看到的东西跟前就是水，中间也当作都是水：平常的水面只查这一格。
    if wet_cell(vec3<i32>(floor(start + dir * (most - 0.05)))) == GRID_WATER { return all; }
    let turn = 1. / select(dir, vec3(1e-6), abs(dir) < vec3(1e-6));
    var t = 0.02;
    var left = -1.; // 在哪里出的水，穿过玻璃或冰又回到水里就不算
    for (var k = 0; k < SWUM_FAR && t < most; k++) {
        let p = start + dir * t;
        let v = vec3<i32>(floor(p));
        let wet = wet_cell(v);
        if wet == ~0u { break; }
        if wet != 0u { left = -1.; } else if left < 0. { left = t; }
        let out = (vec3<f32>(v) + step(vec3(0.), dir) - p) * turn;
        t += min(out.x, min(out.y, out.z)) + 0.002;
    }
    // 一上来就不是水：会动的格子里的水、刚流到的水，网格里都查不到。
    if left < 0.05 { return all; }
    // 离出水处很近的多半是泡在水里的机器、栏杆，自己占着一格，四周还是水。
    let outside = smoothstep(1.4, 2.8, most - left);
    return vec2(mix(most, left, outside), outside);
}

// `v` 指向眼睛、`n` 是波面法线，都在水面坐标系 `frame` 里；`to` 是眼睛到水面。
// `glow` 是 water_glow 的结果。水底光斑按 `blur` 宽糊开，再加上波面参差 `bumpy` 乘水里的路程。
fn through_water(i: Water, frame: mat3x3<f32>, v: vec3<f32>, to: vec3<f32>, n: vec3<f32>, blur: f32, bumpy: f32, glow: vec3<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(behind_depth));
    let z = ahead_of(i.clip.z);
    // 挪到水面以上的东西上就作废。
    let straight = ahead_of(textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0));
    let through = min((straight - z) / z * length(to), 6.);
    let flat_way = refract(-v, vec3(0., 1., 0.), INTO_WATER);
    let bent_way = refract(-v, n, INTO_WATER);
    let moved = on_film(i.world + frame * (-v + bent_way - flat_way) * through);
    var uv = clamp(vec2(moved.x, -moved.y) / moved.w * 0.5 + 0.5, vec2(0.), vec2(0.9999));
    var bottom = textureLoad(behind_depth, vec2<i32>(uv * size), 0);
    if ahead_of(bottom) < z {
        uv = i.clip.xy / size;
        bottom = textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0);
    }
    let floor_at = from_eye(uv, bottom);
    // 光在水里走得比看上去陡，路程按真正的折射角算。
    let all = distance(floor_at, to);
    let swim = swum(i.world, (floor_at - to) / max(all, 1e-4), all);
    // 照到水底的光也要走一段水；池子外头的东西不是隔着水照亮的，不算。
    let deep = max(dot(to - floor_at, i.facing), 0.) * swim.x / max(all, 1e-4);
    let above = 0.8 * deep * (1. - swim.y);
    let path = min(swim.x, deep / max(-flat_way.y, 0.1) + 0.3);
    var seen = without_sky(behind_at(uv), to);
    // 侧面看进去不知道头顶有多深，不画光斑。
    if on(FX_WATER) && i.wet == 1u && !is_sunk() {
        seen *= caustic_on(g.eye_time.xyz + floor_at, deep, i.light, blur + bumpy * path);
    }
    // 吸收，加上被散射回来的天光和阳光。
    let extinct = extinct_of(i);
    return seen * exp(-extinct * (path + above)) + glow * filled(i, path);
}

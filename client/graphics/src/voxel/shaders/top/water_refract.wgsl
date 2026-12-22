// 透过水面看水底：折射、吸收和水自己的颜色。结构和常数在 water.wgsl。

// 一个像素最多分几份看水底。
const LOOKS = 4;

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
    let moved = g.view_proj * vec4(i.world + frame * (-v + bent_way - flat_way) * through, 1.);
    var uv = clamp(vec2(moved.x, -moved.y) / moved.w * 0.5 + 0.5, vec2(0.), vec2(0.9999));
    var bottom = textureLoad(behind_depth, vec2<i32>(uv * size), 0);
    if ahead_of(bottom) < z {
        uv = i.clip.xy / size;
        bottom = textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0);
    }
    let floor_at = from_eye(uv, bottom);
    // 光在水里走得比看上去陡，路程按真正的折射角算。
    let deep = max(dot(to - floor_at, i.facing), 0.);
    let path = min(distance(floor_at, to), deep / max(-flat_way.y, 0.1) + 0.3);
    var seen = without_sky(behind_at(uv), to);
    // 侧面看进去不知道头顶有多深，不画光斑。
    if on(FX_WATER) && i.wet == 1u && !is_sunk() {
        seen *= caustic_on(g.eye_time.xyz + floor_at, deep, i.light, blur + bumpy * path);
    }
    // 吸收，加上被散射回来的天光和阳光。照到水底的光从水面下来也要走一段。
    let extinct = ABSORB / i.tone + SCATTER;
    return seen * exp(-extinct * (path + 0.8 * deep)) + glow * filled(i, path);
}

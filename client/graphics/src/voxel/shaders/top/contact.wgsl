// 接触处的暗部：在深度图里看四周的东西挡住了多少天，画出来的一切都算，栅栏、台阶、花草、机器也在内。
// 沿两条切线各往两边找最高的遮挡，再按余弦加权积分。只管一格多的范围，更大的由光追和格子的天光管。

const CONTACT_REACH = 1.4; // 最远看多少格
const CONTACT_SLICES = 2;
const CONTACT_STEPS = 4;
const CONTACT_WIDE = 0.12; // 贴着镜头时，最多看画面高度的几成

fn contact(to: vec3<f32>, v: vec3<f32>, n: vec3<f32>, ahead: f32, at: vec2<f32>) -> f32 {
    // 水中倒影用另一台相机再画一遍，不值得算这个。
    if lens.planes.z != 0. { return 1.; }
    let size = vec2<f32>(textureDimensions(depth_map));
    let unit = size.y / length(lens.down.xyz) / ahead; // 一格占多少像素
    let wide = min(CONTACT_REACH * unit, size.y * CONTACT_WIDE);
    if wide < 2. { return 1.; }
    let far = wide / unit;
    let across = normalize(lens.right.xyz);
    let below = normalize(lens.down.xyz);
    let a = fract(52.9829189 * fract(dot(at, vec2(0.06711056, 0.00583715))));
    let turn = fract(a + 0.61803399 * tracing.turn);
    let slide = fract(a * 7. + 0.75487767 * tracing.turn);
    let start = to + n * (0.004 + 0.0015 * ahead);
    var open = 0.;
    for (var i = 0; i < CONTACT_SLICES; i++) {
        let phi = 3.14159265 * (f32(i) + turn) / f32(CONTACT_SLICES);
        let way = vec2(cos(phi), sin(phi));
        let along = across * way.x + below * way.y;
        // 切面里垂直于视线的方向，和法线落在切面上的部分。
        let side = normalize(along - v * dot(along, v));
        let axis = cross(side, v);
        let flat = n - axis * dot(n, axis);
        let part = length(flat);
        let lean = atan2(dot(flat, side), dot(flat, v));
        var edge = vec2(-1.);
        for (var s = 0; s < 2; s++) {
            let sign = f32(s) * 2. - 1.;
            let bare = cos(clamp(lean + sign * 1.5707963, -3.14159265, 3.14159265));
            var best = bare;
            for (var k = 0; k < CONTACT_STEPS; k++) {
                let t = (f32(k) + slide) / f32(CONTACT_STEPS);
                let q = vec2<i32>(at + way * sign * max(wide * t * t, f32(k) + 1.));
                if any(q < vec2(0)) || any(q >= vec2<i32>(size)) { break; }
                let there = from_eye((vec2<f32>(q) + 0.5) / size, textureLoad(depth_map, q, 0)) - start;
                let d = length(there);
                // 越远越不算，前景里离得远的东西不会在背后的墙上投一圈黑边。
                let near = 1. - smoothstep(far * 0.4, far, d);
                best = max(best, mix(bare, dot(there, v) / max(d, 1e-4), near));
            }
            edge[s] = best;
        }
        let low = max(-acos(clamp(edge.x, -1., 1.)), lean - 1.5707963);
        let high = min(acos(clamp(edge.y, -1., 1.)), lean + 1.5707963);
        let bend = sin(lean);
        let base = cos(lean);
        open += part * 0.25 * (2. * base + 2. * (low + high) * bend - cos(2. * low - lean) - cos(2. * high - lean));
    }
    return clamp(open / f32(CONTACT_SLICES), 0.05, 1.);
}

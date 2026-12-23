// 场里的光，粗一倍的格子：太阳和天光穿过烟还剩多少，火照亮四周多少，以及代表火光的几盏灯。
struct Lamps {
    sums: array<atomic<u32>, 32>,
    middle: vec4<f32>,
    // 从场的最小角量起，单位方块；w 强度。
    lamps: array<vec4<f32>, 8>,
}
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var mat: texture_3d<f32>;
@group(0) @binding(2) var clamped: sampler;
@group(0) @binding(3) var light_out: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(4) var coarse_out: texture_storage_3d<r32float, write>;
@group(0) @binding(5) var<storage, read_write> l: Lamps;

fn murk(q: vec3<f32>) -> f32 {
    if any(q < vec3(0.)) || any(q > SIZE) { return 0.; }
    let m = textureSampleLevel(mat, clamped, q / SIZE, 0.);
    return m.y + m.z;
}

// 沿 `way` 走出去，路上的烟有多厚；越远步子越大。
fn depth(q: vec3<f32>, way: vec3<f32>, steps: i32) -> f32 {
    var sum = 0.;
    var t = 1.2;
    var long = 1.;
    for (var i = 0; i < steps; i++) {
        sum += murk(q + way * t) * long;
        long *= 1.17;
        t += long;
    }
    return sum;
}

@compute @workgroup_size(4, 4, 4) fn spread(@builtin(global_invocation_id) id: vec3<u32>) {
    let q = vec3<f32>(id) * 2. + 1.;
    let k = sqrt(s.main.x);
    let sun = exp(-depth(q, s.sun.xyz, 15) * 0.34 * k);
    var sky = exp(-depth(q, vec3(0., 1., 0.), 9) * 0.2 * k) * 0.4;
    for (var i = 0; i < 4; i++) {
        let a = f32(i) * 1.5708 + 0.6;
        sky += exp(-depth(q, vec3(cos(a) * 0.6, 0.8, sin(a) * 0.6), 9) * 0.2 * k) * 0.15;
    }
    // 火光按正态散开，每个方向取四点。
    let far = array<f32, 4>(-8.2, -2.6, 2.6, 8.2);
    let share = array<f32, 4>(0.0459, 0.4541, 0.4541, 0.0459);
    var glow = 0.;
    for (var i = 0; i < 64; i++) {
        let n = vec3(i & 3, (i >> 2u) & 3, i >> 4u);
        let p = q + vec3(far[n.x], far[n.y], far[n.z]);
        glow += heat_light(textureSampleLevel(mat, clamped, p / SIZE, 0.).x) * share[n.x] * share[n.y] * share[n.z];
    }
    textureStore(light_out, vec3<i32>(id), vec4(sun, glow, 0., sky));
    let e = heat_light(textureLoad(mat, vec3<i32>(id) * 2, 0).x);
    if e > 0.01 {
        let up = vec3<u32>(q > l.middle.xyz);
        let o = 4u * (up.x + 2u * up.y + 4u * up.z);
        atomicAdd(&l.sums[o], u32(q.x * e * 64.));
        atomicAdd(&l.sums[o + 1u], u32(q.y * e * 64.));
        atomicAdd(&l.sums[o + 2u], u32(q.z * e * 64.));
        atomicAdd(&l.sums[o + 3u], u32(e * 64.));
    }
}

// 八个角落的火各合成一盏灯，发光按表面积算。
@compute @workgroup_size(1) fn lamps() {
    var all = vec4(0.);
    for (var i = 0u; i < 8u; i++) {
        var one = vec4(0.);
        for (var k = 0u; k < 4u; k++) {
            one[k] = f32(atomicExchange(&l.sums[i * 4u + k], 0u)) / 64.;
        }
        all += one;
        let h = s.main.x;
        let bright = pow(one.w * pow(h * 2., 3.), 2. / 3.);
        l.lamps[i] = select(vec4(0.), vec4(one.xyz / max(one.w, 1e-3) * h, bright), one.w > 0.);
    }
    l.middle = select(vec4(SIZE * 0.5, 0.), all / max(all.w, 1e-3), all.w > 0.);
}

// 每 4 格一块里最浓的，画的时候跳过空的。往外多看一格，因为画的时候取平滑值。
@compute @workgroup_size(4, 4, 4) fn bricks(@builtin(global_invocation_id) id: vec3<u32>) {
    let lo = vec3<i32>(id) * 4 - 1;
    var top = 0.;
    for (var i = 0; i < 216; i++) {
        let c = clamp(lo + vec3(i % 6, i / 6 % 6, i / 36), vec3(0), N - 1);
        let m = textureLoad(mat, c, 0);
        top = max(top, max(m.x, m.y + m.z));
    }
    textureStore(coarse_out, vec3<i32>(id), vec4(top, 0., 0., 0.));
}

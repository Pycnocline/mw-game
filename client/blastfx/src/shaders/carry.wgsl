// 火、烟、尘和气流自己都跟着气流走。先走一遍，再补一遍误差，边缘不糊；最后冷却和消散。
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var wall: texture_3d<f32>;
@group(0) @binding(2) var vel: texture_3d<f32>;
@group(0) @binding(3) var mat: texture_3d<f32>;
@group(0) @binding(4) var clamped: sampler;
@group(0) @binding(5) var first: texture_3d<f32>;
@group(0) @binding(6) var one_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(7) var two_out: texture_storage_3d<rgba16float, write>;

// 取样位置以格子中心为整数。
fn at(q: vec3<f32>) -> vec3<f32> { return (q + 0.5) / SIZE; }

// 这一格的东西一步走多远，单位格子。
fn stride(q: vec3<f32>, c: vec3<i32>) -> vec3<f32> {
    let k = s.main.y / s.main.x;
    let half = q - (textureLoad(vel, c, 0).xyz + s.wind.xyz) * 0.5 * k;
    return (textureSampleLevel(vel, clamped, at(half), 0.).xyz + s.wind.xyz) * k;
}

@compute @workgroup_size(4, 4, 4) fn once(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    var o = vec4(0.);
    if textureLoad(wall, c, 0).r > 0. {
        let q = vec3<f32>(c);
        o = textureSampleLevel(mat, clamped, at(q - stride(q, c)), 0.);
    }
    textureStore(one_out, c, o);
}

@compute @workgroup_size(4, 4, 4) fn again(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    if textureLoad(wall, c, 0).r == 0. {
        textureStore(one_out, c, vec4(0.));
        textureStore(two_out, c, vec4(0.));
        return;
    }
    let q = vec3<f32>(c);
    let go = stride(q, c);
    let from_ = q - go;
    let one = textureLoad(first, c, 0);
    let was = textureLoad(mat, c, 0);
    let push = textureLoad(vel, c, 0).w;
    var m = one;
    if dot(one + was, vec4(1.)) > 1e-4 {
        let back = textureSampleLevel(first, clamped, at(q + go), 0.);
        let k = vec3<i32>(clamp(from_, vec3(0.), SIZE - 2.));
        var lo = vec4(1e9);
        var hi = vec4(0.);
        for (var i = 0; i < 8; i++) {
            let e = textureLoad(mat, k + vec3(i & 1, (i >> 1u) & 1, i >> 2u), 0);
            lo = min(lo, e);
            hi = max(hi, e);
        }
        m = clamp(one + 0.5 * (was - back), lo, hi);
    }
    let dt = s.main.y;
    // 靠边的淡出，免得贴着边界堆一堵墙。
    let rim = vec3<f32>(min(c, N - 1 - c));
    let edge = min(min(rim.x, rim.z), f32(N.y - 1 - c.y));
    m *= exp(-8.6 * dt * (1. - min(edge / 6., 1.)));
    // 还在胀的地方不断冒出新的火。
    let fresh = min(push * dt * 1.5, 1.);
    m.x += max(1.25 - m.x, 0.) * fresh;
    m.y += max(1. - m.y, 0.) * fresh * 0.8;
    m.w += max(1. - m.w, 0.) * fresh;
    let thin = s.rates.w + s.main.w;
    m = vec4(
        m.x * exp(-s.rates.x * dt),
        max(m.y * exp(-thin * dt) - 0.012 * dt, 0.),
        max(m.z * exp(-3. * thin * dt) - 0.05 * dt, 0.),
        m.w * exp(-s.rates.y * dt));
    let v = textureSampleLevel(vel, clamped, at(from_), 0.).xyz;
    let calm = select(push * exp(-dt / s.wind.w), 0., push < 0.05);
    textureStore(one_out, c, m);
    textureStore(two_out, c, vec4(v, calm));
}

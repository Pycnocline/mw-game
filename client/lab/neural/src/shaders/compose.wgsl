// 输出头和合成：对本帧 3×3 样本做每子像素一套滤波，再在历史、滤波结果、通用结果间取凸组合。
// 前面拼上 LAST（末层特征的组数）。
@group(0) @binding(4) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> last: array<vec2<u32>>;
@group(0) @binding(6) var<storage, read> features: array<vec2<u32>>;
@group(0) @binding(7) var history: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var result: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.render) { return; }
    let pixel = id.y * frame.render.x + id.x;
    var head: array<vec4<f32>, 12>;
    for (var o = 0u; o < 12u; o++) { head[o] = weights[o]; }
    var at = 12u;
    for (var g = 0u; g < LAST; g++) {
        let v = unpack(last[pixel * LAST + g]);
        for (var o = 0u; o < 12u; o++) {
            head[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
    }
    var x: array<f32, 36>;
    for (var g = 0u; g < 6u; g++) {
        let v = unpack(features[pixel * 9u + g]);
        x[g * 4u] = v.x;
        x[g * 4u + 1u] = v.y;
        x[g * 4u + 2u] = v.z;
        x[g * 4u + 3u] = v.w;
    }
    let center = vec3(x[0], x[1], x[2]);
    let here = vec2<i32>(id.xy);
    var near: array<vec3<f32>, 9>;
    for (var t = 0u; t < 9u; t++) {
        near[t] = low(here + vec2(i32(t % 3u) - 1, i32(t / 3u) - 1));
    }
    for (var s = 0u; s < 4u; s++) {
        var logits: array<f32, 9>;
        var top = -1e30;
        for (var t = 0u; t < 9u; t++) {
            let k = s * 9u + t;
            logits[t] = head[k / 4u][k % 4u] + prior(s, t);
            top = max(top, logits[t]);
        }
        var current = vec3(0.);
        var total = 0.;
        for (var t = 0u; t < 9u; t++) {
            let w = exp(logits[t] - top);
            current += near[t] * w;
            total += w;
        }
        current /= total;
        // 36 起依次是历史、本帧、通用三组，每组 4 个子像素。首帧没有历史。
        var mixes = vec3(head[9u][s], head[10u][s], head[11u][s]);
        if frame.reset != 0u { mixes.x -= 20.; }
        mixes = exp(mixes - max(mixes.x, max(mixes.y, mixes.z)));
        mixes /= mixes.x + mixes.y + mixes.z;
        var past = center + vec3(x[3u + s], x[7u + s], x[11u + s]) / 4.;
        let out = id.xy * 2u + vec2(s % 2u, s / 2u);
        let other = shown(textureLoad(general, out, 0).rgb);
        let y = past * mixes.x + current * mixes.y + other * mixes.z;
        textureStore(history, out, vec4(y, 1.));
        if all(out < frame.display) {
            let z = min(pow(max(y, vec3(0.)), vec3(2.2)), vec3(0.999));
            let linear = z / (1. - z) / textureLoad(exposure, vec2(0), 0).x;
            textureStore(result, out, vec4(linear, 1.));
        }
    }
}

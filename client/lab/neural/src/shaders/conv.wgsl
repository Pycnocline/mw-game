// 一层卷积。前面拼上 IN0、IN1、OUT（按 4 通道一组）、TAPS、LEAKY 这些常量。
// 特征按 [像素][组] 存，一组 4 个半精度数。第二路输入按最近邻放大后接在第一路后面。
struct Size { at: vec2<u32>, small: vec2<u32> }
@group(0) @binding(0) var<uniform> size: Size;
@group(0) @binding(1) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> first: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read> second: array<vec2<u32>>;
@group(0) @binding(4) var<storage, read_write> result: array<vec2<u32>>;

fn unpack(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= size.at) { return; }
    var acc: array<vec4<f32>, OUT>;
    for (var o = 0u; o < OUT; o++) { acc[o] = weights[o]; }
    var at = OUT;
    for (var t = 0u; t < TAPS; t++) {
        var p = vec2<i32>(id.xy);
        if TAPS == 9u { p += vec2<i32>(i32(t % 3u) - 1, i32(t / 3u) - 1); }
        // 边界外按零算。
        if any(p < vec2(0)) || any(p >= vec2<i32>(size.at)) {
            at += (IN0 + IN1) * OUT * 4u;
            continue;
        }
        let q = vec2<u32>(p);
        for (var g = 0u; g < IN0 + IN1; g++) {
            var v: vec4<f32>;
            if g < IN0 {
                v = unpack(first[(q.y * size.at.x + q.x) * IN0 + g]);
            } else {
                let s = q * size.small / size.at;
                v = unpack(second[(s.y * size.small.x + s.x) * IN1 + g - IN0]);
            }
            for (var o = 0u; o < OUT; o++) {
                acc[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
                at += 4u;
            }
        }
    }
    let base = (id.y * size.at.x + id.x) * OUT;
    for (var o = 0u; o < OUT; o++) {
        let x = max(acc[o], acc[o] * LEAKY);
        result[base + o] = vec2<u32>(pack2x16float(x.xy), pack2x16float(x.zw));
    }
}

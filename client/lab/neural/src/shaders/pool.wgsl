// 2×2 平均缩小，奇数边舍去最后一行一列。前面拼上 GROUPS。
struct Size { at: vec2<u32>, small: vec2<u32> }
@group(0) @binding(0) var<uniform> size: Size;
@group(0) @binding(1) var<storage, read> source: array<vec2<u32>>;
@group(0) @binding(2) var<storage, read_write> result: array<vec2<u32>>;

fn unpack(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= size.small) { return; }
    let row = size.at.x * GROUPS;
    let origin = (id.y * 2u * size.at.x + id.x * 2u) * GROUPS;
    let to = (id.y * size.small.x + id.x) * GROUPS;
    for (var g = 0u; g < GROUPS; g++) {
        let sum = unpack(source[origin + g]) + unpack(source[origin + GROUPS + g])
            + unpack(source[origin + row + g]) + unpack(source[origin + row + GROUPS + g]);
        let v = sum * 0.25;
        result[to + g] = vec2<u32>(pack2x16float(v.xy), pack2x16float(v.zw));
    }
}

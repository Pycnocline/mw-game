// 四路候选色紧密排列，后三组分别是运动与反应值、两组采样统计。
struct Input {
    p: vec4f, q: vec4f, r: vec4f,
    m0: vec4f, m1: vec4f, m2: vec4f,
}
@group(0) @binding(2) var<storage, read> levels: array<f32>;

fn slot(i: u32) -> u32 {
    return (globals.state.w + 12u - i) % 12u;
}

fn ratio() -> f32 {
    return levels[slot(0u)] / max(0.001, levels[slot(1u)]);
}

fn packed4(x: vec4f) -> vec2u {
    return vec2u(pack2x16float(x.xy), pack2x16float(x.zw));
}

fn unpack4(x: vec2u) -> vec4f {
    return vec4f(unpack2x16float(x.x), unpack2x16float(x.y));
}

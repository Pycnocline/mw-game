// 其余各层：上一层每 2×2 格取最远值。
@compute @workgroup_size(8, 8)
fn down(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(id.xy >= level.size)) {
        return;
    }
    let edge = level.source_size - 1u;
    var far = 0.0;
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let p = min(id.xy * 2u + vec2<u32>(x, y), edge);
            far = max(far, pyramid[level.source + p.y * level.source_size.x + p.x]);
        }
    }
    pyramid[level.offset + id.y * level.size.x + id.x] = far;
}

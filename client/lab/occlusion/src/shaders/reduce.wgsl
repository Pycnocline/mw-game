// 第 0 层：场景深度每 2×2 像素取最远值。奇数边的最后一格重复读边上的像素。
@compute @workgroup_size(8, 8)
fn reduce(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(id.xy >= level.size)) {
        return;
    }
    let edge = vec2<i32>(level.source_size) - 1;
    let p = vec2<i32>(id.xy) * 2;
    var far = 0.0;
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            far = max(far, source(min(p + vec2<i32>(x, y), edge)));
        }
    }
    pyramid[level.offset + id.y * level.size.x + id.x] = far;
}

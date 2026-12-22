// 火苗面片在世界里的取色和节拍，形状见 flame_shape.wgsl；贴图只给一个底色（营火换颜色就换贴图）。
// 顶点标志 FLAME（32|发光）标出火苗；uv 的整数部分是这团火在方块里的序号。
// 各档共用，只依赖 g.eye_time、图块数组和取样器。

fn is_flame(flags: u32) -> bool {
    return (flags & 38u) == 36u;
}

// 贴图最小一级就是整张的平均色。
fn flame_tone(tile: u32) -> vec3<f32> {
    if tile >= PAGE { return textureSampleLevel(tiles_more, tile_sampler, vec2(0.5), tile - PAGE, 16.).rgb; }
    return textureSampleLevel(tiles, tile_sampler, vec2(0.5), tile, 16.).rgb;
}

// 返回值同 flame_shape。`at` 是这一点的世界坐标。
fn flame_color(uv: vec2<f32>, tile: u32, at: vec3<f32>) -> vec4<f32> {
    let order = floor(uv.x);
    // 每一格方块、每一团火各走各的节拍。时间按周期取小，挂机很久也不发颤。
    let block = floor(at.xz + 0.001 * sign(at.xz));
    let seed = flame_hash(block + order * 17.3) * 40. + order * 7.1;
    return flame_shape(uv, flame_tone(tile), seed, g.eye_time.w % 3600. + seed);
}

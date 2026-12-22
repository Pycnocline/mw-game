
// 数每个像素着色了几遍，接在着色器包后面编译，VARYING 换成那一档顶点交给片元的结构。
// 镂空的地方没有画上去，但着色器已经跑过，所以分两遍数：先数画上去的并写深度，
// 再用 holes 数最前面那层之前被镂空掉的。
override holes: bool = false;

@fragment fn count_fs(i: VARYING) -> @location(0) vec4<f32> {
    let a = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w).a;
    if (a < 0.5) != holes { discard; }
    return vec4(1.);
}

@fragment fn count_clear_fs() -> @location(0) vec4<f32> { return vec4(1.); }

// 最高档第一步：不透明方块只写几何和材质，不打光。每个像素最后只留最前面的一层，
// 所以后面的打光每像素只算一次。
struct Solid {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) normal: vec3<f32>,
    @location(3) light: vec3<f32>,   // 天光、方块光、遮蔽
    @location(4) @interpolate(flat) flags: u32,
}

// 四张薄贴图，格式见 voxel/deferred.rs。
struct Layers {
    @location(0) albedo: vec4<f32>,  // 显示空间的颜色；a 留空
    @location(1) shape: vec4<f32>,   // xy 折成正方形的法线，z 遮蔽；a 留空
    @location(2) light: vec4<f32>,   // 天光、方块光、发光、透光
    @location(3) material: vec4<f32>,// 光滑度、金属、其余留空
}

// 顶点要插值的部分，不透明和半透明共用。
fn surface_of(i: In, world: vec3<f32>, normal: vec3<f32>) -> Solid {
    let flags = i.a.w >> 2u;
    var o: Solid;
    o.clip = g.view_proj * vec4(world, 1.);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    o.normal = normal;
    let block = select(f32(i.l.z) / 255., 1., (flags & EMISSIVE) != 0u);
    o.light = vec3(f32(i.l.w) / 255., block, AO[i.a.w & 3u]);
    o.flags = flags;
    return o;
}

@vertex fn solid_vs(i: In, @builtin(instance_index) inst: u32) -> Solid {
    return surface_of(i, placed(i, inst), normal_of(i.a.x));
}

@vertex fn part_solid_vs(i: In, m: Part) -> Solid {
    return surface_of(part_lit(i, m), part_place(m, i.pos), part_normal(m, normal_of(i.a.x)));
}

// 单位向量和正方形上一点互换：先投到八面体，再把下半边翻到四角。
fn fold(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let q = select((1. - abs(p.yx)) * select(vec2(-1.), vec2(1.), p >= vec2(0.)), p, n.z >= 0.);
    return q * 0.5 + 0.5;
}

fn unfold(q: vec2<f32>) -> vec3<f32> {
    let p = q * 2. - 1.;
    var n = vec3(p, 1. - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.);
    n.x += select(t, -t, n.x >= 0.);
    n.y += select(t, -t, n.y >= 0.);
    return normalize(n);
}

@fragment fn solid_fs(i: Solid) -> Layers {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    if tex.a < 0.5 { discard; }
    var o: Layers;
    o.albedo = vec4(tex.rgb, 0.);
    o.shape = vec4(fold(i.normal), i.light.z, 0.);
    let glows = select(0., 1., (i.flags & EMISSIVE) != 0u);
    let thin = select(0., 1., (i.flags & SWAY) != 0u);
    o.light = vec4(i.light.xy, glows, thin);
    o.material = vec4(0.);
    return o;
}

// 草、花和叶簇的影子：别的方块已经画过，这里挪到画面外；按贴图镂空，影子才是草叶的形状。
struct Plant {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
}

@vertex fn plant_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> Plant {
    let flags = i.a.w >> 2u;
    var o: Plant;
    o.clip = select(vec4(2., 2., 2., 1.), g.light_vp * vec4(i.pos + origins[inst].xyz, 1.), (flags & CARD) == CARD);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@fragment fn plant_shadow_fs(i: Plant) {
    if textureSampleLevel(tiles, tile_sampler, i.uv, i.tile, 0.).a < 0.5 { discard; }
}

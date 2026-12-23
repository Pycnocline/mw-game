// 玻璃的边框：贴着格边的不透明像素，当成实心的画进几何贴图，和墙一样挡住后面、受光、映在水里。
// 透亮的部分见 clear_glass.wgsl。
const FRAME_WIDE = 0.0625; // 一格的十六分之一，16 像素的贴图正好一个像素

// 细节图里记着是不是玻璃，见 voxel/surface.rs 的 thin_and_level。
fn is_glass(tile: u32) -> bool {
    return (u32(detail_load(vec2(0), tile, 0).z * 255. + 0.5) & 15u) == 15u;
}

fn on_rim(uv: vec2<f32>) -> bool {
    let f = fract(uv);
    return min(min(f.x, 1. - f.x), min(f.y, 1. - f.y)) < FRAME_WIDE;
}

// 总是取最清楚的一级：缩小后边框和透明处混在一起，远处的框会整个消失。
fn glass_texel(uv: vec2<f32>, tile: u32) -> vec4<f32> { return tile_grad(uv, tile, vec2(0.), vec2(0.)); }

// 玻璃板的上下边整张贴图都是边框，看正中间就知道。
fn is_frame(uv: vec2<f32>, tile: u32) -> bool {
    return tile_alpha(uv, tile) > 0.9 && (on_rim(uv) || tile_alpha(vec2(0.5), tile) > 0.9);
}

// `wide`：一个像素在贴图上横竖各盖住多宽（uv 的变化量）。细边比一个像素还窄时按一个像素画，
// 不然远处隔几个像素才碰上一回，细边会断成虚线。再远每格只剩几个像素，就不再加宽。
const FRAME_FAR = 0.15;
// 返回边框在贴图上的位置（xy）和有没有（z）。
fn frame_seen(uv: vec2<f32>, tile: u32, wide: vec2<f32>) -> vec3<f32> {
    if is_frame(uv, tile) { return vec3(uv, 1.); }
    let f = fract(uv);
    let near = min(f, 1. - f);
    let edge = select(vec2(0.99), vec2(0.01), f < vec2(0.5));
    let reach = min(wide, vec2(FRAME_FAR));
    let across = vec2(edge.x, f.y);
    if near.x < reach.x && is_frame(across, tile) { return vec3(across, 1.); }
    let along = vec2(f.x, edge.y);
    return vec3(along, f32(near.y < reach.y && is_frame(along, tile)));
}
fn uv_step(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> { return sqrt(x * x + y * y); }

fn frame_layers(i: Solid) -> Layers {
    let wide = uv_step(dpdx(i.uv), dpdy(i.uv));
    let spot = frame_seen(i.uv, i.tile, wide);
    if !is_glass(i.tile) || spot.z == 0. { discard; }
    var o: Layers;
    o.albedo = vec4(glass_texel(spot.xy, i.tile).rgb, f32(i.face) / 255.);
    o.shape = vec4(fold(i.normal), i.light.z, 1.);
    o.light = vec4(i.light.xy, 0., 0.);
    o.material = vec4(0.6, 0., 0., 0.);
    return o;
}
@fragment fn frame_fs(i: Solid) -> Layers { return frame_layers(i); }

// 边框的影子，透亮的部分不挡太阳。这里读不到细节图，只看贴图：冰的贴图没有不透明的边，不会投影。
fn sheet_from_sun(i: In, inst: u32) -> Plant {
    let flags = i.a.w >> 2u;
    var o: Plant;
    o.clip = select(g.light_vp * vec4(settled(i.pos + origins[inst].xyz), 1.), vec4(2., 2., 2., 1.), (flags & LIQUID) != 0u);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}
@vertex fn frame_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> Plant { return sheet_from_sun(i, inst); }

@fragment fn frame_shadow_fs(i: Plant) {
    if !is_frame(i.uv, i.tile) { discard; }
}

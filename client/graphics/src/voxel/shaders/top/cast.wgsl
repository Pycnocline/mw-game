// 近处的影子分两遍画，不属于这一遍的方块挪到画面外：先是实心的，再是草、花、树叶，
// 后一遍按贴图镂空，影子才是草叶的形状。
struct Plant {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
}

@vertex fn firm_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    if ((i.a.w >> 2u) & SWAY) != 0u { return vec4(2., 2., 2., 1.); }
    return seen_by_sun(i, inst, g.light_vp);
}

@vertex fn plant_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> Plant {
    let flags = i.a.w >> 2u;
    var o: Plant;
    let grown = (flags & SWAY) != 0u && !is_flame(flags);
    o.clip = select(vec4(2., 2., 2., 1.), g.light_vp * vec4(settled(i.pos + origins[inst].xyz), 1.), grown);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@fragment fn plant_shadow_fs(i: Plant) {
    if tile_alpha(i.uv, i.tile) < 0.5 { discard; }
}

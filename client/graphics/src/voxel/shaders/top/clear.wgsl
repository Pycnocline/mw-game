// 最高档的半透明方块：玻璃、冰和水。画在天空之后，按透明度叠上去，写线性亮度。
struct Clear {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) normal: vec3<f32>,
    @location(3) light: vec3<f32>, // 天光、方块光、遮蔽
    @location(4) @interpolate(flat) flags: u32,
    @location(5) world: vec3<f32>,
}

@vertex fn clear_vs(i: In, @builtin(instance_index) inst: u32) -> Clear {
    let world = placed(i, inst);
    let s = surface_of(i, world);
    return Clear(s.clip, s.uv, s.tile, s.normal, s.light, s.flags, world);
}

@fragment fn clear_fs(i: Clear) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    let to = i.world - g.eye_time.xyz;
    let tint = WATER_TONE[(i.flags >> 4u) & 3u];
    let glows = (i.flags & EMISSIVE) != 0u;
    let light = received(i.world, i.normal, vec4(i.light.xy, 0., 0.), i.light.z);
    var c = albedo(tex.rgb * tint) * max(light, vec3(select(0., 2.4, glows && on(FX_LAMP))));
    var alpha = tex.a;
    if (i.flags & LIQUID) != 0u && !glows && on(FX_WATER) {
        let seen = water_seen(i.world, to, c, alpha, i.light.x);
        c = seen.rgb;
        alpha = seen.a;
    }
    let far = smoothstep(g.range.x, g.range.y, length(to));
    return vec4(through_air(c, to), alpha * (1. - far * 0.6));
}

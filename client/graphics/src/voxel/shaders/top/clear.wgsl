// 半透明方块最简单的画法：按透明度叠上去，写线性亮度。最高档平时用 clear_thick.wgsl 里的。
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
    let s = surface_of(i, world, face_normal(i, inst));
    return Clear(s.clip, s.uv, s.tile, s.normal, s.light, s.flags, world);
}

fn clear_block(i: Clear) -> vec4<f32> {
    let tex = tile_color(i.uv, i.tile);
    let to = i.world - g.eye_time.xyz;
    let glows = (i.flags & EMISSIVE) != 0u;
    let light = received(i.world, i.normal, vec4(i.light.xy, 0., 0.), i.light.z);
    let c = albedo(tex.rgb) * max(light, vec3(select(0., 2.4, glows && on(FX_LAMP))));
    // 大环比地形融得晚，见 `RingBend::CLEAR`。
    let hazy = to / max(space.ring.z, 1.);
    let far = smoothstep(g.range.x, g.range.y, length(hazy));
    return vec4(into_sky(c, hazy), tex.a * (1. - far * 0.6));
}

@fragment fn clear_fs(i: Clear) -> @location(0) vec4<f32> { return clear_block(i); }

// 低档：阴影只采一次，云用方块云，没有光柱。

fn sunlit(s: vec3<f32>) -> f32 {
    if g.shadow.x < 0.5 { return 1.; }
    return mix(textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, s.z), 1., shadow_edge(s));
}

fn cloud_layer(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    return block_clouds(at, dir, back);
}

fn mirrored_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    return block_clouds(at, dir, back);
}

fn shafts(world: vec3<f32>, frag: vec2<f32>) -> f32 {
    return 0.;
}

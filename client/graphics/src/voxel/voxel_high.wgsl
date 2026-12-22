// High tier: the shared sky and surface lighting (see `shaders/`), with filtered
// shadow edges and volumetric clouds (shaders/clouds.wgsl). Only what differs lives here. Light shafts are a
// separate half-resolution pass, see ../shafts.wgsl.

fn sunlit(s: vec3<f32>) -> f32 {
    if g.shadow.x < 0.5 { return 1.; }
    // Four comparisons between texel centres. Each is filtered over 2x2 texels, so
    // together they soften the edge over about three texels.
    let t = g.shadow.y * 0.75;
    let v = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(-t, -t), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(t, -t), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(-t, t), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(t, t), s.z);
    return mix(v / 4., 1., shadow_edge(s));
}

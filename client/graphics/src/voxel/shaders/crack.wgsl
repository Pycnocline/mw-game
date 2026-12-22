// 方块破坏裂纹叠加层：10 层像素风贴图数组，最近邻采样，随场景光照与雾效衰减。
// 前面拼接 frame.wgsl。
@group(0) @binding(1) var cracks: texture_2d_array<f32>;
@group(0) @binding(2) var crack_sampler: sampler;

struct CrackIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) light: vec2<f32>,
    @location(3) stage: u32,
}

struct CrackOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) light: vec2<f32>,
    @location(3) @interpolate(flat) stage: u32,
}

@vertex
fn crack_vs(i: CrackIn) -> CrackOut {
    return CrackOut(on_film(i.pos), i.uv, i.pos, i.light, i.stage);
}

@fragment
fn crack_fs(i: CrackOut) -> @location(0) vec4<f32> {
    let tex = textureSampleLevel(cracks, crack_sampler, i.uv, i.stage, 0.0);
    if tex.a < 0.01 { discard; }
    let block = max(i.light.x, held_level(i.world));
    let lit = mix(0.08, 1.0, max(i.light.y * g.sun.w, block));
    let dist = distance(i.world, g.eye_time.xyz);
    let fog_f = smoothstep(g.range.x, g.range.y, dist);
    let rgb = mix(tex.rgb * lit, g.fog.rgb, fog_f);
    return vec4(encode(rgb).rgb, tex.a);
}

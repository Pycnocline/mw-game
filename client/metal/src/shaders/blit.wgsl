// 原生 Metal 全屏解析着色器：将场景/超分结果写入显示或离屏目标。
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;

struct BlitVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_blit(@builtin(vertex_index) idx: u32) -> BlitVarying {
    let px = f32((idx << 1u) & 2u);
    let py = f32(idx & 2u);
    let ndc = vec2<f32>(px * 2.0 - 1.0, 1.0 - py * 2.0);
    return BlitVarying(vec4<f32>(ndc, 0.0, 1.0), vec2<f32>(px, py));
}

@fragment
fn fs_blit(in: BlitVarying) -> @location(0) vec4<f32> {
    let c = clamp(textureSampleLevel(src_tex, src_samp, in.uv, 0.0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(c, 1.0);
}

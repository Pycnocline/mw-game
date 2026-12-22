// 把上一级底图缩小一半，四次取样各平均四个像素，一级级缩下去就是越来越宽的平滑模糊。
@group(0) @binding(0) var finer: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

@vertex fn soften_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 0., 1.);
}

@fragment fn soften_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = 1. / vec2<f32>(textureDimensions(finer));
    let uv = at.xy * 2. * texel;
    var sum = vec3(0.);
    for (var k = 0; k < 4; k++) {
        let side = vec2(f32(k & 1), f32(k >> 1)) * 2. - 1.;
        sum += textureSampleLevel(finer, smooth_sampler, uv + side * texel, 0.).rgb;
    }
    return vec4(sum * 0.25, 1.);
}

// 把场景贴图双线性放大到窗口。覆盖常量决定是否把显示空间颜色换算成线性再写。
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
override to_linear: bool = false;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let c = clamp(textureSampleLevel(image, smooth_sampler, i.uv, 0.).rgb, vec3(0.), vec3(1.));
    if to_linear { return vec4(pow(c, vec3(2.2)), 1.); }
    return vec4(c, 1.);
}

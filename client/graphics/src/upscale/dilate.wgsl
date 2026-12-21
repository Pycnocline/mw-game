// 每个像素改用周围 3×3 里离镜头最近那一点的运动，前景边缘才会跟着前景走。
@group(0) @binding(0) var motion: texture_2d<f32>;
@group(0) @binding(1) var depths: texture_depth_2d;

@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 0., 1.);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec2<f32> {
    let edge = vec2<i32>(textureDimensions(depths)) - 1;
    let here = vec2<i32>(at.xy);
    var best = here;
    var near = textureLoad(depths, here, 0);
    for (var k = 0; k < 9; k++) {
        let p = clamp(here + vec2(k % 3, k / 3) - 1, vec2(0), edge);
        let d = textureLoad(depths, p, 0);
        if d < near { near = d; best = p; }
    }
    return textureLoad(motion, best, 0).xy;
}

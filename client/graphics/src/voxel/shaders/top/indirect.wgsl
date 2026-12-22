// 间接受光：附加通道算好的半分辨率贴图按深度放大。没有通道时绑的是全零贴图。
// rgb 是弹过一次以上的光（正午太阳下的白色方块为 1，不含本表面颜色），
// a 是那个点沿视线方向的格数，和 `ahead_of` 同一个量；0 表示没有表面。
@group(1) @binding(5) var indirect_map: texture_2d<f32>;

// 超过这么远不算间接光，末尾四分之一渐隐。
const INDIRECT_REACH = 48.0;

fn indirect_light(pixel: vec2<f32>, ahead: f32) -> vec3<f32> {
    let q = (pixel - 0.5) * 0.5;
    let base = vec2<i32>(floor(q));
    let f = q - floor(q);
    let edge = vec2<i32>(textureDimensions(indirect_map)) - 1;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1);
        let h = textureLoad(indirect_map, clamp(base + o, vec2<i32>(0), edge), 0);
        if (h.a <= 0.0) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec2<i32>(1));
        let near = 1.0 / (0.02 + abs(h.a - ahead) / max(ahead, 1.0) * 40.0);
        sum += vec4<f32>(h.rgb, 1.0) * ((w.x * w.y + 1e-3) * near);
    }
    let fade = 1.0 - smoothstep(INDIRECT_REACH * 0.75, INDIRECT_REACH, ahead);
    return sum.rgb / max(sum.a, 1e-4) * fade;
}

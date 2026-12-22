// 把画好的手（预乘透明度，显示颜色）叠到成品画面上。
@group(0) @binding(0) var layer: texture_2d<f32>;

override to_linear: bool = false;

@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 0., 1.);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(layer, vec2<i32>(at.xy), 0);
    if c.a <= 0. { discard; }
    // 目标自己做 sRGB 编码时先换回线性；边缘半透明的像素先除掉透明度再换。
    if to_linear { return vec4(pow(c.rgb / c.a, vec3(2.2)) * c.a, c.a); }
    return c;
}

// 最高档的火苗。形状和颜色见 ../flame.wgsl。
// 火苗只发光：不受光、不反光、不积水。越热越亮，光晕由后处理取。
fn flame_layers(i: Solid) -> Layers {
    let f = flame_color(i.uv, i.tile, i.at + g.eye_time.xyz);
    if f.a <= 0. { discard; }
    var o: Layers;
    o.albedo = vec4(f.rgb, 2. / 255.);
    o.shape = vec4(fold(vec3(0., 1., 0.)), 1., 1.);
    o.light = vec4(i.light.x, 0.2, sqrt(PLAIN_GLOW * mix(0.1, 0.55, f.a) / 64.), 0.);
    o.material = vec4(1., 0., 0., 0.);
    return o;
}

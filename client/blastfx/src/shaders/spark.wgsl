struct SparkOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
    @location(1) @interpolate(flat) n: vec3<f32>,
}
@vertex fn spark_vs(@builtin(vertex_index) v: u32, @location(0) at: vec4<f32>, @location(1) color: vec4<f32>) -> SparkOut {
    let side = v / 6u;
    let k = array<vec2<f32>, 6>(vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., -1.), vec2(1., 1.), vec2(-1., 1.))[v % 6u];
    let s = select(-1., 1., (side & 1u) == 1u);
    var p = vec3(k, s);
    var n = vec3(0., 0., s);
    if side / 2u == 1u { p = vec3(s, k); n = vec3(s, 0., 0.); }
    if side / 2u == 2u { p = vec3(k.x, s, k.y); n = vec3(0., s, 0.); }
    return SparkOut(u.eye_proj * vec4(at.xyz + p * at.w - u.eye.xyz, 1.), color, n);
}
@fragment fn spark_fs(i: SparkOut) -> Layers {
    var o: Layers;
    o.albedo = vec4(i.color.rgb, 1.);
    o.shape = vec4(fold(i.n), 1., 1.);
    o.light = vec4(1., 0., sqrt(min(i.color.a, 60.) / 64.), 0.);
    o.material = vec4(1., 0., MARK, 0.);
    o.depth = i.clip.z;
    return o;
}

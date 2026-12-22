// 最高档的水面。`c` 是照亮后的水色，返回线性亮度和不透明度，不含空气。
fn water_seen(w: vec3<f32>, to: vec3<f32>, c: vec3<f32>, alpha: f32, sky: f32) -> vec4<f32> {
    let t = g.eye_time.w;
    let calm = 0.016 / (1. + length(to) * 0.03);
    let n = normalize(vec3(
        (sin(w.x * 1.7 + w.z * 0.6 + t) + sin(w.x * 0.6 - w.z * 1.1 + t * 0.7)) * calm, 1.,
        (cos(w.z * 1.3 - w.x * 0.4 + t * 1.2) + sin(w.z * 0.7 + w.x * 0.9 - t * 0.8)) * calm));
    let v = normalize(to);
    var r = reflect(v, n);
    r.y = abs(r.y);
    let graze = pow(1. - abs(dot(v, n)), 5.);
    // 洞里的水看不到天，反光按天光减掉。
    let mirror = (0.02 + 0.98 * graze) * sky * sky;
    var seen = reflected_clouds(w, r, sky_toward(r));
    let glint = pow(max(dot(r, g.sun.xyz), 0.), 900.) * sunlit(shadow_place(w, vec3(0., 1., 0.)), w) * cloud_shade(w);
    seen += day.main_light.rgb * glint * 24.;
    return vec4(mix(c * 0.55, seen, mirror), mix(max(alpha, 0.72), 1., mirror));
}

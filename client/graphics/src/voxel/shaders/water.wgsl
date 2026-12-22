// 水面：波纹、按视角的反光、天空与云的倒影、太阳碎光。只依赖 frame、sky、surface 和各档的云。
// `c` 是水自身照亮后的显示颜色，`to` 从相机指向这一点。返回不含雾的颜色和不透明度。
fn water(i: Out, c: vec3<f32>, alpha: f32, to: vec3<f32>) -> vec4<f32> {
    let w = i.world;
    let t = g.eye_time.w;
    // 波纹随距离收小，远处水面像镜子，也不会闪。
    let calm = 0.016 / (1. + length(to) * 0.03);
    // 每个方向 4096 格里都是整数个周期，换渲染原点时波纹不跳。
    let q = w.xz * (6.2831853 / 4096.);
    let n = normalize(vec3(
        (sin(q.x * 1108. + q.y * 391. + t) + sin(q.x * 391. - q.y * 717. + t * 0.7)) * calm, 1.,
        (cos(q.y * 847. - q.x * 261. + t * 1.2) + sin(q.y * 456. + q.x * 587. - t * 0.8)) * calm));
    let v = normalize(to);
    var r = reflect(v, n);
    r.y = abs(r.y);
    let facing = abs(dot(v, n));
    // 洞里的水看不到天，反光按天光减掉。
    let graze = (1. - facing) * (1. - facing);
    let mirror = (0.04 + 0.96 * graze * graze) * i.sky * i.sky;
    let glint = pow(max(dot(r, g.sun.xyz), 0.), 350.) * sunlit(i.shadow, i.world) * smoothstep(0.02, 0.1, g.sun.y) * sun_through();
    var mirrored = sky_glow(r);
    // 俯看时反光很弱，云的倒影看不出来，省掉。
    if mirror > 0.06 { mirrored = mirrored_clouds(w, r, mirrored); }
    mirrored += vec3(1., 0.85, 0.6) * glint;
    return vec4(mix(c * vec3(0.62, 0.80, 0.92), mirrored, mirror), mix(max(alpha, 0.72), 1., mirror));
}

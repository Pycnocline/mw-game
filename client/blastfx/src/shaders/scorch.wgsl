struct Burnt { @location(0) dark: vec4<f32>, @location(1) ember: vec4<f32> }

// 炸过的地面按贴图的像素熏黑，近处还有没灭的火星；引信从炸药顶上一排排往下烧。
@fragment fn scorch_fs(@builtin(position) at: vec4<f32>) -> Burnt {
    let depth = textureLoad(depth_map, vec2<i32>(at.xy), 0);
    if depth >= 1. { discard; }
    let to = from_eye(at.xy, depth);
    let p = u.eye.xyz + to;
    let px = floor(p * 16. - normalize(to) * 0.02);
    let grain = hash3(vec3<i32>(px));
    let lump = textureSampleLevel(noise, smooth_, px / 16. / 9., 0.).r;
    var black = 0.;
    var ember = 0.;
    for (var i = 0u; i < u32(u.counts.x); i++) {
        let b = u.bursts[i];
        let d = distance(p, b.xyz) / b.w;
        let k = 1. - smoothstep(0.45, 1.05, d + (lump - 0.5) * 0.5);
        let age = u.ages[i].x;
        // 过一阵子慢慢褪掉。
        black = max(black, k * (1. - smoothstep(9., 14., age)));
        let live = (1. - smoothstep(1., 6., age)) * (1. - smoothstep(0.35, 0.85, d));
        ember = max(ember, live * step(0.985 - 0.05 * live, grain));
    }
    var dark = mix(vec3(1.), vec3(0.34, 0.31, 0.30), black * (0.55 + 0.45 * step(0.25, grain)));
    var glow = ember * 0.9;
    for (var i = 0u; i < u32(u.counts.y); i++) {
        let f = u.fuses[i];
        let q = p - f.xyz;
        if all(q > vec3(-0.02)) && all(q < vec3(1.02)) {
            let c = floor(clamp(q, vec3(0.), vec3(0.999)) * 16.);
            let line = (1. - f.w) * 17. + (hash3(vec3(i32(c.x + c.z * 3.), 7, 1)) - 0.5) * 3.;
            let over = c.y - line;
            if over > 0. {
                dark = vec3(0.42, 0.34, 0.30);
                glow = select(select(0., 0.35, grain > 0.86), 1.4 - over * 0.35, over < 2.5);
            }
        }
    }
    return Burnt(vec4(dark, 1.), vec4(0., 0., sqrt(glow * 4. / 64.), 0.));
}

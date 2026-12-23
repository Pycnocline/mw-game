// 从地面往灯走，看中间有没有方块挡着。
fn clear_to(p: vec3<f32>, lamp: vec3<f32>) -> f32 {
    var open = 1.;
    for (var k = 1; k < 10; k++) {
        let q = (mix(p, lamp, f32(k) / 10.) - u.origin.xyz) / u.origin.w / CELLS;
        if all(q > vec3(0.)) && all(q < vec3(1.)) {
            open = min(open, step(1e-4, textureLoad(wall, vec3<i32>(q * CELLS), 0).r));
        }
    }
    return open;
}

@fragment fn ground_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let depth = textureLoad(depth_map, px, 0);
    let mat = textureLoad(material_map, px, 0);
    if depth >= 1. || u.counts.z == 0. || (abs(mat.z - MARK) < 0.002 && mat.x > 0.99) { discard; }
    let p = u.eye.xyz + from_eye(at.xy, depth);
    let n = unfold(textureLoad(shape_map, px, 0).xy);
    let base = pow(textureLoad(albedo_map, px, 0).rgb, vec3(2.2));
    let q = (p + n * u.origin.w - u.origin.xyz) / u.origin.w / CELLS;
    // 场外的地面顺着太阳方向走进场里再取。
    var through = 1.;
    if all(q > vec3(0.)) && all(q < vec3(1.)) {
        let edge = min(min(min(q.x, 1. - q.x), min(q.z, 1. - q.z)) * 12., 1.);
        through = mix(1., textureSampleLevel(glow, clamped, q, 0.).x, edge);
    }
    let shade = mix(1., through, u.sun.w * max(dot(n, u.sun.xyz), 0.) / max(u.sun.y, 0.3));
    var light = vec3(0.);
    for (var i = 0u; i < 8u; i++) {
        let l = fires.lamps[i];
        if l.w <= 0. { continue; }
        let lamp = l.xyz + u.origin.xyz;
        let to = lamp - p;
        let d2 = dot(to, to);
        let face = clamp(dot(n, to / sqrt(d2)) * 0.8 + 0.2, 0., 1.);
        light += vec3(1., 0.50, 0.17) * (l.w * face / (d2 + l.w * 0.5 + 1.)) * clear_to(p + n * 0.6 * u.origin.w, lamp);
    }
    return vec4(base * light * (2.2 + 5. * u.counts.w), clamp(shade, 0., 1.));
}

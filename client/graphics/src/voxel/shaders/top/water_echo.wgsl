// 水面在当前画面里找倒影。绑定和 `ahead_of`、`behind_at` 在 water.wgsl。
// `away` 是碰到的东西沿视线方向有多远，`at` 是它相对相机的位置。
struct Echo { color: vec3<f32>, seen: f32, away: f32, at: vec3<f32> }

fn found(uv: vec2<f32>, away: f32) -> Echo {
    let edge = min(uv, 1. - uv);
    return Echo(behind_at(uv), smoothstep(0., 0.02, edge.x) * smoothstep(0., 0.04, edge.y), away,
        (lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y) * away);
}

// 沿反射方向在画面里找挡住它的东西。`start` 相对相机。比 `least` 近的结果反正不用时，
// 光线在画面里走不到那么远就不找了；都要用就填 0。
fn screen_echo(start: vec3<f32>, dir: vec3<f32>, jitter: f32, least: f32) -> Echo {
    return echo_in(start, dir, jitter, STEPS, least);
}

// `steps` 要写常数：平的冰面映得清楚，步子太粗会漏掉柱子顶这样短的一截，要比水面走得细。
fn echo_in(start: vec3<f32>, dir: vec3<f32>, jitter: f32, steps: i32, least: f32) -> Echo {
    let none = Echo(vec3(0.), 0., 0., vec3(0.));
    let a = g.eye_proj * vec4(start, 1.);
    // 往镜头后面去的射线截在近裁剪面之前。
    var reach = 600.;
    let b_dir = g.eye_proj * vec4(dir, 0.);
    if b_dir.w < 0. { reach = min(reach, (a.w - 0.1) / -b_dir.w); }
    if reach <= 0. { return none; }
    var b = a + b_dir * reach;
    let size = vec2<f32>(textureDimensions(behind_depth));
    let pa = vec2(a.x, -a.y) / a.w * 0.5 + 0.5;
    var pb = vec2(b.x, -b.y) / b.w * 0.5 + 0.5;
    // 截到画面边缘，步子都花在画面里。
    let d = pb - pa;
    let room = select(vec2(0.) - pa, vec2(1.) - pa, d > vec2(0.)) / select(d, vec2(1e-6), abs(d) < vec2(1e-6));
    let cut = clamp(min(room.x, room.y), 0., 1.);
    let ia = 1. / a.w;
    let ib = 1. / b.w;
    // 深度沿途只增或只减，最远不是起点就是尽头。
    if max(a.w, 1. / mix(ia, ib, cut)) < least { return none; }
    var before = 0.;
    var z_before = a.w;
    var hidden = false;
    for (var k = 1; k <= steps + 1; k++) {
        // 起点附近走得细，贴着水面的东西才接得上。
        // 最后一步正好落在尽头，远处的东西都挤在那里。
        let x = min((f32(k) - 1. + jitter) / f32(steps), 1.);
        let t = cut * x * mix(x, 1., 0.35);
        let uv = pa + d * t;
        let z = 1. / mix(ia, ib, t);
        let there = ahead_of(textureLoad(behind_depth, vec2<i32>(uv * size), 0));
        if hidden && z > there {
            // 从近处的东西背后穿出来时已经越过了更远的那个面，也算碰上；仍在背后的不算。
            if z_before < there + 0.25 + 0.03 * z { return found(uv, z); }
        } else if z > there {
            // 二分找到交点，再看是不是真的碰上，而不是从它背后穿过。
            var lo = before;
            var hi = t;
            for (var m = 0; m < 6; m++) {
                let mid = 0.5 * (lo + hi);
                let q = vec2<i32>((pa + d * mid) * size);
                if 1. / mix(ia, ib, mid) > ahead_of(textureLoad(behind_depth, q, 0)) { hi = mid; } else { lo = mid; }
            }
            let hit = pa + d * hi;
            let zh = 1. / mix(ia, ib, hi);
            let gap = zh - ahead_of(textureLoad(behind_depth, vec2<i32>(hit * size), 0));
            if gap < 0.25 + 0.03 * zh {
                return found(hit, zh);
            }
        }
        hidden = z > there;
        before = t;
        z_before = z;
    }
    return none;
}

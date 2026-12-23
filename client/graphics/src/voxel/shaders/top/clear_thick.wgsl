// 冰和玻璃上色的入口。次序见 voxel/clear.rs：水后面的一遍、水前面的一遍，每遍先远后近。
// 透过去的光按颜色各留几成，要用双源混合；带记号的行由 clear/pipelines.rs 按显卡取舍。
struct Seen {
    @location(0) @blend_src(0) add: vec4<f32>,
    @location(0) @blend_src(1) left: vec4<f32>, // 双源
}

// 没有厚度的一片：贴图有多不透明就盖住多少。
fn pane(i: Thick, shown: vec4<f32>, n: vec3<f32>) -> Slab {
    let glows = (i.flags & EMISSIVE) != 0u;
    let light = received(i.near + g.eye_time.xyz, n, vec4(i.light.xy, 0., 0.), i.light.z);
    let c = albedo(shown.rgb) * max(light, vec3(select(0., 2.4, glows && on(FX_LAMP))));
    return Slab(c * shown.a, vec3(1. - shown.a));
}

// 这个像素上的距离。两个面相接的地方偶尔漏一个像素，拿紧邻的补上。
fn marks_at(p: vec2<i32>) -> vec2<f32> {
    // 出了画面读到的是零，当作没有。
    if any(p < vec2(0)) || any(p >= vec2<i32>(textureDimensions(marks))) { return vec2(60000.); }
    var m = textureLoad(marks, p, 0).xy;
    if m.x < 50000. { return m; }
    let last = vec2<i32>(textureDimensions(marks)) - 1;
    for (var k = 0; k < 4; k++) {
        let side = vec2(select(0, k * 2 - 1, k < 2), select(0, k * 2 - 5, k >= 2));
        m.x = min(m.x, textureLoad(marks, clamp(p + side, vec2(0), last), 0).x);
    }
    return m;
}

fn thick_seen(i: Thick, front: bool, before_water: bool, nearest: bool) -> Seen {
    let medium = medium_of(i.tile);
    let glass = medium > 0u && is_glass(i.tile);
    // 玻璃的颜色按厚度算，用不到贴图。取贴图要在丢弃像素之前，否则边上的级别不对。
    var shown = vec4(0.);
    if !glass { shown = tile_color(i.uv, i.tile); }
    let x = dpdx(i.near);
    let y = dpdy(i.near);
    let ahead = ahead_of(i.clip.z);
    let wide = uv_step(dpdx(i.uv), dpdy(i.uv));
    let far_x = dpdx(ahead);
    let far_y = dpdy(ahead);
    let mark = marks_at(vec2<i32>(i.clip.xy));
    let slack = 0.01 + 0.002 * ahead;
    if (mark.g < 50000. && ahead < mark.g - slack) != before_water { discard; }
    if (ahead < mark.r) != nearest { discard; }
    if medium > 0u && !front { discard; }
    // 边框已经当实心的画过了。
    if glass && frame_seen(i.uv, i.tile, wide).z > 0. { discard; }

    var s: Slab;
    if glass {
        s = glass_body(i, media.items[medium].rgb, mark.x, nearest);
    } else if medium > 0u {
        s = ice_body(i, shown, media.items[medium], mark, vec4(x, far_x), vec4(y, far_y));
    } else {
        s = pane(i, shown, i.normal);
    }
    // 不能按颜色留光时，最近的一层把后面读出来自己乘，有色玻璃照样染色；再远的几层只按亮度留。 // 单源
    if nearest { s = Slab(s.add + s.left * textureLoad(behind_color, vec2<i32>(i.clip.xy), 0).rgb, vec3(0.)); } // 单源
    // 加载范围的边缘融进天空；后面的东西自己已经融过了。大环比地形融得晚，见 spaces.rs 的 CLEAR。
    let hazy = i.near / max(space.ring.z, 1.);
    let veil = into_sky(vec3(0.), hazy);
    let kept = 1. - smoothstep(g.range.x, g.range.y, length(hazy));
    let add = s.add * kept + veil * (1. - s.left);
    var o: Seen;
    o.add = vec4(add, 1. - dot(s.left, vec3(0.2126, 0.7152, 0.0722)));
    o.left = vec4(s.left, 1.); // 双源
    return o;
}

@fragment fn thick_beyond_far(i: Thick, @builtin(front_facing) front: bool) -> Seen { return thick_seen(i, front, false, false); }
@fragment fn thick_beyond_near(i: Thick, @builtin(front_facing) front: bool) -> Seen { return thick_seen(i, front, false, true); }
@fragment fn thick_before_far(i: Thick, @builtin(front_facing) front: bool) -> Seen { return thick_seen(i, front, true, false); }
@fragment fn thick_before_near(i: Thick, @builtin(front_facing) front: bool) -> Seen { return thick_seen(i, front, true, true); }

// 冰面的天光和方块光，雾要用；深度由管线一起写。
@fragment fn settle_fs(i: Thick, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let medium = medium_of(i.tile);
    if !front || medium == 0u { discard; }
    // 玻璃透亮的地方看到的是后面，雾和景深也按后面算。边框早已写过深度。
    if is_glass(i.tile) { discard; }
    return vec4(i.light.xy, 0., 0.);
}

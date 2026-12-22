// 没有阴影图的灯：每个像素给最亮的几盏沿体素网格查有没有挡住，其余的轮流抽一盏。没有网格时一盏也不挑，仍用方块光。
const PICKED = 4; // `tracing.lamps` 最多这么大

struct MoreLamps {
    light: vec3<f32>, // 同 FromLamps
    known: f32,       // 方块光里已经算进 `light` 的几成
    bounced: Bounced,
}

// 灯不是一个点：每帧朝它上面不同的地方看，时域累积后影子边缘是软的。
fn lamp_spot(dir: vec3<f32>, pixel: vec2<f32>, part: f32) -> vec3<f32> {
    if tracing.turn == 0. { return vec3(0.); }
    let p = pixel + 5.588238 * tracing.turn;
    let a = fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))) + part * 0.38196601);
    let b = fract(a * 13. + 0.61803399 * tracing.turn);
    let side = normalize(cross(dir, select(vec3(0., 1., 0.), vec3(1., 0., 0.), abs(dir.y) > 0.9)));
    let turn = a * 6.2831853;
    return (side * cos(turn) + cross(dir, side) * sin(turn)) * sqrt(b) * LAMP_SIZE;
}

// 抽签用的随机数，0 到 1，和上面的方向错开。
fn lamp_chance(pixel: vec2<f32>) -> f32 {
    let p = pixel + 5.588238 * tracing.turn;
    return fract(52.9829189 * fract(dot(p, vec2(0.00583715, 0.06711056))) + 0.75487767 * tracing.turn);
}

// 一盏灯没被挡住时照过来多少，用来排先后和抽签。照不到的是 0。
fn lamp_weight(lamp: NearLamp, to: vec3<f32>, face: vec3<f32>, thin: f32) -> f32 {
    let d = length(to);
    // 背着灯的面照不到，叶片透光除外。
    if d > lamp.at.w + 1. || (dot(face, to) <= 0. && thin <= 0.) { return 0.; }
    // 发光的方块在网格里不挡光，嵌着的灯要靠朝向挡住背面。
    if dot(to, lamp.side.xyz) > 0.05 { return 0.; }
    return lamp_bright(lamp, d) * bright_of(lamp.color.rgb);
}

fn more_lamps(s: Skin, v: vec3<f32>, eye_to: vec3<f32>, face: vec3<f32>, block: f32, pixel: vec2<f32>, bounced: Bounced) -> MoreLamps {
    var sum = MoreLamps(vec3(0.), 0., bounced);
    let picks = min(i32(tracing.lamps), PICKED);
    if picks <= 0 || tracing.steps <= 0. { return sum; }
    let world = eye_to + g.eye_time.xyz;
    // 从亮到暗排好的四盏和它们的编号，第五亮的只记亮度。
    var best = vec4(0.);
    var which = vec4<u32>(0u);
    var fifth = 0.;
    // 循环次数写死、到头就停：次数从缓冲里读时，软件渲染的驱动会崩。
    for (var k = 0u; k < LAMP_MORE; k++) {
        let lamp = near.more[k];
        if lamp.color.w <= 0. { break; }
        let to = lamp.at.xyz - world;
        let w = lamp_weight(lamp, to, face, s.thin);
        sum.bounced = bounce_of(sum.bounced, lamp, to, block);
        if w <= 0. {
            // 背着的灯只剩弹来的那点方块光。
            sum.known = max(sum.known, lamp_known(lamp, to, block));
        } else if w > best.x {
            fifth = best.w; best = vec4(w, best.xyz); which = vec4(k, which.xyz);
        } else if w > best.y {
            fifth = best.w; best = vec4(best.x, w, best.yz); which = vec4(which.x, k, which.yz);
        } else if w > best.z {
            fifth = best.w; best = vec4(best.xy, w, best.z); which = vec4(which.xy, k, which.z);
        } else if w > best.w {
            fifth = best.w; best.w = w; which.w = k;
        } else {
            fifth = max(fifth, w);
        }
    }
    if best.x < 1e-4 { return sum; }

    let place = vec4<i32>(1, 2, 3, 4);
    // 有时域累积时最后一个名额抽签：其余的灯按亮度每帧抽一盏，放大到它们的总和，平均下来一盏也不漏。
    let draw = tracing.turn > 0.;
    var keep = place <= vec4(picks - select(0, 1, draw));
    // 没有累积时落选的灯退回方块光。落选的线是名额之后第一盏有多亮，靠近它的渐渐退，换人时看不出接缝。
    let line = select(select(dot(best, vec4<f32>(place == vec4(picks + 1))), fifth, picks == PICKED), 0., draw);
    var gain = clamp((best - line) / (0.25 * line + 1e-5), vec4(0.), vec4(1.));
    if draw {
        var chance = lamp_chance(pixel);
        var total = 0.;
        var drawn = 0u;
        var held = 0.;
        for (var k = 0u; k < LAMP_MORE; k++) {
            let lamp = near.more[k];
            if lamp.color.w <= 0. { break; }
            if any(keep & (which == vec4(k)) & (best > vec4(0.))) { continue; }
            let to = lamp.at.xyz - world;
            let w = lamp_weight(lamp, to, face, s.thin);
            if w <= 0. { continue; }
            sum.known = max(sum.known, lamp_known(lamp, to, block));
            total += w;
            let part = w / total;
            if chance < part {
                drawn = k;
                held = w;
                chance /= part;
            } else {
                chance = (chance - part) / max(1. - part, 1e-6);
            }
        }
        let last = place == vec4(picks);
        which = select(which, vec4(drawn), last);
        best = select(best, vec4(held), last);
        gain = select(gain, vec4(total / max(held, 1e-9)), last);
        keep = place <= vec4(picks);
    }
    for (var j = 0; j < PICKED; j++) {
        if !keep[j] || best[j] <= 0. || gain[j] <= 0. { continue; }
        let lamp = near.more[which[j]];
        let to = lamp.at.xyz - world;
        let d = length(to);
        let dir = to / max(d, 1e-3);
        sum.known = max(sum.known, min(gain[j], 1.) * lamp_known(lamp, to, block));
        let side = face * select(-0.04, 0.04, dot(face, to) > 0.);
        let aim = to - side + lamp_spot(dir, pixel, f32(j));
        let far = length(aim);
        let met = walk_grid(eye_to + side, aim / max(far, 1e-3), 0., far, vec3<i32>(floor(lamp.at.xyz)));
        if met.end == MET_BLOCK { continue; }
        sum.light += material_direct(s, v, dir, lamp.color.rgb * lamp_bright(lamp, d) * gain[j]);
    }
    return sum;
}

// 流水：水面在流的地方，细碎的波纹跟着水走，沿流向拉成一缕一缕。流速和流向就是推动人和
// 物品的那一份（mw-world 的 `drift`），漂着的东西和水纹一起走。
// 风吹的波形自己会往下风处跑，混进来就看不出流向，所以流水的波纹另用不会自己动的噪声，
// 流得快的地方不留风浪。整片噪声跟着流会越扯越乱，两份轮流走一小段、错开半程淡入淡出。

// 与 client/src/voxel/vertex.rs 的 `FASTEST_FLOW` 相同。
const FASTEST_FLOW = 1.6;
// 流水的一个取样要算好几次噪声，所以少取几段。
const TAPS_RUN = 3;
// 每份走多少秒。
const RUN_TIME = 2.;
// 沿流向错开这么远（格）取两次平均，拉成条纹。
const STREAK = 0.3;
// 两层噪声每格几个起伏，乘 4096 要是整数。
const RUN_FINE = vec2(1.5, 3.5);
// 两层各有多斜。
const RUN_STEEP = vec2(0.07, 0.05);

// 顶点里带符号的一个字节换回每秒几格。
fn flow_of(packed: vec2<u32>, wet: u32) -> vec2<f32> {
    if wet != 1u { return vec2(0.); }
    return vec2<f32>(vec2<i32>(packed << vec2(24u)) >> vec2(24u)) / 127. * FASTEST_FLOW;
}

fn run_lean(id: vec2<i32>) -> vec2<f32> {
    let a = 6.2831853 * cell_hash(id);
    return vec2(cos(a), sin(a));
}

// 梯度噪声的坡度，每格 `fine` 个起伏。格子按世界位置编号，换渲染原点时不变。
fn run_noise(p: vec2<f32>, fine: f32, salt: i32) -> vec2<f32> {
    let q = p * fine;
    let c = floor(q);
    let f = q - c;
    let id = vec2<i32>(c) + g.origin.xz * i32(4096. * fine) + vec2(salt * 7919, salt * 104729);
    let ga = run_lean(id);
    let gb = run_lean(id + vec2(1, 0));
    let gc = run_lean(id + vec2(0, 1));
    let gd = run_lean(id + vec2(1, 1));
    let a = dot(ga, f);
    let b = dot(gb, f - vec2(1., 0.));
    let c_ = dot(gc, f - vec2(0., 1.));
    let d = dot(gd, f - vec2(1., 1.));
    let u = f * f * f * (f * (f * 6. - 15.) + 10.);
    let du = 30. * f * f * (f * (f - 2.) + 1.);
    let k = a - b - c_ + d;
    return ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
        + du * (u.yx * k + vec2(b, c_) - a);
}

// 水面那一处的坡度，用法同 `slope_at`；`flow` 是流速，为零就是静水。
fn running(p: vec2<f32>, width: f32, calm: vec4<f32>, flow: vec2<f32>) -> Slope {
    let speed = length(flow);
    let moving = smoothstep(0.03, 0.4, speed);
    var s = Slope(vec2(0.), FINEST * calm.w * calm.w);
    if moving < 1. {
        s = slope_at(p, width, calm);
        s.at *= 1. - moving;
        s.rest *= 1. - moving;
    }
    if moving <= 0. { return s; }
    let dir = flow / speed;
    // 看不清的一层淡掉，记进看不清的起伏里。
    let clear = 1. - smoothstep(vec2(0.3), vec2(0.8), width * RUN_FINE);
    let steep = RUN_STEEP * moving * mix(0.6, 1., speed / FASTEST_FLOW);
    s.rest += dot((1. - clear) * steep * steep, vec2(0.25));
    let t = g.eye_time.w / RUN_TIME;
    for (var k = 0; k < 2; k++) {
        let a = fract(t + 0.5 * f32(k));
        // 两份的平方和不变，水面不会忽强忽弱。
        let w = sin(3.1415927 * a) * 0.7;
        let q = p - flow * RUN_TIME * (a - 0.5);
        for (var m = -1; m <= 1; m += 2) {
            let at = q + dir * STREAK * 0.5 * f32(m);
            for (var n = 0; n < 2; n++) {
                if clear[n] > 0. { s.at += run_noise(at, RUN_FINE[n], 1 + k * 2 + n) * w * steep[n] * clear[n]; }
            }
        }
    }
    // 水面自己也略往下游斜。
    s.at -= flow * 0.05;
    return s;
}

// 流水面上的白沫占几成。平缓的渠里没有，只在落水口那样急的地方有淡淡的几缕。
// `lean` 是这个像素的平均坡度；横着流向的起伏过零的地方连成细丝，不用再算一次噪声。
fn froth(lean: vec2<f32>, width: f32, flow: vec2<f32>) -> f32 {
    let speed = length(flow);
    let rush = smoothstep(1., FASTEST_FLOW, speed);
    if rush <= 0. { return 0.; }
    let dir = flow / speed;
    let line = 1. - smoothstep(0.2, 1., abs(dot(lean, vec2(-dir.y, dir.x))) / 0.025);
    // 远处看不出一根根的丝，换成平均的一层。
    return mix(line, 0.2, smoothstep(0.05, 0.25, width)) * rush * 0.3;
}

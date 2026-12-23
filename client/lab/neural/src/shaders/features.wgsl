// 拼出网络的 33 个输入通道（补到 36）：本帧颜色、搬过来的历史减本帧、视线距离、
// 遮挡判断、反应遮罩、运动大小、抖动、通用结果减本帧。
@group(0) @binding(4) var reactive: texture_2d<f32>;
@group(0) @binding(5) var history: texture_2d<f32>;
@group(0) @binding(6) var<storage, read> field: array<vec4<f32>>;
@group(0) @binding(7) var<storage, read> earlier: array<vec4<f32>>;
@group(0) @binding(8) var<storage, read_write> features: array<vec2<u32>>;

// 三次卷积插值，系数与训练框架的 bicubic 相同。
fn weight(x: f32) -> f32 {
    let a = -0.75;
    let t = abs(x);
    if t <= 1. { return ((a + 2.) * t - (a + 3.)) * t * t + 1.; }
    if t < 2. { return ((a * t - 5. * a) * t + 8. * a) * t - 4. * a; }
    return 0.;
}

// `point` 是两倍尺寸上的像素中心坐标，出界取边缘。
fn warp(point: vec2<f32>) -> vec3<f32> {
    let limit = vec2<i32>(frame.render) * 2 - 1;
    let at = point - 0.5;
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    var sum = vec3(0.);
    for (var y = -1; y <= 2; y++) {
        for (var x = -1; x <= 2; x++) {
            let p = clamp(base + vec2(x, y), vec2(0), limit);
            sum += textureLoad(history, p, 0).rgb * weight(f32(x) - f.x) * weight(f32(y) - f.y);
        }
    }
    return clamp(sum, vec3(0.), vec3(1.));
}

fn moved(p: vec2<i32>) -> vec2<f32> {
    let q = clamp(p, vec2(0), vec2<i32>(frame.render) - 1);
    return field[u32(q.y) * frame.render.x + u32(q.x)].xy;
}

// 运动场按像素中心双线性放大到两倍尺寸，出界取边缘。
fn motion_at(p: vec2<u32>) -> vec2<f32> {
    let at = clamp((vec2<f32>(p) + 0.5) * 0.5 - 0.5, vec2(0.), vec2<f32>(frame.render) - 1.);
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    let top = mix(moved(base), moved(base + vec2(1, 0)), f.x);
    let bottom = mix(moved(base + vec2(0, 1)), moved(base + vec2(1, 1)), f.x);
    return mix(top, bottom, f.y);
}

fn old_depth(point: vec2<f32>) -> f32 {
    let at = clamp(point - 0.5, vec2(0.), vec2<f32>(frame.render) - 1.);
    let base = vec2<u32>(floor(at));
    let next = min(base + 1u, frame.render - 1u);
    let f = at - floor(at);
    let row = frame.render.x;
    let top = mix(earlier[base.y * row + base.x].z, earlier[base.y * row + next.x].z, f.x);
    let bottom = mix(earlier[next.y * row + base.x].z, earlier[next.y * row + next.x].z, f.x);
    return mix(top, bottom, f.y);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.render) { return; }
    let here = vec2<i32>(id.xy);
    let center = low(here);
    var near: array<vec3<f32>, 9>;
    for (var t = 0u; t < 9u; t++) {
        near[t] = low(here + vec2(i32(t % 3u) - 1, i32(t / 3u) - 1));
    }
    var diff: array<vec3<f32>, 4>;
    var other: array<vec3<f32>, 4>;
    for (var s = 0u; s < 4u; s++) {
        let out = id.xy * 2u + vec2(s % 2u, s / 2u);
        var past = vec3(0.);
        if frame.reset != 0u {
            // 首帧用本帧样本按先验混合代替历史。
            var total = 0.;
            for (var t = 0u; t < 9u; t++) {
                let w = exp(prior(s, t));
                past += near[t] * w;
                total += w;
            }
            past /= total;
        } else {
            past = warp(vec2<f32>(out) + 0.5 + motion_at(out) * 2.);
        }
        diff[s] = (past - center) * 4.;
        // 显示高宽为奇数时通用结果比窗口多出一行或一列，一样参与。
        other[s] = (shown(textureLoad(general, out, 0).rgb) - center) * 4.;
    }
    let mine = field[id.y * frame.render.x + id.x];
    var gone = 1.;
    if frame.reset == 0u {
        let before = old_depth(vec2<f32>(id.xy) + 0.5 + mine.xy);
        gone = clamp(abs(mine.z - before) / max(mine.z, 1e-3) * 10., 0., 1.);
    }
    var x: array<f32, 36>;
    for (var c = 0u; c < 3u; c++) {
        x[c] = center[c];
        for (var s = 0u; s < 4u; s++) {
            x[3u + c * 4u + s] = diff[s][c];
            x[21u + c * 4u + s] = other[s][c];
        }
    }
    x[15] = log(max(mine.z, 0.05)) / 6.;
    x[16] = gone;
    x[17] = textureLoad(reactive, here, 0).x;
    x[18] = clamp(length(mine.xy) / 4., 0., 1.);
    x[19] = frame.jitter.x;
    x[20] = frame.jitter.y;
    let base = (id.y * frame.render.x + id.x) * 9u;
    for (var g = 0u; g < 9u; g++) {
        features[base + g] = pack(vec4(x[g * 4u], x[g * 4u + 1u], x[g * 4u + 2u], x[g * 4u + 3u]));
    }
}

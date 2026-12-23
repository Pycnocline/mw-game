// 乙路线。每次只绑定一套滤波器。权重的列主序分块与开发工具导出的顺序一致。
struct FilterParams {
    project: array<mat4x4f, 24>,
    project_bias: array<vec4f, 4>,
    spatial: array<vec4f, 36>,
    spatial_bias: array<vec4f, 4>,
    mix_hidden: array<mat4x4f, 16>,
    hidden_bias: array<vec4f, 4>,
    predict: array<mat4x4f, 12>,
    predict_bias: array<vec4f, 3>,
}

struct GateParams {
    hidden: array<vec4f, 20>,
    bias: array<vec4f, 2>,
    project: array<vec4f, 2>,
    offset: vec4f,
}

@group(0) @binding(5) var<uniform> filter_net: FilterParams;
@group(0) @binding(6) var<uniform> gate: GateParams;

struct Candidates {
    a: vec3f, b: vec3f, c: vec3f, d: vec3f,
}

struct FilterTile {
    p: vec4f, q: vec4f, r: vec4f,
    // 速度、反应遮罩、窄核的有效样本量因子和颜色离散度。
    guides: vec4f,
}

struct MixedColor {
    rgb: vec4f,
    first: vec4f,
    last: vec4f,
}

// 每组输出 8×4 个像素。投影保留两圈，融合和候选保留一圈，共 12864 字节。
var<workgroup> projected: array<array<vec4f, 4>, 96>;
var<workgroup> mixed: array<MixedColor, 60>;
var<workgroup> tile: array<FilterTile, 60>;

fn nn_activate(x: vec4f) -> vec4f {
    return max(x, 0.12 * x);
}

fn nn_bound(pos: vec2i) -> vec2i {
    return clamp(pos, vec2i(0), vec2i(globals.size.zw) - vec2i(1));
}

fn nn_colors(p: vec4f, q: vec4f, r: vec4f) -> Candidates {
    return Candidates(p.xyz, vec3f(p.w, q.xy), vec3f(q.zw, r.x), r.yzw);
}

// 24 → 16。四种候选先做差分和缩放，统计与引导通道保持原值。
fn nn_project(i: u32, s: Input) {
    let k = nn_colors(s.p, s.q, s.r);
    let b = k.b * 2.0 - vec3f(1.0);
    let c = (k.c - k.b) * 9.0;
    let x = vec4f((k.a - k.b) * 9.0, b.x);
    let y = vec4f(b.yz, c.xy);
    let z = vec4f(c.z, (k.d - k.c) * 12.0);
    for (var j = 0u; j < 4u; j++) {
        let o = 6u * j;
        let v = filter_net.project_bias[j] + filter_net.project[o] * x
            + filter_net.project[o + 1u] * y + filter_net.project[o + 2u] * z
            + filter_net.project[o + 3u] * s.m0 + filter_net.project[o + 4u] * s.m1
            + filter_net.project[o + 5u] * s.m2;
        projected[i][j] = nn_activate(v);
    }
}

// 逐通道 3×3 卷积，再做两个逐点卷积。每个矩阵块计算四个输出。
fn nn_predict(center: u32) -> array<vec4f, 3> {
    var depth: array<vec4f, 4>;
    var hidden: array<vec4f, 4>;
    var logits: array<vec4f, 3>;
    for (var j = 0u; j < 4u; j++) {
        var v = filter_net.spatial_bias[j];
        for (var k = 0u; k < 9u; k++) {
            let pixel = center - 13u + k / 3u * 12u + k % 3u;
            v += projected[pixel][j] * filter_net.spatial[k * 4u + j];
        }
        depth[j] = nn_activate(v);
    }
    for (var j = 0u; j < 4u; j++) {
        var v = filter_net.hidden_bias[j];
        for (var k = 0u; k < 4u; k++) {
            v += filter_net.mix_hidden[j * 4u + k] * depth[k];
        }
        hidden[j] = nn_activate(v);
    }
    for (var j = 0u; j < 3u; j++) {
        var v = filter_net.predict_bias[j];
        for (var k = 0u; k < 4u; k++) {
            v += filter_net.predict[j * 4u + k] * hidden[k];
        }
        logits[j] = v;
    }
    return logits;
}

fn nn_combine(i: u32, origin: vec2i, pos: vec2i) {
    // 先夹住输出中心，再取其邻域。两层分别复制边缘，角点也保持相同规则。
    let local = vec2u(nn_bound(pos) - origin + vec2i(2));
    let t = nn_predict(local.y * 12u + local.x);
    let v = t[0];
    let peak = max(max(v.x, v.y), max(v.z, v.w));
    let ex = exp(v - vec4f(peak));
    let p = ex / dot(ex, vec4f(1.0));
    let s = tile[i];
    let c = nn_colors(s.p, s.q, s.r);
    let rgb = p.x * c.a + p.y * c.b + p.z * c.c + p.w * c.d;
    mixed[i] = MixedColor(vec4f(rgb, 1.0), 0.28 * tanh(t[1]), 0.28 * tanh(t[2]));
}

fn nn_mean(v: vec3f) -> f32 {
    return (v.x + v.y + v.z) / 3.0;
}

fn nn_expose(color: vec3f, scale: f32) -> vec3f {
    let x = pow(color, vec3f(2.2));
    let seen = x * scale / (vec3f(1.0) + x * (scale - 1.0));
    return pow(seen, vec3f(1.0 / 2.2));
}

// 静止时把像素差异与当前观测的不确定度比较，遮挡和高反应区域限制历史权重。
fn nn_still(s: FilterTile, rgb: vec3f, old: Previous) -> vec3f {
    let prev = nn_expose(clamp(old.rgb, vec3f(1e-7), vec3f(1.0)), ratio());
    let speed = max(s.guides.x, old.guides.x);
    let reaction = max(s.guides.y, old.guides.y);
    let delta = abs(rgb - prev);
    let peak = max(delta.x, max(delta.y, delta.z));
    let now = nn_mean(abs(s.p.xyz - rgb));
    let prior = nn_mean(abs(s.p.xyz - prev));
    let sigma = 0.005 + (s.guides.w * 0.20 + now * 0.25) * s.guides.z;
    let key = array<f32, 10>(
        speed * 12.0, reaction, s.guides.z, s.guides.w * 3.0, peak * 24.0,
        nn_mean(delta) / sigma, now * 16.0, prior * 16.0, nn_mean(rgb), 2.0 / f32(globals.state.y)
    );
    var a = gate.bias[0];
    var b = gate.bias[1];
    for (var i = 0u; i < 10u; i++) {
        let value = min(key[i], 3.0);
        a += gate.hidden[i] * value;
        b += gate.hidden[i + 10u] * value;
    }
    let logit = dot(max(a, 0.1 * a), gate.project[0])
              + dot(max(b, 0.1 * b), gate.project[1]) + gate.offset.x;
    let trust = 1.0 / (1.0 + exp(-logit));
    let limit = min(2.0 - reaction * 2.0, 1.65 - speed * 5.0);
    let cap = clamp(min(limit, 1.75 - peak * 7.0), 0.0, 0.995);
    return rgb + (prev - rgb) * (trust * cap);
}

// 走动时只在局部运动和颜色变化都小的地方沿用前一帧同位置的颜色。
fn nn_walking(rgb: vec3f, confidence: f32, old: Previous) -> vec3f {
    var prev = old.rgb;
    let scale = ratio();
    if scale != 1.0 {
        prev = nn_expose(prev, scale);
    }
    let delta = abs(prev - rgb);
    let relative = max(delta.x, max(delta.y, delta.z)) / 0.095;
    let share = 0.68 * min(confidence, old.confidence) / (1.0 + relative * relative);
    return rgb + (prev - rgb) * share;
}

fn nn_finish(i: u32, s: FilterTile, color: vec3f) {
    var rgb = color;
    var confidence = 0.0;
    if globals.state.z != 0u {
        confidence = clamp(1.0 - s.guides.x * 19.0, 0.0, 1.0) * (1.0 - s.guides.y);
        if globals.state.y > 0u {
            rgb = nn_walking(color, confidence, previous(i));
        }
    } else if globals.state.y > 0u {
        rgb = nn_still(s, color, previous(i));
    }
    save(i, rgb, confidence, s.guides.xy);
}

@compute @workgroup_size(8, 4)
fn main(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let origin = vec2i(group.xy * vec2u(8, 4));
    for (var i = lane; i < 96u; i += 32u) {
        let offset = vec2i(vec2u(i % 12u, i / 12u)) - vec2i(2);
        let s = gather(vec2u(nn_bound(origin + offset)));
        nn_project(i, s);
        if all(offset >= vec2i(-1)) && all(offset < vec2i(9, 5)) {
            let j = u32((offset.y + 1) * 10 + offset.x + 1);
            tile[j] = FilterTile(s.p, s.q, s.r, vec4f(s.m0.zw, s.m1.zw));
        }
    }
    workgroupBarrier();
    for (var i = lane; i < 60u; i += 32u) {
        nn_combine(i, origin, origin + vec2i(vec2u(i % 10u, i / 10u)) - vec2i(1));
    }
    workgroupBarrier();
    // 即便最后一组没有填满，也等两个共享区域全部写完后再退出。
    let x = lane % 8u;
    let y = lane / 8u;
    let pos = vec2u(origin) + vec2u(x, y);
    if any(pos >= globals.size.zw) { return; }
    let i = (y + 1u) * 10u + x + 1u;
    let mid = mixed[i];
    var detail = vec3f(0.0);
    let offsets = array<i32, 8>(-11, -10, -9, -1, 1, 9, 10, 11);
    for (var k = 0u; k < 8u; k++) {
        let color = mixed[u32(i32(i) + offsets[k])].rgb.xyz;
        let weight = select(mid.first[k % 4u], mid.last[k % 4u], k >= 4u);
        detail += weight * (color - mid.rgb.xyz);
    }
    let color = clamp(mid.rgb.xyz + detail, vec3f(0.0), vec3f(1.0));
    nn_finish(pos.y * globals.size.z + pos.x, tile[i], color);
}

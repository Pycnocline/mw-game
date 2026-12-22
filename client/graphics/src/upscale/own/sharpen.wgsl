// 第三步：锐化后输出。历史里存的是没锐化的，锐化不会一帧帧叠加。
@group(0) @binding(1) var history: texture_2d<f32>;

// 移动时历史每帧重采样一次，会比静止糊；按样本份数把这点糊补回来。
const REGAIN = 0.25;

fn load(p: vec2<i32>) -> vec3<f32> {
    return textureLoad(history, clamp(p, vec2(0), vec2<i32>(k.sizes.zw) - 1), 0).rgb;
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let c = load(p);
    let samples = textureLoad(history, p, 0).a;
    let amount = k.sharpness + REGAIN * smoothstep(2., 5., samples) * (1. - smoothstep(8., 20., samples));
    if amount <= 0. { return vec4(c, 1.); }
    let n = load(p - vec2(0, 1));
    let s = load(p + vec2(0, 1));
    let w = load(p - vec2(1, 0));
    let e = load(p + vec2(1, 0));
    // 不超出四邻的亮暗范围，不会出白边。
    let low = min(c, min(min(n, s), min(w, e)));
    let high = max(c, max(max(n, s), max(w, e)));
    let more = c + (c - (n + s + w + e) * 0.25) * amount;
    return vec4(clamp(more, low, high), 1.);
}

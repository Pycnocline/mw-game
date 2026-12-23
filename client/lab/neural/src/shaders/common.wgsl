// 本帧样本、颜色映射和抖动先验，特征和合成两步共用。
struct Frame { render: vec2<u32>, display: vec2<u32>, jitter: vec2<f32>, near: f32, far: f32, reset: u32 }
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var color: texture_2d<f32>;
@group(0) @binding(2) var exposure: texture_2d<f32>;
@group(0) @binding(3) var general: texture_2d<f32>;

// 线性亮度按曝光映射到 [0,1]，与训练时一致。
fn shown(rgb: vec3<f32>) -> vec3<f32> {
    let x = max(rgb, vec3(0.)) * textureLoad(exposure, vec2(0), 0).x;
    return pow(x / (1. + x), vec3(1. / 2.2));
}

fn low(p: vec2<i32>) -> vec3<f32> {
    let q = clamp(p, vec2(0), vec2<i32>(frame.render) - 1);
    return shown(textureLoad(color, q, 0).rgb);
}

// 子像素 s（先行后列）到第 t 个样本的先验权重指数。
fn prior(s: u32, t: u32) -> f32 {
    let at = vec2(f32(t % 3u) - 1., f32(t / 3u) - 1.) - frame.jitter;
    let center = vec2(f32(s % 2u), f32(s / 2u)) * 0.5 - 0.25;
    let d = at - center;
    return -2.5 * dot(d, d);
}

fn pack(v: vec4<f32>) -> vec2<u32> {
    return vec2<u32>(pack2x16float(v.xy), pack2x16float(v.zw));
}

fn unpack(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

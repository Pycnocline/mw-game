// 三步共用的参数。
struct Params {
    world: mat4x4<f32>,     // 本帧裁剪坐标（深度先减一）→ 上一帧裁剪坐标，w 是两帧视线深度之比
    sizes: vec4<f32>,       // 绘制尺寸，窗口尺寸
    jitter: vec2<f32>,      // 本帧抖动，绘制像素
    jitter_was: vec2<f32>,
    near: f32,
    far: f32,
    linear: f32,            // 1 表示颜色是线性亮度，0 表示已在显示空间
    reset: f32,
    sharpness: f32,
}
@group(0) @binding(0) var<uniform> k: Params;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1., 0., 1.);
}

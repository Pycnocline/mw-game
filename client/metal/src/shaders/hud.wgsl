// 原生 Metal egui 界面着色器：二维预乘 sRGBA 纹理与顶点色绘制。
struct HudUniforms {
    screen_size: vec2<f32>,
    _pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> hud: HudUniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct HudIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
}

struct HudVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vs_hud(v: HudIn) -> HudVarying {
    let ndc = vec2<f32>(
        2.0 * v.pos.x / max(hud.screen_size.x, 1.0) - 1.0,
        1.0 - 2.0 * v.pos.y / max(hud.screen_size.y, 1.0),
    );
    return HudVarying(vec4<f32>(ndc, 0.0, 1.0), v.uv, v.color);
}

@fragment
fn fs_hud(in: HudVarying) -> @location(0) vec4<f32> {
    let sample = textureSample(tex, samp, in.uv);
    return in.color * sample;
}

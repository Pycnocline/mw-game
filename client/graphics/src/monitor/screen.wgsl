// 监控屏的画面。画面贴图存的是显示空间的颜色；目标是线性亮度时换算过去。
struct Screen {
    eye_proj: mat4x4<f32>,
    corners: array<vec4<f32>, 4>,
    uv: vec4<f32>,
    flags: vec4<f32>, // x 有画面，y 目标是线性亮度，z 雪花帧号
}
@group(0) @binding(0) var<uniform> s: Screen;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    var corner = array<u32, 6>(0u, 2u, 1u, 1u, 2u, 3u);
    let k = corner[i];
    var o: Out;
    o.clip = s.eye_proj * vec4(s.corners[k].xyz, 1.0);
    o.at = vec2(f32(k & 1u), f32(k >> 1u));
    return o;
}

fn noise(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.547);
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let uv = mix(s.uv.xy, s.uv.zw, i.at);
    var c: vec3<f32>;
    if s.flags.x > 0.5 {
        c = textureSampleLevel(picture, smooth_sampler, uv, 0.0).rgb;
        // 细扫描线，看得出是屏。
        c *= 0.9 + 0.1 * step(0.5, fract(uv.y * 108.0));
    } else {
        let cell = floor(uv * vec2(128.0, 72.0));
        c = vec3(0.04 + 0.18 * noise(cell + vec2(s.flags.z, s.flags.z * 7.0)));
    }
    if s.flags.y > 0.5 {
        c = pow(c, vec3(2.2));
    }
    return vec4(c, 1.0);
}

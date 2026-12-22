// 窗口分辨率上的后处理：泛光、自动曝光、色调映射。
//
// 场景以线性亮度送来，1 大致是白天被照亮的白色方块。各通道：
//   first      取高亮部分缩到四分之一；透明度通道顺带存对数亮度，供测光用
//   down / up  逐级缩小，再逐级放大叠加，得到宽而柔的光晕
//   meter      把整幅亮度并成一个曝光值，混进上一帧的值里，所以眼睛是慢慢适应的
//   finish     曝光、加光晕、色调映射，写到窗口
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> look: Look;
@group(0) @binding(3) var glow: texture_2d<f32>;
@group(0) @binding(4) var exposure: texture_2d<f32>;

struct Look {
    bloom: f32,    // 光晕强度，0 关闭
    adapt: f32,    // 这一帧向新曝光靠多少，1 为立刻到位
    metering: f32, // 0 时曝光恒为 1
    unused: f32,
}

override to_linear: bool = false;

// 高于它的亮度才会发出光晕；KNEE 是过渡带的宽度。
const BRIGHT = 2.2;
const KNEE = 0.6;
// 画面平均亮度等于它时曝光为 1。
const MIDDLE = 0.42;
// 只补回一部分明暗差，夜里仍然是夜里。
const RECOVER = 0.3;
const DARKEST = 0.85;
const LIGHTEST = 1.7;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

fn bright(c: vec3<f32>) -> vec3<f32> {
    let l = max(luma(c), 1e-4);
    let over = clamp(l - BRIGHT + KNEE, 0., 2. * KNEE);
    return c * max(over * over / (4. * KNEE), l - BRIGHT) / l;
}

@fragment fn first(i: Out) -> @location(0) vec4<f32> {
    let texel = 1. / vec2<f32>(textureDimensions(image));
    var sum = vec3(0.);
    var weight = 0.;
    var level = 0.;
    for (var k = 0; k < 4; k++) {
        let at = vec2(f32(k & 1), f32(k >> 1u)) * 2. - 1.;
        let c = max(textureSampleLevel(image, smooth_sampler, i.uv + at * texel, 0.).rgb, vec3(0.));
        // 按亮度倒数加权，单个极亮的像素不会闪成一大团。
        let w = 1. / (1. + luma(c));
        sum += bright(c) * w;
        weight += w;
        level += log2(max(luma(c), 1e-3));
    }
    return vec4(sum / weight, level / 4.);
}

@fragment fn down(i: Out) -> @location(0) vec4<f32> {
    let t = 1. / vec2<f32>(textureDimensions(image));
    var c = textureSampleLevel(image, smooth_sampler, i.uv, 0.) * 4.;
    c += textureSampleLevel(image, smooth_sampler, i.uv + vec2(-t.x, -t.y), 0.);
    c += textureSampleLevel(image, smooth_sampler, i.uv + vec2(t.x, -t.y), 0.);
    c += textureSampleLevel(image, smooth_sampler, i.uv + vec2(-t.x, t.y), 0.);
    c += textureSampleLevel(image, smooth_sampler, i.uv + vec2(t.x, t.y), 0.);
    return c / 8.;
}

@fragment fn up(i: Out) -> @location(0) vec4<f32> {
    let t = 1. / vec2<f32>(textureDimensions(image));
    var c = vec3(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let w = f32((2 - abs(x)) * (2 - abs(y)));
            c += textureSampleLevel(image, smooth_sampler, i.uv + vec2(f32(x), f32(y)) * t, 0.).rgb * w;
        }
    }
    // 与下一级按混合状态相加；透明度不写。
    return vec4(c / 16., 0.);
}

@fragment fn meter(i: Out) -> @location(0) vec4<f32> {
    var level = 0.;
    var weight = 0.;
    for (var y = 0; y < 8; y++) {
        for (var x = 0; x < 8; x++) {
            let uv = (vec2(f32(x), f32(y)) + 0.5) / 8.;
            // 画面中间更要紧。
            let w = 1.2 - length(uv - 0.5);
            level += textureSampleLevel(image, smooth_sampler, uv, 0.).a * w;
            weight += w;
        }
    }
    let average = exp2(level / weight);
    let wanted = clamp(pow(MIDDLE / average, RECOVER), DARKEST, LIGHTEST);
    return vec4(mix(1., wanted, look.metering), 0., 0., look.adapt);
}

@fragment fn finish(i: Out) -> @location(0) vec4<f32> {
    var c = max(textureSampleLevel(image, smooth_sampler, i.uv, 0.).rgb, vec3(0.));
    c += textureSampleLevel(glow, smooth_sampler, i.uv, 0.).rgb * look.bloom;
    c *= textureLoad(exposure, vec2(0), 0).r;
    // 与 `voxel/shaders/frame.wgsl` 的 `untone` 互逆：曝光为 1、没有光晕时画面不变。
    let shown = sqrt(1. - exp(-c * 1.25));
    if to_linear { return vec4(pow(shown, vec3(2.2)), 1.); }
    return vec4(shown, 1.);
}

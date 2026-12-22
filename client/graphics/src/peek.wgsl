// 把一张中间画面换算成看得懂的颜色，铺满窗口。多重采样的来源只看第 0 个采样，
// 由 peek/show.rs 换掉贴图类型后另编一份。
@group(0) @binding(0) var image: texture_2d<f32>;
struct How {
    // 窗口宽高，近、远裁剪面。
    window: vec4<f32>,
    // 看法（KIND_*）、通道、窗口是否自己做 sRGB 编码、来源读出来是否已经解码。
    kind: vec4<u32>,
    // 重复绘制次数 0 到 8 以上各用的颜色。
    heat: array<vec4<f32>, 9>,
}
@group(0) @binding(1) var<uniform> how: How;

const KIND_COLOUR = 0u;
const KIND_LIGHT = 1u;
const KIND_DEPTH = 2u;
const KIND_NORMAL = 3u;
const KIND_MOTION = 4u;
const KIND_CHANNEL = 5u;
const KIND_COUNT = 6u;
const KIND_SHADOW = 7u;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // 看亮度时 x 是曝光，看阴影图时是最近和最远的深度。
    @location(1) @interpolate(flat) scale: vec2<f32>,
}

// 整张图均匀取 32×32 个点，定出明暗范围；空白处不算。
fn scale_of() -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(image));
    var sum = vec2(0.);
    var ends = vec2(1., 0.);
    for (var i = 0u; i < 1024u; i++) {
        let at = (vec2(f32(i % 32u), f32(i / 32u)) + 0.5) / 32.;
        let c = textureLoad(image, vec2<i32>(at * size), 0);
        let light = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
        if light > 1e-5 { sum += vec2(log2(light), 1.); }
        if c.x < 1. { ends = vec2(min(ends.x, c.x), max(ends.y, c.x)); }
    }
    if how.kind.x == KIND_SHADOW { return ends; }
    return vec2(0.35 / exp2(sum.x / max(sum.y, 1.)), 0.);
}

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    var scale = vec2(1.);
    if how.kind.x == KIND_LIGHT || how.kind.x == KIND_SHADOW { scale = scale_of(); }
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p, scale);
}

// 与 shaders/top/solid.wgsl 的 unfold 相同：正方形上一点换回单位向量。
fn unfold(q: vec2<f32>) -> vec3<f32> {
    let p = q * 2. - 1.;
    var n = vec3(p, 1. - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.);
    n.x += select(t, -t, n.x >= 0.);
    n.y += select(t, -t, n.y >= 0.);
    return normalize(n);
}

fn shown(v: vec4<f32>, size: vec2<f32>, scale: vec2<f32>) -> vec3<f32> {
    switch how.kind.x {
        case KIND_LIGHT: {
            let c = max(v.rgb, vec3(0.)) * scale.x;
            return pow(c / (1. + c), vec3(1. / 2.2));
        }
        case KIND_DEPTH: {
            if v.x >= 1. { return vec3(0.); }
            // 换回离相机的格数，每远一倍暗一档，512 格外接近全黑。
            let near = how.window.z;
            let far = how.window.w;
            let blocks = near * far / (far - v.x * (far - near));
            return vec3(clamp(1. - log2(max(blocks, 1.)) / 9.5, 0.03, 1.));
        }
        case KIND_NORMAL: {
            if v.x == 0. && v.y == 0. && v.z == 0. { return vec3(0.); }
            return unfold(v.xy) * 0.5 + 0.5;
        }
        case KIND_MOTION: {
            // 不动是中灰；横向改红、纵向改绿，16 像素到头。
            return vec3(clamp(v.xy * size / 32. + 0.5, vec2(0.), vec2(1.)), 0.5);
        }
        case KIND_CHANNEL: { return vec3(clamp(v[how.kind.y], 0., 1.)); }
        case KIND_SHADOW: {
            // 没有东西挡光的地方留白，其余按最近到最远拉开。
            if v.x >= 1. { return vec3(1.); }
            let far = (v.x - scale.x) / max(scale.y - scale.x, 1e-5);
            return vec3(0.05 + 0.75 * clamp(far, 0., 1.));
        }
        case KIND_COUNT: { return how.heat[min(u32(v.x + 0.5), 8u)].rgb; }
        default: {
            let c = clamp(v.rgb, vec3(0.), vec3(1.));
            if how.kind.w != 0u { return pow(c, vec3(1. / 2.2)); }
            return c;
        }
    }
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(image));
    // 长宽比与窗口不同的（阴影图、全景）按比例缩放居中，不拉变形。
    let ratio = (size.x / size.y) / (how.window.x / how.window.y);
    var uv = i.uv - 0.5;
    if ratio > 1.03 { uv.y *= ratio; }
    if ratio < 0.97 { uv.x /= ratio; }
    uv += 0.5;
    if any(uv < vec2(0.)) || any(uv >= vec2(1.)) { return vec4(0., 0., 0., 1.); }
    let c = shown(textureLoad(image, vec2<i32>(uv * size), 0), size, i.scale);
    if how.kind.z != 0u { return vec4(pow(c, vec3(2.2)), 1.); }
    return vec4(c, 1.);
}

// 景深：对焦点附近清楚，更近和更远的地方按镜头的规律虚化。各通道：
//   focus   量画面中间的距离，混进上一帧的值里，所以转头时是慢慢对上焦的
//   half    缩小颜色，透明度存带符号的虚化半径，正数比焦点近，负数比焦点远
//   gather  在圆盘里取样，焦点前的和其余的分开收：前面的东西虚了会盖住后面，后面的不会渗到前面
//   lay     按原分辨率的虚化半径把两层叠回清楚的画面
//
// 半径都以画面高度为单位，距离都用倒数，天空就是 0。
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> blur: Blur;
@group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var focus: texture_2d<f32>;
@group(0) @binding(5) var behind: texture_2d<f32>;
@group(0) @binding(6) var front: texture_2d<f32>;

struct Blur {
    near: f32,     // 近裁剪面，方块
    far: f32,      // 远裁剪面，方块
    aperture: f32, // 焦点后面的东西，距离倒数每差 1，虚化半径大多少
    widest: f32,   // 半径上限
    adapt: f32,    // 这一帧向新焦点靠多少，1 为立刻到位
    samples: f32,  // 圆盘里取多少个点
    line: f32,     // 半分辨率一行有多高
    aspect: f32,   // 画面宽除以高
    front: f32,    // 同 aperture，管焦点前面的，0 为始终清楚
    closest: f32,  // 对焦最近按多近算，距离的倒数；比它近的东西不会让身后的都虚掉
}

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

const GOLDEN = 2.399963;
// 焦点前后留一段完全清楚的范围，半径小于它不算虚。
const CLEAR = 0.0006;
// 对焦只看画面中间这么大一块。
const SPOT = 0.03;

/// 距离的倒数。
fn nearness(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let z = textureLoad(depth, vec2<i32>(clamp(uv * size, vec2(0.), size - 1.)), 0);
    return max(1. - z * (blur.far - blur.near) / blur.far, 0.) / blur.near;
}

fn radius(close: f32) -> f32 {
    let ahead = close - min(textureLoad(focus, vec2(0), 0).r, blur.closest);
    let c = ahead * select(blur.aperture, blur.front, ahead > 0.);
    return sign(c) * clamp(abs(c) - CLEAR, 0., blur.widest);
}

/// 这一点和紧挨着的八点里最近的那个。
fn nearest(uv: vec2<f32>) -> f32 {
    let step = 1. / vec2<f32>(textureDimensions(depth));
    var close = 0.;
    for (var k = 0; k < 9; k++) {
        close = max(close, nearness(uv + (vec2(f32(k % 3), f32(k / 3)) - 1.) * step));
    }
    return close;
}

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

/// 圆盘上均匀铺开的第 `k` 个点；`z` 是离圆心多远。
fn spiral(k: f32) -> vec3<f32> {
    let r = sqrt((k + 0.5) / blur.samples);
    let turn = k * GOLDEN;
    return vec3(vec2(cos(turn) / blur.aspect, sin(turn)) * r, r);
}

@fragment fn measure(i: Out) -> @location(0) vec4<f32> {
    var sum = 0.;
    for (var k = 0.; k < 32.; k += 1.) {
        let r = sqrt((k + 0.5) / 32.) * SPOT;
        let at = vec2(cos(k * GOLDEN) / blur.aspect, sin(k * GOLDEN)) * r;
        sum += nearness(vec2(0.5) + at);
    }
    return vec4(sum / 32., 0., 0., blur.adapt);
}

@fragment fn half(i: Out) -> @location(0) vec4<f32> {
    // 正好取这一格四分之一处的四个点，最多缩小四倍也不漏。
    let step = 0.25 * blur.line * vec2(1. / blur.aspect, 1.);
    var sum = vec3(0.);
    var weight = 0.;
    var close = 0.;
    for (var k = 0; k < 4; k++) {
        let uv = i.uv + (vec2(f32(k & 1), f32(k >> 1u)) * 2. - 1.) * step;
        let c = max(textureSampleLevel(image, smooth_sampler, uv, 0.).rgb, vec3(0.));
        // 按亮度倒数加权，单个极亮的像素不会闪成一大团。
        let w = 1. / (1. + luma(c));
        sum += c * w;
        weight += w;
        close = max(close, nearness(uv));
    }
    return vec4(sum / weight, radius(close));
}

struct Layers { @location(0) behind: vec4<f32>, @location(1) front: vec4<f32> }

@fragment fn gather(i: Out) -> Layers {
    let own = textureSampleLevel(image, smooth_sampler, i.uv, 0.);
    // 相邻取样点大约隔这么远，边缘在这个宽度里过渡。
    let gap = blur.widest / sqrt(blur.samples);
    // 自己占一小份：周围没有合适的样本时，颜色就是自己的。
    var far = vec4(own.rgb, 1.) * 0.05;
    var near = vec4(0.);
    // 盖到自己头上的前景最多虚到多大。
    var most = max(own.a, 0.);
    for (var k = 0.; k < blur.samples; k += 1.) {
        let at = spiral(k) * blur.widest;
        let s = textureSampleLevel(image, smooth_sampler, i.uv + at.xy, 0.);
        if s.a > 0. {
            // 焦点前的一点会摊成一个圆，圆越大越淡；这里收的是摊到自己头上的份额。
            let c = max(s.a, 2. * gap);
            let share = blur.widest * blur.widest / (c * c * blur.samples);
            if s.a > at.z { most = max(most, s.a); }
            near += vec4(s.rgb, 1.) * share * smoothstep(at.z - gap, at.z + gap, c);
        } else {
            // 自己在焦点前时，要的是身后露出来的颜色；否则清楚的东西不许渗进来。
            let c = select(min(-s.a, -own.a), own.a, own.a > 0.);
            far += vec4(s.rgb, 1.) * smoothstep(at.z - gap, at.z + gap, c);
        }
    }
    // 前景只虚了一点点时交给清楚的原图，否则近焦的边会发毛。
    let seen = min(near.a, 1.) * smoothstep(1., 3., most / blur.line);
    return Layers(vec4(far.rgb / far.a, 1.), vec4(near.rgb / max(near.a, 1e-4), 1.) * seen);
}

@fragment fn lay(i: Out) -> @location(0) vec4<f32> {
    let sharp = textureSampleLevel(image, smooth_sampler, i.uv, 0.).rgb;
    // 抗锯齿后的颜色和深度在轮廓上会错开一个像素。紧挨着虚掉的前景也算虚，
    // 不然那一条清楚的原色会留在外面，成了一圈细黑线。
    let c = max(abs(radius(nearness(i.uv))), radius(nearest(i.uv))) / blur.line;
    let back = textureSampleLevel(behind, smooth_sampler, i.uv, 0.).rgb;
    let over = textureSampleLevel(front, smooth_sampler, i.uv, 0.);
    // 焦点前的像素由前景层盖住，盖不满的地方露出身后的颜色。
    let base = mix(sharp, back, smoothstep(0.5, 2., c));
    return vec4(base * (1. - over.a) + over.rgb, 1.);
}

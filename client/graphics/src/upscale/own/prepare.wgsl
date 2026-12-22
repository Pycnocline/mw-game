// 第一步，绘制分辨率：扩张运动信息，并用真实几何判断上一帧同一处是不是同一个表面。
@group(0) @binding(1) var depths: texture_depth_2d;
@group(0) @binding(2) var motions: texture_2d<f32>;
@group(0) @binding(3) var reactives: texture_2d<f32>;
@group(0) @binding(4) var depths_was: texture_2d<f32>;

// 天空的视线深度记成这么多倍远裁剪面。
const SKY = 2.;
// 雨丝边上的像素也算活跃，但略轻一些。
const WIDE = 0.85;
// 每帧错开这么多绘制像素时，旧样本留一半。
const DRIFT = 0.03;
// 运动贴图是半精度，四个数相加减的舍入误差最多是数值的这么多倍。
const GRAIN = 0.002;
// 前后两种运动之差按这个比例也算进去。
const LAYERS = 0.02;
// 前后两层每帧错开不到这么多绘制像素，才拿身后的表面替细草作证。
const THIN = 0.25;

struct Prepared {
    @location(0) motion: vec4<f32>, // 扩张后的运动，历史可信度（轮廓上为负），反应遮罩
    @location(1) depth: vec4<f32>,  // 本帧视线深度，留给下一帧
}

fn view_depth(d: f32) -> f32 {
    if d >= 1. { return SKY * k.far; }
    return k.near * k.far / (k.far - d * (k.far - k.near));
}

fn raw(p: vec2<i32>) -> f32 {
    return textureLoad(depths, clamp(p, vec2(0), vec2<i32>(k.sizes.xy) - 1), 0);
}

// 一个像素的表面在上一帧的位置和该有的深度。
struct Trace {
    motion: vec2<f32>,
    origin: vec2<f32>,
    expected: f32,
    slack: f32,
    sky: bool,
}

fn trace(q: vec2<i32>) -> Trace {
    let d = raw(q);
    let depth = view_depth(d);
    let motion = textureLoad(motions, q, 0).xy;
    // 静止世界由矩阵精确给出，会动的东西只能用本帧深度近似。
    let ndc = ((vec2<f32>(q) + 0.5) / k.sizes.xy * 2. - 1.) * vec2(1., -1.);
    let back = k.world * vec4(ndc, d - 1., 1.);
    let still = (back.xy / back.w - ndc) * vec2(0.5, -0.5) + k.jitter / k.sizes.xy;
    let sky = d >= 1.;
    let moved = !sky && distance(still * k.sizes.xy, motion * k.sizes.xy) > 0.5;
    // 反推出来的齐次坐标差一个系数，正好是本帧的视线深度。
    let expected = select(back.w * depth, depth, moved);
    // 斜着看的面一个像素里深度就差很多，容差随坡度放宽。
    let slope = max(
        min(abs(view_depth(raw(q + vec2(1, 0))) - depth), abs(view_depth(raw(q - vec2(1, 0))) - depth)),
        min(abs(view_depth(raw(q + vec2(0, 1))) - depth), abs(view_depth(raw(q - vec2(0, 1))) - depth)));
    let slack = expected * select(0.01, 0.04, moved) + 0.02 + 1.5 * min(slope, depth * 0.2);
    return Trace(motion, (vec2<f32>(q) + 0.5 - k.jitter) / k.sizes.xy + motion, expected, slack, sky);
}

// 上一帧这一格的深度与该有的差多少，单位是容差。
fn gap(t: Trace, c: vec2<i32>) -> f32 {
    let was = textureLoad(depths_was, clamp(c, vec2(0), vec2<i32>(k.sizes.xy) - 1), 0).r;
    // 两边都是天空就算对上：远处反推的深度误差太大，不能拿来比。
    if t.sky { return select(9., 0., was > k.far); }
    return abs(was - t.expected) / t.slack;
}

fn outside(uv: vec2<f32>) -> bool {
    return any(uv < vec2(0.)) || any(uv > vec2(1.)) || k.reset > 0.5;
}

/// 九宫格里有没有深度断开的轮廓；`d`、`far` 是最近和最远的深度，`q`、`deepest` 是它们的位置。
fn on_rim(p: vec2<i32>, q: vec2<i32>, deepest: vec2<i32>, d: f32, far: f32) -> bool {
    if any(q != p) { return true; }
    let own = raw(p);
    let close = view_depth(d);
    let bend = abs(far + raw(2 * p - deepest) - 2. * own);
    return view_depth(far) - close > 0.1 * close && bend > 0.25 * abs(far - own) + 1e-7;
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> Prepared {
    let p = vec2<i32>(at.xy);
    let last = vec2<i32>(k.sizes.xy) - 1;
    var q = p;
    var d = raw(p);
    var reactive = 0.;
    var far = d;
    var deepest = p;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = clamp(p + vec2(x, y), vec2(0), last);
            let near = raw(c);
            if near < d { d = near; q = c; }
            if near > far { far = near; deepest = c; }
            reactive = max(reactive, textureLoad(reactives, c, 0).r * select(WIDE, 1., x == 0 && y == 0));
        }
    }
    // 斜面上最近的邻居只是同一个面的另一处，跟着它走会每帧偏一点、越积越歪。
    // 平面的深度值在屏幕上是线性的：两侧之和减去两倍自己，平面得零，轮廓得一整个台阶。
    let own = raw(p);
    let step = abs(d - own);
    if abs(d + raw(2 * p - q) - 2. * own) < 0.5 * step { q = p; }

    // 一条干净的边只有前后两种运动，平面上的运动均匀变化；草丛里层层叠叠，两样都对不上。
    let mine = textureLoad(motions, p, 0).xy;
    let front = textureLoad(motions, q, 0).xy;
    let back = textureLoad(motions, deepest, 0).xy;
    // 转头越快，运动贴图的台阶越大；台阶以内的不算错开。
    let grain = GRAIN * max(abs(mine.x), abs(mine.y)) * k.sizes.x;
    var parting = LAYERS * length((front - back) * k.sizes.xy);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let m = textureLoad(motions, clamp(p + vec2(x, y), vec2(0), last), 0).xy;
            let n = textureLoad(motions, clamp(p - vec2(x, y), vec2(0), last), 0).xy;
            let off = min(length(m + n - 2. * mine), min(length(m - front), length(m - back)));
            parting = max(parting, off * k.sizes.x - grain);
        }
    }
    // 前后两层错开得越快，边缘混进的旧背景越多，旧样本留得越少。
    // 放大越多，一个旧样本错开后影响的输出像素越多。
    let ratio = k.sizes.z / k.sizes.x;
    let trust = 1. / (1. + parting * ratio * ratio / DRIFT);
    // 边缘像素跟着前面的东西走，否则轮廓会留在原地。
    let t = trace(q);
    var out = Prepared(vec4(t.motion, 0., reactive), vec4(view_depth(raw(p)), 0., 0., 0.));
    if outside(t.origin) { return out; }
    let base = vec2<i32>(floor(t.origin * k.sizes.xy + k.jitter_was));
    var best = 9.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) { best = min(best, gap(t, base + vec2(x, y))); }
    }
    // 细草比绘制像素还窄，抖动一偏，上一帧整个九宫格里都可能没有它。
    // 它和身后的东西几乎没有错开时，身后的对得上就行：历史里本来就是两者的混合。
    let apart = length((front - back) * k.sizes.xy);
    if best > 1. && apart < THIN {
        let b = trace(deepest);
        let from_back = vec2<i32>(floor(b.origin * k.sizes.xy + k.jitter_was));
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) { best = min(best, gap(b, from_back + vec2(x, y))); }
        }
    }
    out.motion.z = (1. - smoothstep(1., 2., best)) * trust;
    // 轮廓记在可信度的正负号里：只有这里的历史才许按平常的起伏放宽。
    if on_rim(p, q, deepest, d, far) { out.motion.z = -out.motion.z; }
    return out;
}

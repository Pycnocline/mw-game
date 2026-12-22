// 第二步，窗口分辨率：把本帧的抖动样本累积进历史。
@group(0) @binding(1) var colors: texture_2d<f32>;
@group(0) @binding(2) var prepared: texture_2d<f32>;
@group(0) @binding(3) var history: texture_2d<f32>;
@group(0) @binding(4) var trends: texture_2d<f32>;
@group(0) @binding(5) var exposures: texture_2d<f32>;
@group(0) @binding(6) var smooth_: sampler;

// 静止时最多攒多少份样本；动起来每次重采样都会变糊，少攒一些。
const LONG = 64.;
const SHORT = 4.;
// 光影变了时只留这么多旧样本。
const CHANGED = 3.;
// 雨丝一类的像素留多少；水面标得低一些，不算在内。
const LIVELY = 0.3;
const CALM = 0.65;
// 水面起伏没有运动信息，旧样本留这么多。
const RIPPLE = 2.;
// 没有旧样本时，平滑放大的本帧算多少份；放大越多，一个样本代表的地方越大，份数越少。
const SEED = 3.;
// 颜色范围放宽到几倍标准差：静止、移动、光影变了。
const STILL_BOX = 3.;
const MOVING_BOX = 1.5;
const CHANGED_BOX = 1.;
// 再按低频亮度平常起伏的几倍放宽。
const SWING = 3.;
// 轮廓上有东西经过之后，每帧剩下几成“刚动过”；离开轮廓的像素每帧加上这么多，五十帧后算作平面。
const SETTLE = 0.9;
const FADE = 0.02;
// 用这么远（格）的静止景物在画面上挪多少来判断镜头动没动。
const NEARBY = 8.;

// 重采样核的负瓣，-0.5 是标准双三次；更负就更锐，抵消逐帧重采样的模糊。
const CRISP = -0.5;

// 只要还是同一个表面，至少留这么多。
const FEW = 0.7;
// 平滑放大的核有多窄。
const SOFT = 1.5;
// 输出像素方框的边缘放软多少。
const EDGE = 0.1;
// 动起来样本少，放得更软，不靠单个样本的运气。
const MOVING_EDGE = 0.4;
// 每帧挪三十分之一个绘制像素以上就算动起来：再慢的草才攒得住样本，再快每帧重采样会糊。
const PACE = 30.;
struct Resolved {
    @location(0) color: vec4<f32>, // 累积的颜色（输入的空间），样本份数
    @location(1) trend: vec4<f32>, // 低频亮度：快均值、慢均值、方差；不许放宽的程度
}

// 镜头不动为 1，近处景物每帧挪到 1/PACE 像素就降到 0。
fn calm_view(uv: vec2<f32>) -> f32 {
    let ndc = (uv * 2. - 1.) * vec2(1., -1.);
    // 深度减一，直接算才不丢精度。
    let below = -k.near * (k.far - NEARBY) / (NEARBY * (k.far - k.near));
    let back = k.world * vec4(ndc, below, 1.);
    // 矩阵吃的是带抖动的坐标，结果里去掉抖动。
    let moved = ((back.xy / back.w - ndc) * vec2(0.5, -0.5) + k.jitter / k.sizes.xy) * k.sizes.zw;
    return 1. - clamp(length(moved) * PACE, 0., 1.);
}

// 累积在“屏幕上发出的光”里做：显示空间先还原，线性亮度先按曝光压缩，高光不会压过周围。
fn enter(c: vec3<f32>, e: f32) -> vec3<f32> {
    // 上限是半精度能存的最大值，挡住无穷大。
    let v = clamp(c, vec3(0.), vec3(65504.));
    if k.linear < 0.5 { return pow(v, vec3(2.2)); }
    let x = v * e;
    return x / (1. + max(x.r, max(x.g, x.b)));
}
fn leave(c: vec3<f32>, e: f32) -> vec3<f32> {
    let v = max(c, vec3(0.));
    if k.linear < 0.5 { return pow(v, vec3(1. / 2.2)); }
    return v / (max(1. - max(v.r, max(v.g, v.b)), 1e-3) * e);
}
fn to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3(dot(c, vec3(.25, .5, .25)), dot(c, vec3(.5, 0., -.5)), dot(c, vec3(-.25, .5, -.25)));
}
fn from_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

fn past(uv: vec2<f32>, e: f32) -> vec4<f32> {
    return vec4(enter(textureSampleLevel(history, smooth_, uv, 0.).rgb, e), 1.);
}

// 五次采样的双三次插值，重采样时比双线性清楚得多。先压缩再加权：
// 核有负瓣，直接用线性亮度的话，太阳和灯的旁边会被减成黑边。
fn recall(uv: vec2<f32>, e: f32) -> vec3<f32> {
    let size = k.sizes.zw;
    let at = uv * size;
    let c = floor(at - 0.5) + 0.5;
    let f = at - c;
    let w0 = CRISP * f * (1. - f) * (1. - f);
    let w1 = 1. + f * f * ((CRISP + 2.) * f - CRISP - 3.);
    let w2 = f * (-CRISP + f * (2. * CRISP + 3. - (CRISP + 2.) * f));
    let w3 = CRISP * f * f * (1. - f);
    let w12 = w1 + w2;
    let p0 = (c - 1.) / size;
    let p3 = (c + 2.) / size;
    let p12 = (c + w2 / w12) / size;
    let taps = array(past(p12, e), past(vec2(p12.x, p0.y), e), past(vec2(p0.x, p12.y), e),
                     past(vec2(p3.x, p12.y), e), past(vec2(p12.x, p3.y), e));
    let sum = taps[0] * w12.x * w12.y + taps[1] * w12.x * w0.y + taps[2] * w0.x * w12.y
        + taps[3] * w3.x * w12.y + taps[4] * w12.x * w3.y;
    // 压缩后的亮度越靠近 1，还原时放得越大：上冲只许占剩下余量的一小份，灯才不会越积越亮。
    let peak = max(max(max(taps[0], taps[1]), max(taps[2], taps[3])), taps[4]).rgb;
    let most = select(vec3(65504.), peak + (1. - peak) * 0.1, k.linear > 0.5);
    return clamp(sum.rgb / sum.w, vec3(0.), most);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> Resolved {
    let render = k.sizes.xy;
    let ratio = k.sizes.zw / render;
    let uv = at.xy / k.sizes.zw;
    let e = select(1., textureLoad(exposures, vec2(0), 0).r, k.linear > 0.5);
    let last = vec2<i32>(render) - 1;
    // 这个输出像素的中心落在绘制网格的哪里。
    let r = uv * render + k.jitter;
    let base = vec2<i32>(floor(r));

    var info = textureLoad(prepared, clamp(base, vec2(0), last), 0);
    // 输出像素不在绘制像素的正中，运动按位置插值；只在运动接近的几格之间插，不跨轮廓。
    let corner = floor(r - 0.5);
    let part = r - 0.5 - corner;
    var flow = vec3(0.);
    for (var i = 0; i < 4; i++) {
        let o = vec2(i & 1, i >> 1u);
        let m = textureLoad(prepared, clamp(vec2<i32>(corner) + o, vec2(0), last), 0).xy;
        let w = select(1. - part, part, o == vec2(1));
        let near = length((m - info.xy) * render) < 0.3;
        flow += vec3(m, 1.) * w.x * w.y * f32(near);
    }
    info = vec4(flow.xy / max(flow.z, 1e-4), info.zw);
    let moving = clamp(length(info.xy * k.sizes.zw) * PACE, 0., 1.);
    let edge = mix(EDGE, MOVING_EDGE, moving);

    var hit = vec4(0.);
    var soft = vec4(0.);
    var mean = vec3(0.);
    var square = vec3(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let q = base + vec2(x, y);
            let c = enter(textureLoad(colors, clamp(q, vec2(0), last), 0).rgb, e);
            let d = vec2<f32>(q) + 0.5 - r;
            // 落在输出像素方框里的样本才算数，等于对方框求平均，和超采样一致。
            let inside = clamp((0.5 + edge - abs(d * ratio)) / (2. * edge), vec2(0.), vec2(1.));
            hit += vec4(c, 1.) * inside.x * inside.y;
            soft += vec4(c, 1.) * exp(-SOFT * dot(d, d));
            let l = to_ycocg(c);
            mean += l;
            square += l * l;
        }
    }
    mean /= 9.;
    let spread = sqrt(max(square / 9. - mean * mean, vec3(0.)));
    let seed = soft.rgb / soft.w;
    let level = to_ycocg(seed).x;
    let covered = min(hit.w, 1.);
    let fresh = hit.rgb / max(hit.w, 1e-4);

    let origin = uv + info.xy;
    let valid = abs(info.z) * f32(all(origin >= vec2(0.)) && all(origin <= vec2(1.)));
    var count = 0.;
    var old = seed;
    // 还没有历史时，用邻域的起伏估计抖动。
    var trend = vec3(level, level, spread.x * spread.x * 0.25);
    var stirred = 1.;
    if valid > 0. {
        old = recall(origin, e);
        count = textureSampleLevel(history, smooth_, origin, 0.).a;
        let was = textureSampleLevel(trends, smooth_, origin, 0.);
        stirred = select(min(was.w + FADE, 1.), max(moving, was.w * SETTLE), info.z < 0.);
        // 低频亮度的长短两个均值拉开得超出平常的抖动，说明光影真的变了。
        // 平常的抖动用变化之前的估计，并限制单帧能抬高多少，否则突变会先把自己的门槛抬上去。
        let usual = sqrt(was.z) * 0.8 + 0.01 * level + 0.002;
        let off = min(abs(level - was.y), 2. * usual);
        trend = vec3(mix(was.x, level, 0.3), mix(was.y, level, 0.06), mix(was.z, off * off, 0.1));
        let change = max(smoothstep(1., 2., abs(trend.x - trend.y) / usual), info.w);
        let room = mix(LONG, SHORT, moving);
        count = min(count, max(mix(room, CHANGED, change) * valid, FEW * f32(valid > 0.02)));
        // 雨丝和粒子一帧就掠过，旧画面里没有它：越活跃越只信本帧。
        count = min(count, mix(LONG, RIPPLE, smoothstep(0.505, 0.54, info.w)));
        count = min(count, mix(LONG, LIVELY, smoothstep(CALM, CALM + 0.2, info.w)));
        // 几何已经确认是同一个表面时放宽颜色范围，细草和斜线不会被误删。
        let width = mix(mix(STILL_BOX, MOVING_BOX, moving), CHANGED_BOX, change);
        let o = to_ycocg(old);
        // 抖动可能让这一帧的邻域里恰好全是草或全是天，光看这一帧会把旧样本误夹成一种颜色；
        // 平常就在明暗之间来回的轮廓，按平常的起伏放宽。平面上不放宽：影子和变光没有运动信息，
        // 旧亮度会拖在后面。镜头在动、刚有东西经过或亮度正在变时也不放宽。
        let steady = 1. - smoothstep(0.4, 1., abs(trend.x - trend.y) / usual);
        let usually = SWING * sqrt(was.z) * (1. - change) * steady * (1. - stirred) * calm_view(uv);
        let gap = abs(o - mean) / (spread * width + usually + 0.002);
        let over = max(gap.x, max(gap.y, gap.z));
        if over > 1. {
            old = from_ycocg(mean + (o - mean) / over);
            count /= min(over, 2.);
        }
        if change > 0.5 { trend.y = mix(trend.y, trend.x, change); }
    }
    // 没有旧样本时先用平滑放大的本帧垫底，份量很轻，真样本一来就让位。
    let base_share = SEED / (ratio.x * ratio.y);
    let total = max(count, base_share);
    let start = mix(seed, old, clamp(count / base_share, 0., 1.));
    let color = mix(start, fresh, covered / (total + covered));
    return Resolved(vec4(leave(color, e), min(total + covered, LONG)), vec4(clamp(trend, vec3(0.), vec3(1.)), stirred));
}

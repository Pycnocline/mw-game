// 材质受光：给定法线、视线、光线和材质，算反射与透射。只有纯函数，不读任何绑定。
// 全程线性亮度。照度按“正对着光的白墙亮度等于光的颜色”计，所以漫反射不除以圆周率，
// 高光相应乘上圆周率。
struct Skin {
    albedo: vec3<f32>, // 线性颜色；金属时是镜面颜色
    n: vec3<f32>,      // 像素法线
    rough: f32,        // 感知粗糙度，α 是它的平方
    metal: f32,
    thin: f32,         // 透光比例，大于 0 按叶片算
}

const PI = 3.14159265;
// 太阳不是一个点，粗糙度再低，高光也不会比它小。
const LEAST_ROUGH = 0.09;

// 垂直看过去的反射率。非金属都取 4%。金属贴图画的是看上去的明暗，真金属的反射率要高一些。
fn skin_f0(s: Skin) -> vec3<f32> { return mix(vec3(0.04), min(s.albedo * 1.7, vec3(1.)), s.metal); }

// 环境里各个方向一样亮时，表面反射多少：x 乘 F0，y 直接相加。
// 数值积分的拟合，平均误差约百分之一。
fn reflectance(rough: f32, nv: f32) -> vec2<f32> {
    let r = rough;
    let r2 = r * r;
    let total = 0.984 - 0.179 * r - 0.095 * r2 + 0.238 * r2 * r
        + nv * r * (0.805 - 2.268 * r) + nv * nv * r * (-0.152 + 0.978 * r);
    let e = 1. - nv;
    let e4 = e * e * e * e;
    let edge = e4 * (-0.198 / (1. + 2. * r) - 2.631 * r + 1.529 * r2 + 1.239) + e * r * (0.071 - 0.074 * r);
    let b = clamp(edge, 0., 1.);
    return vec2(clamp(total - b, 0., 1.), b);
}

// 粗糙表面里光会来回弹几次才出来，单次反射的公式少算了这部分，按缺多少补回去。
fn rebounds(f0: vec3<f32>, seen: vec2<f32>) -> vec3<f32> {
    return 1. + f0 * (1. / max(seen.x + seen.y, 0.25) - 1.);
}

// 朝向杂乱的一丛叶片，把来自 l 的光送向 v 的比例。`through` 是透过叶片的颜色。
// 对着光看时只有透过来的光，背着光看时只有反射，中间平滑过渡。
fn foliage(albedo: vec3<f32>, through: vec3<f32>, along: f32) -> vec3<f32> {
    let bend = acos(clamp(along, -1., 1.));
    let spread = (sin(bend) - bend * along) / PI;
    return max(((albedo + through) * spread + through * along) * (2. / 3.), vec3(0.));
}

// 叶片反射的颜色。透过去的光不再反射回来，越薄反射越少。
fn leaf_shown(s: Skin) -> vec3<f32> { return s.albedo * (1. - 0.35 * s.thin); }

// 是绿叶还是花瓣，1 为绿叶。
fn greenness(c: vec3<f32>) -> f32 { return smoothstep(0.05, 0.3, 1. - max(c.r * 0.8, c.b) / max(c.g, 1e-3)); }

// 光穿过叶片会被多吸收一次，颜色更浓。反射和透射加起来不超过照进来的光。
fn leaf_light(s: Skin) -> vec3<f32> {
    let top = max(max(s.albedo.r, s.albedo.g), max(s.albedo.b, 1e-3));
    let green = greenness(s.albedo);
    // 叶绿素吸红光和蓝光，透过来的比叶面更绿。
    let rich = s.albedo * sqrt(s.albedo / top) * mix(vec3(1.), vec3(0.6, 1., 0.8), green) * s.thin * 3.2;
    let room = (1. - leaf_shown(s)) * 0.7;
    let part = room / max(rich, vec3(1e-4));
    // 三个通道一起缩小能保住颜色，各自截断则更亮，但最亮的通道截得最狠，粉花会透出绿光。各取一半。
    // 绿叶截掉绿色就成了黄色，只用前一种。
    let kept = rich * min(min(part.r, part.g), min(part.b, 1.));
    return mix(min(rich, room), kept, mix(0.5, 1., green));
}

// 粗糙的非金属表面坑洼多，斜着的反光大半又被旁边的坑洼挡住。
fn unblocked(s: Skin) -> f32 { return mix(1., 1. - 0.75 * smoothstep(0.45, 0.95, s.rough), 1. - s.metal); }

// 视线和表面的夹角。面片是一丛叶子的替身，侧对着看时不会真的整片掠射成镜子。
fn facing_eye(s: Skin, v: vec3<f32>) -> f32 { return max(abs(dot(s.n, v)), select(0.02, 0.4, s.thin > 0.)); }

// 一盏光照出来的亮度。`v` 指向眼睛，`l` 指向光，`light` 是光的颜色，已经乘过阴影。
fn material_direct(s: Skin, v: vec3<f32>, l: vec3<f32>, light: vec3<f32>) -> vec3<f32> {
    let nl = dot(s.n, l);
    var body = s.albedo * max(nl, 0.);
    if s.thin > 0. {
        let along = dot(-v, l);
        let through = leaf_light(s);
        // 薄薄一层还会让光几乎不拐弯地穿过来，逆光时叶尖和花瓣特别亮。
        let ahead = max(along, 0.);
        let a4 = ahead * ahead * ahead * ahead;
        let shown = leaf_shown(s);
        // 顶端的花瓣最薄，光散得开，偏离太阳三四十度仍然透亮。
        // 发黄的草尖不是花瓣，不然逆光时亮得像点着的蜡烛。
        let bloom = 1. - greenness(s.albedo);
        let petal = bloom * bloom * bloom * smoothstep(0.35, 0.8, s.thin);
        let clump = foliage(shown, through, along) + through * a4 * mix(a4 * 2.5, 9., petal);
        // 一半按整丛算，一半按这片叶子自己的朝向算，画面里仍分得出一片片叶子。
        let blade = shown * max(nl, 0.) + through * max(-nl, 0.);
        body = mix(blade, clump, 0.6);
    }
    // 正对着太阳看透光的叶子时，两个方向正好相反。
    let mid = v + l;
    let h = select(s.n, mid / max(length(mid), 1e-4), dot(mid, mid) > 1e-6);
    let nv = facing_eye(s, v);
    let nh = max(dot(s.n, h), 0.);
    let vh = max(dot(v, h), 0.);
    let up = max(nl, 0.);
    let f0 = skin_f0(s);
    let e = 1. - vh;
    let fresnel = f0 + (1. - f0) * (e * e * e * e * e);
    let rough = max(s.rough, LEAST_ROUGH);
    let a2 = rough * rough * rough * rough;
    let q = nh * nh * (a2 - 1.) + 1.;
    // 微表面分布乘圆周率。
    let spread = a2 / (q * q);
    let shape = 0.5 / max(up * sqrt(nv * nv * (1. - a2) + a2) + nv * sqrt(up * up * (1. - a2) + a2), 1e-4);
    let seen = reflectance(rough, nv);
    let lit = reflectance(rough, max(abs(nl), 1e-3));
    let gloss = fresnel * spread * shape * up * rebounds(f0, seen) * select(unblocked(s), 1., s.thin > 0.);
    // 一张面片代表许多朝向不同的叶子，不会整片同时反光；太阳低、迎着光看时，叶面都斜斜地反光，连成亮带。
    // 只有薄的草尖露在外面，下半截被别的草挡着；整面都是乱叶子的（粗糙度 1）几乎不反光。
    let bare = smoothstep(0.2, 0.8, s.thin) * (1. - smoothstep(0.8, 0.95, s.rough));
    let shine = select(1., mix(0.1, mix(0.3, 1., e * e * e), bare), s.thin > 0.);
    // 布、绒毛和草皮竖着许多细丝，斜着看时细丝的侧面被照亮。
    let nap = select(smoothstep(0.86, 0.95, s.rough), 0.6 * (1. - canopied(s)), s.thin > 0.) * (1. - s.metal);
    let fuzz = 0.5 * (1. - nh * nh) / max(up + nv - up * nv, 0.05) * up * nap * mix(0.35, 1., e * e);
    let nap_color = mix(vec3(0.05), s.albedo, 0.6);
    // 进来和出去时各被表面反射掉一部分，剩下的才进到里面。
    let enter = (1. - f0 * lit.x - lit.y) * (1. - f0 * seen.x - seen.y);
    return (body * enter * (1. - s.metal) + gloss * shine + nap_color * fuzz) * light;
}

// 从 `v` 看过去，反射方向上的亮度有几成映到眼里。
fn glossiness(s: Skin, v: vec3<f32>) -> vec3<f32> {
    let f0 = skin_f0(s);
    let seen = reflectance(max(s.rough, LEAST_ROUGH), facing_eye(s, v));
    return (f0 * seen.x + seen.y) * rebounds(f0, seen) * unblocked(s) * select(1., 0.4, s.thin > 0.);
}

// 四面八方的光。`around` 是照到面上的天光与灯光，已乘遮蔽；`mirror` 是反射方向上看到的亮度，
// 粗糙的面应当传更模糊的颜色。
fn material_ambient(s: Skin, v: vec3<f32>, around: vec3<f32>, mirror: vec3<f32>) -> vec3<f32> {
    let gloss = glossiness(s, v);
    let body = select(s.albedo, leaf_shown(s) + leaf_light(s) * 0.9, s.thin > 0.);
    let deep = mix(vec3(1.), canopy_room(body), canopied(s));
    return body * deep * (1. - s.metal) * (1. - gloss) * around + gloss * mirror * (1. - canopied(s));
}

// 有多湿就把材质变成多湿。水填进细孔：颜色变深变浓，表面变光滑；金属不吸水，只变光滑。
// `pool` 是积水的程度，1 时表面就是一层水。法线由写几何贴图的那一步处理。
fn soaked(s: Skin, wet: f32, pool: f32) -> Skin {
    var o = s;
    // 越粗糙的东西孔隙越多，吸水越多。
    let porous = smoothstep(0.35, 0.95, s.rough) * (1. - s.metal);
    let damp = max(wet, pool);
    o.albedo = mix(s.albedo, pow(s.albedo, vec3(1.35)) * 0.62, damp * porous);
    // 只是潮了还不反光，表面裹上一层水才变光滑。
    let film = smoothstep(0.6, 1., damp);
    // 叶子上的水聚成珠子，不会铺成一层，整片叶子不像镜面。
    o.rough = mix(s.rough, min(s.rough, select(0.3, select(0.55, 1., s.rough > 0.95), s.thin > 0.)), film * 0.85);
    o.rough = mix(o.rough, 0.06, pool);
    o.metal = s.metal * (1. - pool);
    return o;
}

// 花草上的一点比顶端低几格；树叶和花瓣不分上下，返回 -1。
// 草片的 u 整数部分记着从哪一档起画：1 到 3 是装饰草，一张贴图上下叠两条，每条一格高；4 是两格高的植物，整张两格高。
fn below_tip(flags: u32, uv: vec2<f32>) -> f32 {
    if (flags & CARD) != CARD { return fract(uv.y); }
    if uv.x >= 4. { return uv.y * 2.; }
    return select(-1., fract(uv.y * 2.), uv.x > 1.);
}

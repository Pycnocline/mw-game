// 最高档的水面：波纹、折射、水体吸收和散射、屏幕反射、太阳与月亮的碎光。
// 水单独一个通道，读画水之前的颜色和深度，自己合成好再写回去，所以全程在线性亮度里算。
// 波形图由 waves.wgsl 合成，参数表在 voxel/water/waves.rs。
struct WaveTable {
    frames: array<vec4<f32>, 4>, // 每张图：转角的余弦、正弦，边长的倒数，边长
    lost: array<vec4<f32>, 9>,   // 每一级缩小图里四张图各自丢掉的坡度方差，单个方向
    starts: array<vec4<f32>, 4>, // xy 四张波形图、zw 前两份水底光斑网在渲染原点处走到一张图的哪里
    liquids: vec4<u32>,          // 哪些贴图层是液体，用来认出水的侧面；没有的填最大值
}
@group(2) @binding(1) var behind_color: texture_2d<f32>;
@group(2) @binding(2) var behind_depth: texture_depth_2d;
@group(2) @binding(3) var wave_map: texture_2d_array<f32>;
@group(2) @binding(4) var wave_sampler: sampler;
@group(2) @binding(5) var<uniform> wave_table: WaveTable;
// 画完水之后的深度，只有水下的全屏通道读。
@group(2) @binding(6) var water_depth: texture_depth_2d;

// 正对水面时的反光。
const MIRROR = 0.02;
// 图里也没有的毫米级细纹，单个方向的坡度方差。
const FINEST = 0.0004;
// 沿像素拉长的方向取几次波形。
const TAPS_WAVE = 8;
const STEPS = 40;
// 侧面的水有几成像清澈的海水。
const CLEAR_SIDE = 0.85;
// 夜里眼睛适应了暗处，月光的碎光全按真亮度画会连成一片白，收到这么多，才看得出一粒一粒。
const MOON_GLINT = 0.04;

struct Slope {
    at: vec2<f32>,
    rest: f32, // 这次取样看不清的坡度方差，单个方向
}

// 水面某处的坡度。`width` 是取样代表的宽度（格），`calm` 是四张图各剩几成。
fn slope_at(p: vec2<f32>, width: f32, calm: vec4<f32>) -> Slope {
    var s = Slope(vec2(0.), FINEST * calm.w * calm.w);
    let size = f32(textureDimensions(wave_map).x);
    for (var k = 0; k < 4; k++) {
        if calm[k] <= 0. { continue; }
        let f = wave_table.frames[k];
        // 折回一张图以内再取，坐标大了显卡取不准。
        let q = fract(vec2(f.x * p.x + f.y * p.y, f.x * p.y - f.y * p.x) * f.z + wave_table.starts[k].xy);
        let level = clamp(log2(width * f.z * size), 0., 8.);
        let lost = mix(wave_table.lost[u32(level)][k], wave_table.lost[min(u32(level) + 1u, 8u)][k], fract(level));
        s.rest += lost * calm[k] * calm[k];
        if level < 7. {
            let v = textureSampleLevel(wave_map, wave_sampler, q, k, level).xy;
            s.at += vec2(f.x * v.x - f.y * v.y, f.x * v.y + f.y * v.x) * calm[k];
        }
    }
    return s;
}

// 水面这一点的水，见 water_at。河湖调得浑，是为了从上面看水面不发绿；从侧面看进去没有天色的反光，
// 照样浑的话三格宽的水池就黑成一片，所以侧面按清水算。
fn water_of(i: Water) -> vec4<f32> {
    let w = water_at(i.world);
    return vec4(select(w.x, max(w.x, CLEAR_SIDE), abs(i.facing.y) < 0.5), w.yzw);
}

fn extinct_of(i: Water) -> vec3<f32> {
    let w = water_of(i);
    return extinct_in(w.x, tone_of(w.yzw));
}

// 主光照到水面的辐照度。`main_light` 是白色方块的亮度，乘回圆周率。
fn main_light() -> vec3<f32> { return day.main_light.rgb * 3.14159; }

// 画水之前的颜色在加载边缘已经融进天空。先除掉水面这么远的一段，合成后再统一加一次。
fn without_sky(c: vec3<f32>, to: vec3<f32>) -> vec3<f32> {
    let veil = into_sky(vec3(0.), to);
    let left = into_sky(vec3(1.), to).g - veil.g;
    return max(c - veil, vec3(0.)) / max(left, 0.02);
}

fn fresnel(c: f32) -> f32 {
    let m = clamp(1. - c, 0., 1.);
    let m2 = m * m;
    return MIRROR + (1. - MIRROR) * m2 * m2 * m;
}

// 画水之前的颜色，取附近四个像素平滑过渡。
fn behind_at(uv: vec2<f32>) -> vec3<f32> {
    let half_texel = 0.5 / vec2<f32>(textureDimensions(behind_color));
    return textureSampleLevel(behind_color, wave_sampler, clamp(uv, half_texel, 1. - half_texel), 0.).rgb;
}

struct Water {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) light: vec2<f32>, // 天光、方块光
    @location(2) @interpolate(flat) facing: vec3<f32>,
    @location(3) @interpolate(flat) wet: u32,
    @location(4) near: vec3<f32>, // 相对相机，走到几十万格外也准
    @location(5) flow: vec2<f32>, // 水往 x、z 方向每秒流几格，静水为 0
}

// 液体的面：0 不是，1 顶面，2 其余的面，包括压在冰底下的顶面。
fn wetness(flags: u32, tile: u32) -> u32 {
    if (flags & EMISSIVE) != 0u { return 0u; }
    if (flags & LIQUID) != 0u { return 1u; }
    return select(0u, 2u, any(wave_table.liquids == vec4(tile)));
}

// 水面顶点的世界位置，`wet` 见上。
fn water_place(i: In, inst: u32, wet: u32) -> vec3<f32> {
    var p = i.pos + origins[inst].xyz;
    // 水面保持平的，起伏都在法线里；高度与 motion.wgsl 一致。
    if wet == 1u {
        p.y -= 0.1;
        // 远处的粗网格把水面画在整格高度，近处低八分之一格，拉平了才没有台阶。
        if ((i.a.w >> 2u) & FINE_UV) == 0u { p.y -= 0.125; }
    }
    // 侧面的上沿跟着水面走；整格高的上沿是水柱中间，上面还有水。
    if wet == 2u && fract(i.pos.y) > 0.001 { p.y -= 0.1; }
    return settled(p);
}

@vertex fn water_vs(i: In, @builtin(instance_index) inst: u32) -> Water {
    let wet = wetness(i.a.w >> 2u, i.l.x | (i.l.y << 8u));
    let p = water_place(i, inst, wet);
    return Water(on_film(p), p, vec2(f32(i.l.w), f32(i.l.z)) / 255., face_normal(i, inst), wet, p - g.eye_time.xyz, flow_of(i.a.yz, wet));
}

// 从上面看水面反多少光。河湖比真水反得多：真水斜着看下去大半是暗的，水面和天色就分开了，
// 不好看。这是画面上的取舍，大海仍按真水算；晨雾里河面映得更多，背着太阳的一边才不发暗。
fn mirror_share(c: f32, sea: f32) -> f32 {
    return mix(0.07 + 0.93 * pow(clamp(1. - c, 0., 1.), 3.2 - 2.2 * misty() * risen()), fresnel(c), sea);
}

fn grain(at: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(at, vec2(0.06711056, 0.00583715))));
}

// 一段 `path` 格长的水自己的亮度是 `water_glow` 乘 `filled`。
// 深不见底时有多亮。要查阴影，一个像素算一次就够。
fn water_glow(i: Water) -> vec3<f32> {
    let lit = received(i.world, vec3(0., 1., 0.), vec4(i.light, 0., 0.), 1.);
    let w = water_of(i);
    return deep_glow(w.x, tone_of(w.yzw), lit);
}
fn filled(i: Water, path: f32) -> vec3<f32> { return filled_in(extinct_of(i), path); }

struct WaterSeen {
    @location(0) color: vec4<f32>,
    @location(1) light: vec4<f32>, // 几何贴图的受光那一层，雾要用
}

@fragment fn water_fs(i: Water) -> WaterSeen { return water_seen(i, sea_at(i.world), vec4(0.)); }

// `sea` 是有几成像海。`below` 的 a 不为 0 时，透过水面看见的就是它，不再去查水底；远海用。
fn water_seen(i: Water, sea: f32, below: vec4<f32>) -> WaterSeen {
    // 以水面朝外的方向为 y 的坐标系，竖直的侧面和水平的水面用同一套算法。
    let up = i.facing;
    // 会动的格子可以倾斜，所以要投影到水面里再归一。
    let side = normalize(select(vec3(1., 0., 0.) - up * up.x, vec3(up.z, 0., -up.x), abs(up.y) < 0.5));
    let frame = mat3x3<f32>(side, up, cross(side, up));
    // 侧面的波纹往下流。
    let slide = select(vec2(0., -g.eye_time.w * 0.9), vec2(0.), i.wet == 1u || abs(up.y) > 0.5);
    let place = vec2(dot(i.world, frame[0]), dot(i.world, frame[2])) + slide;
    let dx = dpdx(place);
    let dy = dpdy(place);
    if i.wet == 0u { discard; }
    let to = i.world - g.eye_time.xyz;
    let far = length(to);
    let v = (-to / far) * frame;
    let sun = g.sun.xyz * frame;

    // 一个像素盖住的水面是个细长条：沿长边分段取波形，每段单独算反光。
    let long_x = dot(dx, dx) > dot(dy, dy);
    let major = select(dy, dx, long_x);
    let len = max(length(major), 1e-5);
    let minor = abs(dx.x * dy.y - dx.y * dy.x) / len;
    if v.y <= 0. {
        // 压在冰底下的水面：水和冰折射得差不多，从水里看不到这层界面。
        if i.wet == 2u && up.y > 0.5 { discard; }
        let c = water_from_below(i, frame, to, place, major, minor);
        return WaterSeen(vec4(into_sky(c, to), 1.), vec4(i.light, 0., 0.));
    }
    // 关掉水面效果时只剩平的、不反光的水体。
    let lively = on(FX_WATER);
    let taps = select(0, clamp(i32(ceil(len / max(minor, 0.002))), 1, select(TAPS_WAVE, TAPS_RUN, any(i.flow != vec2(0.)))), lively);
    // 比像素略宽，正好卡在像素边界上的短波才不会闪。
    let width = 1.4 * max(minor, len / f32(max(taps, 1)));
    let rain = rain_on(i);
    let size = liveliness(i.world.y);
    // 侧面贴着水体往下淌，没有风吹出来的大起伏。
    let calm = select(vec4(STILL), chop(size, sea) * gusts(rain, size, sea), i.wet == 1u);
    let sunny = day.main_light.r + day.main_light.b > 1e-5;
    let spread = light_spread();
    let away = normalize(v.xz + vec2(1e-5, 0.));
    var mean = vec2(0.);
    var bumpy = 0.;
    var leans: array<Slope, TAPS_WAVE>;
    var weight = 0.;
    var shone = 0.;
    var sparkle = 0.;
    var sky = vec3(0.);
    // 平面倒影和它盖住的份额。
    var planar_sum = vec4(0.);
    var known = 0.;
    var reach = 0.;
    var level = -1;
    if lively && i.wet == 1u { level = on_planar(i.world.y); }
    var guess = OPEN_SKY;
    if level >= 0 { guess = planar_guess(level, i.world, reflect(to / far, up)); }
    for (var k = 0; k < taps; k++) {
        let at = place + major * ((f32(k) + 0.5) / f32(taps) - 0.5);
        var s = running(at, width, calm, i.flow);
        if rain > 0. { s = pelted(s, i.near.xz + at - place, far, width, rain); }
        leans[k] = s;
        if sunny { sparkle += glints(s, at, width, v, sun, spread, sea); }
        // 看不清的起伏也会把倒影抬高：在左右两档坡度上各看一次天。
        for (var e = -1; e <= 1; e += 2) {
            let lean = s.at + away * f32(e) * sqrt(s.rest);
            let n = normalize(vec3(-lean.x, 1., -lean.y));
            // 朝着眼睛的波面看得更多。
            let w = max(dot(n, v), 0.);
            // 只擦着一点边的也当背对，不然下面除以极小的数，会冒出黑点。
            if w <= 1e-3 { continue; }
            var r = reflect(-v, n);
            r.y = abs(r.y);
            let f = mirror_share(w, sea);
            var d = frame * r;
            d.y = abs(d.y);
            var open = 1.;
            if level >= 0 {
                let seen = planar_seen(level, i.world, d, guess);
                planar_sum += seen.color * f * w;
                known += seen.inside * f * w;
                reach += seen.reach * seen.color.a * f * w;
                open = 1. - seen.color.a;
            }
            // 还差一点云的细节也看不出，用糊一级的环境贴图省得远处闪。
            sky += gloomy(sky_mirror(d, 0.03)) * open * f * w;
            mean += lean * w;
            bumpy += dot(lean, lean) * w;
            weight += w;
            shone += f * w;
        }
    }
    if lively && weight <= 0. {
        // 取到的波面全背对眼睛：当作正好擦着波面看，全反光，不然亮的浪尖上会露出一道道黑。
        weight = 1.;
        shone = 1.;
        let d = frame * reflect(-v, vec3(0., 1., 0.));
        var open = 1.;
        if level >= 0 {
            let seen = planar_seen(level, i.world, d, guess);
            planar_sum = seen.color;
            known = seen.inside;
            reach = seen.reach * seen.color.a;
            open = 1. - seen.color.a;
        }
        sky = gloomy(sky_mirror(d, 0.03)) * open;
    }
    sparkle /= f32(max(taps, 1));
    let shine = shone / max(weight, 1e-4);
    reach /= max(planar_sum.a, 1e-5);
    planar_sum /= max(shone, 1e-4);
    known /= max(shone, 1e-4);
    sky /= max(shone, 1e-4);
    mean /= max(weight, 1e-4);
    // 一个像素里波面参差多少，水底就跟着糊多少。
    bumpy = sqrt(max(bumpy / max(weight, 1e-4) - dot(mean, mean), 0.));
    let n = normalize(vec3(-mean.x, 1., -mean.y));

    var mirrored = vec3(0.);
    if lively {
        var r = reflect(-v, n);
        r.y = max(r.y, 0.002);
        mirrored = mirrored_in(i, to, frame * normalize(r), sky, planar_sum, known, reach);
    }

    // 折射：一个像素里各段波面偏的方向不同，各看一次水底再平均，远处才不碎成一粒粒。
    var under = below.rgb;
    let looks = select(clamp(taps, 1, LOOKS), 0, below.a > 0.);
    var glow = vec3(0.);
    if looks > 0 { glow = water_glow(i); }
    for (var k = 0; k < looks; k++) {
        var lean = mean;
        if looks > 1 {
            // 看不清的起伏轮流加在正反两边。
            let s = leans[(k * taps + taps / 2) / looks];
            lean = s.at + away * select(-1., 1., (k & 1) == 0) * sqrt(s.rest);
        }
        under += through_water(i, frame, v, to, normalize(vec3(-lean.x, 1., -lean.y)), 1.5 * len, bumpy, glow);
    }
    under /= f32(max(looks, 1));

    var c = mix(under, mirrored, shine);
    let foam = select(0., froth(mean, width, i.flow), lively);
    if foam > 0. { c = mix(c, 0.6 * received(i.world, up, vec4(i.light, 0., 0.), 1.), foam); }
    if sparkle > 0. {
        let open = unveiled(planar_sum.a) * smoothstep(0.35, 0.95, i.light.x) * sunlit(shadow_place(i.world, up), i.world) * cloud_shade(i.world);
        c += min(silvered(main_light()) * sparkle * open, vec3(60.)) * mix(MOON_GLINT, 1. + SILVERY * misty(), day.haze.w);
    }
    return WaterSeen(vec4(into_sky(c, to), 1.), vec4(i.light, 0., 0.));
}

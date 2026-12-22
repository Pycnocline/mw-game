// 第一人称的手和手里的东西。画在成品画面之上，自己算光：公式与各档方块着色器一致，
// 改那边的受光时这里跟着改（surface.wgsl 的 ambient_light/direct_sun，top/received.wgsl 的 lamp_light）。

struct Hand {
    proj: mat4x4<f32>,
    // 视图空间到世界的三个轴。
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // x 所在处的天光，y 方块光（含手里火把的），z 太阳没被挡住的程度，w 档位：0 基础，1 低和高，2 最高。
    light: vec4<f32>,
}

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun: vec4<f32>,
    fog: vec4<f32>,
    range: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    light_vp: mat4x4<f32>,
    shadow: vec4<f32>,
    far_vp: mat4x4<f32>,
    far: vec4<f32>,
}

struct Daylight {
    sun: vec4<f32>,
    sun_light: vec4<f32>,
    moon: vec4<f32>,
    moon_light: vec4<f32>,
    main_light: vec4<f32>,
    cloud: vec4<f32>,
    night: vec4<f32>,
    mist: vec4<f32>,
    weather: vec4<f32>,
    haze: vec4<f32>,
    blush: vec4<f32>,
    sky: array<vec4<f32>, 9>,
}

@group(0) @binding(0) var<uniform> hand: Hand;
@group(0) @binding(1) var<uniform> g: Globals;
@group(0) @binding(2) var<uniform> day: Daylight;
@group(0) @binding(3) var exposure: texture_2d<f32>;
@group(0) @binding(4) var images: texture_2d_array<f32>;
@group(0) @binding(5) var nearest: sampler;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) image: u32,
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) image: u32,
}

@vertex fn vs(i: In) -> Out {
    var n = mat3x3(hand.right.xyz, hand.up.xyz, hand.back.xyz) * i.normal;
    if (i.image & FLAME_IMAGE) != 0u { n = i.normal; }
    return Out(hand.proj * vec4(i.pos, 1.), n, i.uv, i.image);
}

const FX_LAMP = 8u;
fn lamps_on() -> bool { return (u32(g.fog.w) & FX_LAMP) != 0u; }

const SKY_SIDE = array<f32, 6>(0.72, 0.72, 1.0, 0.42, 0.60, 0.60);
const FACE_SHADE = array<f32, 6>(0.78, 0.78, 1.0, 0.55, 0.66, 0.66);

// 斜面按各轴分量混合相邻两档。
fn blend(n: vec3<f32>, t: array<f32, 6>) -> f32 {
    let w = n * n;
    var table = t;
    return w.x * table[0] + w.z * table[4] + w.y * select(table[3], table[2], n.y > 0.);
}

// 基础档：顶点光照的同一条公式，直接是显示颜色。
fn basic(tex: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let level = max(hand.light.x * g.sun.w, hand.light.y * 0.92);
    let lit = mix(0.07, 1., pow(level, 1.35));
    let warm = vec3(1., 0.93, 0.82) * hand.light.y + vec3(1.) * (1. - hand.light.y);
    return tex * lit * blend(n, FACE_SHADE) * mix(vec3(1.), warm, 0.5);
}

// 手挨着镜头，背光的一面也给几成直射光，不然逆光时整只手发黑。
fn sunward(n: vec3<f32>) -> f32 { return 0.35 + 0.65 * max(dot(n, g.sun.xyz), 0.); }

// 低档和高档：线性亮度。
fn lit_high(tex: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let sky = hand.light.x;
    let block = hand.light.y;
    let colour = mix(mix(g.horizon.rgb, g.zenith.rgb, 0.45), vec3(0.62, 0.48, 0.66), g.zenith.w * 0.6);
    let day_sky = colour * colour * 1.35 + vec3(0.17, 0.18, 0.2) * g.sun.w + vec3(0.24, 0.26, 0.29) * g.shadow.w;
    let ambient = (day_sky * g.sun.w + vec3(0.042, 0.058, 0.105)) * sky * sky * blend(n, SKY_SIDE);
    var lamp = vec3(1.0, 0.86, 0.68) * block * block;
    if lamps_on() {
        let b2 = block * block;
        lamp = vec3(1.55, 0.95, 0.42) * vec3(b2, b2 * mix(1., block, 0.65), b2 * block);
    }
    let sun_colour = mix(vec3(1.6, 1.47, 1.24), vec3(2.7, 1.2, 0.48), g.zenith.w);
    let sun = sun_colour * sunward(n) * smoothstep(0.05, 0.16, g.sun.y) * g.sun.w
        * (1. - 0.92 * g.shadow.w) * smoothstep(0.35, 0.95, sky) * hand.light.z;
    return tex * tex * (ambient + lamp + vec3(0.006, 0.007, 0.010) + sun);
}

fn tone(c: vec3<f32>) -> vec3<f32> {
    let v = sqrt(1. - exp(-c * 1.25));
    return mix(vec3(dot(v, vec3(0.30, 0.59, 0.11))), v, 1.16);
}

fn sky_on(n: vec3<f32>) -> vec3<f32> {
    var c = day.sky[0].rgb + day.sky[1].rgb * n.y + day.sky[2].rgb * n.z + day.sky[3].rgb * n.x;
    c += day.sky[4].rgb * (n.x * n.y) + day.sky[5].rgb * (n.y * n.z);
    c += day.sky[6].rgb * (3. * n.z * n.z - 1.) + day.sky[7].rgb * (n.x * n.z);
    c += day.sky[8].rgb * (n.x * n.x - n.y * n.y);
    return max(c, vec3(0.));
}

const LAMP_FALL = 0.6;
fn lamp_light(block: f32) -> vec3<f32> {
    let away = (1. - block) * 15.;
    let near = smoothstep(0., 0.2, block) / (1. + LAMP_FALL * away * away);
    if !lamps_on() { return vec3(0.9, 0.8, 0.65) * block * block * 0.5; }
    return vec3(0.72, 0.38, 0.155) * vec3(near, near * mix(0.75, 1., near), near * mix(0.5, 1., near));
}

// 最高档：天光球谐、主光、灯光，与世界同一套量。
fn lit_top(tex: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let sky = hand.light.x;
    var light = sky_on(n) * sky * sky + lamp_light(hand.light.y) + vec3(0.0011, 0.0014, 0.0020);
    light += day.main_light.rgb * sunward(n) * smoothstep(0.35, 0.95, sky) * hand.light.z;
    return pow(tex, vec3(2.2)) * light;
}

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// 与 post.wgsl 的最高档曲线相同。
fn film_curve(seen: vec3<f32>) -> vec3<f32> {
    let x = mix(vec3(luma(seen)), seen, 0.95);
    let y = pow(x, vec3(1.6)) / (pow(x, vec3(1.552)) * 1.091526 + vec3(0.338808));
    let grey = luma(y);
    return clamp(grey + (y - grey) / 0.95, vec3(0.), vec3(1.));
}

// 图层编号带这一位的是火苗面片：法线那一栏放的是底色，只发光。
const FLAME_IMAGE = 0x80000000u;

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    if (i.image & FLAME_IMAGE) != 0u {
        let seed = floor(i.uv.x) * 7.1;
        let f = flame_shape(i.uv, i.normal, seed, g.eye_time.w % 3600. + seed);
        if f.a <= 0. { discard; }
        return vec4(f.rgb, 1.);
    }
    let tex = textureSample(images, nearest, i.uv, i.image).rgb;
    let n = normalize(i.normal);
    let seen = textureLoad(exposure, vec2(0), 0).r;
    var shown: vec3<f32>;
    if hand.light.w < 0.5 {
        shown = basic(tex, n);
    } else if hand.light.w < 1.5 {
        shown = tone(lit_high(tex, n) * seen);
    } else {
        shown = pow(film_curve(lit_top(tex, n) * seen), vec3(1. / 2.2));
    }
    return vec4(clamp(shown, vec3(0.), vec3(1.)), 1.);
}

// 火苗的形状和颜色，按时间现算。世界里的面片（flame.wgsl）和第一人称手里的火把共用。
// 不依赖任何绑定。

// 一张面片横、竖各分多少个像素格，约为每格 1/32 方块。
const FLAME_GRID = vec2<f32>(12., 16.);

fn flame_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

fn flame_noise(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = fract(p);
    let s = f * f * (3. - 2. * f);
    return mix(mix(flame_hash(c), flame_hash(c + vec2(1., 0.)), s.x),
               mix(flame_hash(c + vec2(0., 1.)), flame_hash(c + vec2(1., 1.)), s.x), s.y);
}

// 返回显示空间的颜色和热度 0..1；热度为 0 的地方没有火。
// `uv` 的 v 从根往上，x 只取小数部分；`tone` 是底色；`seed` 错开各团火的节拍，`t` 是秒数。
fn flame_shape(uv: vec2<f32>, tone: vec3<f32>, seed: f32, t: f32) -> vec4<f32> {
    let cell = (floor(vec2(fract(uv.x), uv.y) * FLAME_GRID) + 0.5) / FLAME_GRID;
    let x = cell.x * 2. - 1.;
    let y = cell.y;

    // 整体高矮忽长忽短，越往上摆得越开。
    let tall = 0.66 + 0.26 * flame_noise(vec2(t * 5.3, 1.)) + 0.08 * flame_noise(vec2(t * 13., 2.));
    let lean = (flame_noise(vec2(t * 2.3, 3.)) - 0.5) * 0.45 * y
        + (flame_noise(vec2(y * 3. - t * 4., 4.)) - 0.5) * 0.7 * y;
    let r = y / tall;
    // 底部收成圆弧，往上收成尖。
    let width = 0.66 * sqrt(clamp(y / 0.22 + 0.2, 0., 1.)) * pow(clamp(1. - r * r, 0., 1.), 0.8);
    let torn = flame_noise(vec2(x * 2.4 + seed, y * 4. - t * 6.)) - 0.5;
    let d = abs(x - lean) / max(width, 0.001) + torn * (0.25 + 1.1 * y);

    var heat = 0.;
    if d < 1. && r < 1. {
        heat = clamp((1. - d) * (1.15 - 0.75 * r) + 0.12, 0.05, 1.);
    } else {
        // 偶尔甩出一点火星，飘上去就灭了。
        let age = fract(t * 1.4);
        let spark = vec2(lean + (flame_hash(vec2(floor(t * 1.4), 5.)) - 0.5) * 0.7, tall * 0.8 + age * 0.3);
        if abs(x - spark.x) < 1. / FLAME_GRID.x && abs(y - spark.y) < 0.5 / FLAME_GRID.y
            && age < 0.75 { heat = 0.3; }
    }
    if heat <= 0. { return vec4(0.); }

    let core = mix(tone, vec3(1., 0.98, 0.86), 0.78);
    var colour = tone * tone;
    if heat > 0.62 { colour = core; } else if heat > 0.3 { colour = tone; }
    return vec4(colour, heat);
}

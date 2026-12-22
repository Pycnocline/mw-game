// 水底光斑：预先做好的可平铺亮线网，叠两份、互相拉扯。平均亮度不变，只重新分配直射光。
@group(2) @binding(11) var caustic_net: texture_2d<f32>;

// 与 voxel/water/caustics.rs 的 `TOP` 一致。
const NET_TOP = 6.;
// 两份网各铺多少格宽，第二份还转过一个角度。与 voxel/water/starts.rs 的 `NETS` 一致。
const NET_WIDE = vec2(5.3, 7.9);
// 亮线的反差留几成，1 是网里原来的样子。
const CAUSTIC_GAIN = 0.8;
// 往下每格反差减掉多少：水越深，光越散。
const CAUSTIC_FADE = 0.10;

// `start` 是渲染原点落在这张网的哪里，接上它，换原点时网不跳。
fn net_at(p: vec2<f32>, start: vec2<f32>, wide: f32, width: f32) -> f32 {
    let level = log2(max(width / wide * f32(textureDimensions(caustic_net).x), 1.));
    return textureSampleLevel(caustic_net, wave_sampler, fract(p / wide + start), level).r * NET_TOP;
}

// 从水面 `p` 进来、走了 `deep` 格深的光聚成多亮，平均为 1。`width` 是一个像素盖住多宽。
fn caustic(p: vec2<f32>, deep: f32, width: f32) -> f32 {
    let t = g.eye_time.w;
    // 日月有大小，越深越糊。
    let blur = max(width, 0.012 + 0.014 * deep);
    let straight = wave_table.starts[0].zw;
    let across = wave_table.starts[1].zw;
    let turned = vec2(0.809 * p.x - 0.588 * p.y, 0.588 * p.x + 0.809 * p.y);
    // 用另一份网的糊样子推着走，线条弯来弯去而不是整张平移。
    let push = vec2(
        net_at(turned + vec2(0.31, -0.17) * t, across, NET_WIDE.y, 0.9),
        net_at(turned.yx + vec2(-0.23, 0.27) * t, across.yx, NET_WIDE.y, 0.9)) - 1.;
    let a = net_at(p + push * 0.55 + vec2(0.16, 0.10) * t, straight, NET_WIDE.x, blur);
    let b = net_at(turned - push.yx * 0.5 - vec2(0.12, 0.19) * t, across, NET_WIDE.y, blur * 1.3);
    // 贴着水面时光还没聚起来；阴天的光从四面来，聚不成线。
    let focus = smoothstep(0.05, 1.1, deep) * exp(-CAUSTIC_FADE * deep) * (1. - 0.8 * day.cloud.w);
    // 水面有的地方静有的地方皱，亮线一片明显一片淡，不铺满。
    let patchy = smoothstep(-0.35, 0.35, push.x + push.y);
    return 1. + (0.6 * a + 0.4 * b - 1.) * CAUSTIC_GAIN * focus * mix(0.35, 1.3, patchy);
}

// 光在水里的去向（指向日月）。
fn sun_in_water() -> vec3<f32> {
    let s = g.sun.xyz;
    let flat_part = s.xz * INTO_WATER;
    return vec3(flat_part.x, sqrt(max(1. - dot(flat_part, flat_part), 0.05)), flat_part.y);
}

// 水底一点的亮度要乘多少：只有直射光聚散，天光不变。`light` 是天光和方块光。
fn caustic_on(at: vec3<f32>, deep: f32, light: vec2<f32>, width: f32) -> f32 {
    let up = vec3(0., 1., 0.);
    let sun = day.main_light.rgb * max(g.sun.y, 0.) * smoothstep(0.35, 0.95, light.x);
    if deep <= 0. || sun.g <= 1e-5 { return 1.; }
    let lit = sun.g * sunlit(shadow_place(at, up), at) * cloud_shade(at);
    let share = lit / (lit + surrounding(up, vec4(light, 0., 0.), 1.).g + 1e-5);
    let way = sun_in_water();
    return 1. + share * (caustic(at.xz + way.xz / way.y * deep, deep, width) - 1.);
}

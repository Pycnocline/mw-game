// 推演各步共用：场有多大、这一步怎么走，以及取样的写法。
struct Step {
    corner: vec4<i32>,   // 场的最小角，世界方块坐标；w 刚炸开的洞有几个
    main: vec4<f32>,     // 格子边长、步长（秒）、要注入几处、烟额外散多快
    wind: vec4<f32>,     // w 胀开持续多久
    rates: vec4<f32>,    // 火冷、余温散、上升、烟散
    more: vec4<f32>,     // 卷、阻力、火舌、胀得多快封顶
    sun: vec4<f32>,
    remap: vec4<f32>,    // 换格子大小时旧场的位置：xyz 平移、w 倍数，单位是旧格子
    holes: array<vec4<f32>, 8>,
}
struct Source {
    at: vec4<f32>,       // 从场的最小角量起，单位格子；w 半径
    how: vec4<f32>,      // 种类、胀速或尘量、推多快、随机的转角
}
const N = vec3<i32>(96, 80, 96);
const SIZE = vec3<f32>(96., 80., 96.);

fn inside(c: vec3<i32>) -> bool { return all(c >= vec3(0)) && all(c < N); }
// 火有多亮。
fn heat_light(t: f32) -> f32 {
    let k = clamp((t - 0.22) / 0.8, 0., 1.);
    return k * k;
}

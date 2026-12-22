// 水体的颜色：吸收和散射。最高档的水面和远景通道（mw-horizon）共用，除了两边各有一份的水色表 `WATER_TONE`，不依赖别处。

// 清水每米吸收多少，近岸水里的溶解物多吸走一些蓝。
const ABSORB = vec3(0.32, 0.105, 0.080);
// 每米向回散射多少，决定深水自己的颜色。
const SCATTER = vec3(0.0045, 0.0075, 0.0075);
// 河湖里有腐叶泡出的溶解物和细泥：蓝光吸得最多，水浑，看不深。
const ABSORB_INLAND = vec3(0.42, 0.36, 0.50);
const SCATTER_INLAND = vec3(0.0110, 0.0110, 0.0085);
// 折射率之比。
const INTO_WATER = 0.75;

// 第 1 到 3 种水色各占几成时，合起来是什么水色。
fn tone_of(share: vec3<f32>) -> vec3<f32> {
    return WATER_TONE[0] * (1. - share.x - share.y - share.z)
        + WATER_TONE[1] * share.x + WATER_TONE[2] * share.y + WATER_TONE[3] * share.z;
}

// 这片水每米吸收加散射掉多少、向回散射多少。`sea` 为 1 是大海，0 是河湖。
fn extinct_in(sea: f32, tone: vec3<f32>) -> vec3<f32> {
    return mix(ABSORB_INLAND, ABSORB, sea) / tone + mix(SCATTER_INLAND, SCATTER, sea);
}
fn scatter_in(sea: f32, tone: vec3<f32>) -> vec3<f32> { return mix(SCATTER_INLAND, SCATTER, sea) * tone; }

// 走过 `path` 格后，水自己的颜色显出几成。
fn filled_in(extinct: vec3<f32>, path: f32) -> vec3<f32> { return 1. - exp(-extinct * 1.7 * path); }
// 深不见底时有多亮，`lit` 是照到水面的光。
fn deep_glow(sea: f32, tone: vec3<f32>, lit: vec3<f32>) -> vec3<f32> {
    return scatter_in(sea, tone) * lit / (extinct_in(sea, tone) * 1.7);
}

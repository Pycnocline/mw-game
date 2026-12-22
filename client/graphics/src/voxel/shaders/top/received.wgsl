// 最高档的受光：直射光、天光和灯光落在一个面上有多亮，不含材质。
fn albedo(shown: vec3<f32>) -> vec3<f32> { return pow(shown, vec3(2.2)); }

// 离灯一格处的亮度是贴着灯的 1 / (1 + LAMP_FALL)，再远按距离平方变暗。
const LAMP_FALL = 0.6;

// 灯光。方块光每格降一级，换算回离灯几格，再按距离平方变暗。
fn lamp_light(block: f32) -> vec3<f32> {
    let away = (1. - block) * 15.;
    let near = smoothstep(0., 0.2, block) / (1. + LAMP_FALL * away * away);
    if !on(FX_LAMP) { return vec3(0.9, 0.8, 0.65) * block * block * 0.5; }
    // 越远越红，近处偏黄。
    return vec3(0.72, 0.38, 0.155) * vec3(near, near * mix(0.75, 1., near), near * mix(0.5, 1., near));
}

// 太阳以外的光：天光、灯光和一点底光。
fn surrounding(n: vec3<f32>, lit: vec4<f32>, ao: f32) -> vec3<f32> {
    return (sky_on(n) * lit.x * lit.x + lamp_light(lit.y) + vec3(0.0011, 0.0014, 0.0020)) * ao;
}

// 几何贴图里存的发光换回亮度。
fn shining(stored: f32) -> f32 { return select(0., stored * stored * 64., on(FX_LAMP)); }

// 手里的光源比这里原有的灯光亮出的部分；背着它的面暗一些。
fn held_light(world: vec3<f32>, n: vec3<f32>, baked: f32) -> vec3<f32> {
    let held = held_level(world);
    if held <= baked { return vec3(0.); }
    let facing = 0.45 + 0.55 * max(dot(n, normalize(g.held.xyz - world)), 0.);
    return (lamp_light(held) - lamp_light(baked)) * facing;
}

// `lit` 是天光、方块光、发光、透光，`ao` 是遮蔽。
fn received(world: vec3<f32>, n: vec3<f32>, lit: vec4<f32>, ao: f32) -> vec3<f32> {
    var facing = max(dot(n, g.sun.xyz), 0.);
    if on(FX_LEAVES) { facing = mix(facing, 0.75, 0.5 * lit.w); }
    // 天光传不到的地方太阳也照不到，阴影图之外靠它挡住漏光。
    let sun = day.main_light.rgb * facing * smoothstep(0.35, 0.95, lit.x) * mix(1., ao, 0.35);
    var light = surrounding(n, lit, ao) + held_light(world, n, lit.y) * ao;
    if sun.r + sun.b > 1e-5 { light += sun * sunlit(shadow_place(world, n), world) * ground_shade(world); }
    return light;
}

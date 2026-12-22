// 最高档第二步：按几何贴图给每个像素打一次光，写线性亮度。
@group(1) @binding(0) var albedo_map: texture_2d<f32>;
@group(1) @binding(1) var shape_map: texture_2d<f32>;
@group(1) @binding(2) var light_map: texture_2d<f32>;
@group(1) @binding(3) var material_map: texture_2d<f32>;
@group(1) @binding(4) var depth_map: texture_depth_2d;

// 从相机出发、不带世界坐标的镜头参数：离世界原点很远时也不丢精度。
struct Lens {
    corner: vec4<f32>, // 画面左上角方向，沿视线前进一格时的位移
    right: vec4<f32>,  // 横穿整幅画面的位移
    down: vec4<f32>,
    planes: vec4<f32>, // x 近裁剪面，y 远裁剪面
}
@group(0) @binding(1) var<uniform> lens: Lens;

// 像素看到的点，相对相机。
fn from_eye(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ahead = lens.planes.x * lens.planes.y / (lens.planes.y - depth * (lens.planes.y - lens.planes.x));
    return (lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y) * ahead;
}

// 朝上的面天光最足，与各面固定的比例（SKY_SIDE）在正方向上一致，中间平滑过渡。
fn sky_side(n: vec3<f32>) -> f32 {
    let w = n * n;
    return w.x * 0.72 + w.y * select(0.42, 1., n.y > 0.) + w.z * 0.60;
}

// 深度取 1：深度测试只放过画了东西的像素。
@vertex fn light_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

@fragment fn light_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let uv = at.xy / vec2<f32>(textureDimensions(depth_map));
    let to = from_eye(uv, textureLoad(depth_map, p, 0));
    let world = to + g.eye_time.xyz;
    let base = textureLoad(albedo_map, p, 0).rgb;
    let shape = textureLoad(shape_map, p, 0);
    let n = unfold(shape.xy);
    let ao = shape.z;
    let lit = textureLoad(light_map, p, 0);

    var facing = max(dot(n, g.sun.xyz), 0.);
    if on(FX_LEAVES) { facing = mix(facing, 0.75, 0.5 * lit.w); }
    var light = ambient_light(sky_side(n), lit.x, lit.y, ao);
    let sun = direct_sun(facing, lit.x) * mix(1., ao, 0.35);
    if sun.r > 0. { light += sun * sunlit(shadow_place(world, n), world); }
    // 岩浆、灯这类自己发光的方块比周围亮一截。
    let glow = select(1., 1.6, lit.z > 0.5 && on(FX_LAMP));
    let shown = encode(haze(tone(to_linear(base) * light * glow), to));
    return vec4(shown.rgb * select(1., 2.5, lit.z > 0.5 && on(FX_LAMP)), 1.);
}

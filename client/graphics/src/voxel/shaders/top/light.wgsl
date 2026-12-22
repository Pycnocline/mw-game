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
    return (lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y) * ahead_of(depth);
}

// 深度换算成沿视线方向的格数。
fn ahead_of(depth: f32) -> f32 {
    return lens.planes.x * lens.planes.y / (lens.planes.y - depth * (lens.planes.y - lens.planes.x));
}

// 深度取 1：深度测试只放过画了东西的像素。
@vertex fn light_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

@fragment fn light_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let uv = at.xy / vec2<f32>(textureDimensions(depth_map));
    let to = from_eye(uv, textureLoad(depth_map, p, 0));
    let shape = textureLoad(shape_map, p, 0);
    let lit = textureLoad(light_map, p, 0);
    let base = albedo(textureLoad(albedo_map, p, 0).rgb);
    let light = received(to + g.eye_time.xyz, unfold(shape.xy), lit, shape.z) + indirect_light(at.xy, ahead_of(textureLoad(depth_map, p, 0)));
    // 自己发光的方块不看四周的光。
    let glow = select(0., 2.4, lit.z > 0.5 && on(FX_LAMP));
    return vec4(into_sky(base * max(light, vec3(glow)), to), 1.);
}

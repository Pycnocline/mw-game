// 第六步：半分辨率的受光按距离放大回全分辨率，乘上该处方块的反照率叠到画面上。
@group(0) @binding(15) var light_half: texture_2d<f32>;

override LINEAR: bool = false;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

// 周围四个半分辨率点按位置和距离加权，避免把前景的光抹到背景上。
fn upsample(pixel: vec2<f32>, dist: f32) -> vec4<f32> {
    let q = (pixel - 0.5) * 0.5;
    let base = vec2<i32>(floor(q));
    let f = q - floor(q);
    let edge = vec2<i32>(textureDimensions(light_half)) - 1;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1);
        let h = textureLoad(light_half, clamp(base + o, vec2<i32>(0), edge), 0);
        if (h.a <= 0.0) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec2<i32>(1));
        let near = 1.0 / (0.02 + abs(h.a - dist) / max(dist, 1.0) * 40.0);
        sum += vec4<f32>(h.rgb, 1.0) * ((w.x * w.y + 1e-3) * near);
    }
    return sum;
}

@fragment
fn add(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let s = surface(vec2<i32>(at.xy));
    if (!s.found) {
        discard;
    }
    let cell = cell_at(vec3<i32>(floor(s.at - s.normal * 0.5)));
    // 空气没有反照率；发光方块自己已经够亮，不再往上叠。
    if (!solid(cell) || emission(cell) != 0u) {
        discard;
    }
    let dist = distance(s.at, u.eye.xyz);
    let sum = upsample(at.xy, (u.eye_proj * vec4<f32>(s.at - u.eye.xyz, 1.0)).w);
    if (sum.a <= 0.0) {
        discard;
    }
    let fade = 1.0 - smoothstep(RANGE * 0.75, RANGE, dist);
    let light = albedo(cell) * sum.rgb / sum.a * fade;
    // 线性画面直接加光量；显示编码的画面先把叠加量也编码，再用滤色混合避免过曝。
    if (LINEAR) {
        return vec4<f32>(light * 0.4, 0.0);
    }
    return vec4<f32>(pow(min(light, vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2)) * 0.6, 0.0);
}

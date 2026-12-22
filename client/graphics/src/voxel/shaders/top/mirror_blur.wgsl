// 环境贴图的下一级：在方向上取一个圆锥里的平均，一级比一级宽一倍。
@group(0) @binding(0) var finer: texture_2d<f32>;
@group(0) @binding(1) var around_sampler: sampler;

const PI = 3.14159265;
// 第 0 级宽多少贴图格；用它认出正在画第几级。
const WIDTH = 192.;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

fn finer_toward(dir: vec3<f32>) -> vec3<f32> {
    // 地平线以下没有图，翻上来。
    let uv = vec2(atan2(dir.z, dir.x) / (2. * PI) + 0.5, sqrt(asin(clamp(abs(dir.y), 0., 1.)) / (PI * 0.5)));
    return textureSampleLevel(finer, around_sampler, uv, 0.).rgb;
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let around = (i.uv.x - 0.5) * 2. * PI;
    let up = i.uv.y * i.uv.y * PI * 0.5;
    let dir = vec3(cos(around) * cos(up), sin(up), sin(around) * cos(up));
    let side = normalize(cross(dir, select(vec3(0., 1., 0.), vec3(1., 0., 0.), abs(dir.y) > 0.9)));
    let over = cross(side, dir);
    // 上一级已经糊过，这里只补差额。
    let wide = 0.03 * WIDTH / f32(textureDimensions(finer).x) * 1.7;
    var sum = finer_toward(dir);
    var weight = 1.;
    for (var k = 0; k < 24; k++) {
        // 向日葵排法，点在圆里铺得匀。
        let r = sqrt((f32(k) + 0.5) / 24.);
        let a = f32(k) * 2.399963;
        let w = exp(-1.5 * r * r);
        sum += finer_toward(normalize(dir + (side * cos(a) + over * sin(a)) * r * wide * 1.6)) * w;
        weight += w;
    }
    return vec4(sum / weight, 1.);
}

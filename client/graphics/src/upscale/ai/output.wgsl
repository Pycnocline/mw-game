// 只将本次的中心像素写回。工作组的外圈只读候选，不读邻居的输出历史。
struct Previous {
    rgb: vec3f, confidence: f32, guides: vec2f,
}
struct Saved {
    rg: u32, bc: u32, guides: u32,
}
@group(0) @binding(1) var features: texture_2d_array<u32>;
@group(0) @binding(3) var<storage, read_write> past: array<Saved>;
@group(0) @binding(4) var result: texture_storage_2d<rgba16float, write>;

fn gather(pos: vec2u) -> Input {
    let a = textureLoad(features, pos, 0, 0);
    let b = textureLoad(features, pos, 1, 0);
    let c = textureLoad(features, pos, 2, 0);
    return Input(unpack4(a.xy), unpack4(a.zw), unpack4(b.xy), unpack4(b.zw),
                 unpack4(c.xy), unpack4(c.zw));
}

fn previous(i: u32) -> Previous {
    let old = past[i];
    let x = unpack2x16float(old.bc);
    return Previous(vec3f(unpack2x16float(old.rg), x.x), x.y, unpack2x16float(old.guides));
}

fn save(i: u32, rgb: vec3f, confidence: f32, guides: vec2f) {
    past[i] = Saved(pack2x16float(rgb.xy), pack2x16float(vec2f(rgb.z, confidence)),
                    pack2x16float(guides));
    var value = rgb;
    // 还原到场景的线性空间，使后续测光、光晕和显示曲线只执行一次。
    if globals.planes.z > 0.5 {
        let x = pow(rgb, vec3f(2.2));
        value = x / (max(vec3f(0.001), vec3f(1.0) - x) * levels[slot(0u)]);
    }
    let xy = vec2u(i % globals.size.z, i / globals.size.z);
    textureStore(result, xy, vec4f(min(value, vec3f(65504.0)), 1.0));
}

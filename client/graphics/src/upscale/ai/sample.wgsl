// 每像素一份同屏状态。静止方差对绿色一阶矩、质量、二阶矩的精度敏感。
struct Stored {
    narrow_moment: vec4f,
    others: vec4u,
}
struct Pixel {
    rgb: vec3f, depth: f32, motion: vec2f, reaction: f32,
}
@group(0) @binding(1) var frames: texture_2d_array<u32>;
@group(0) @binding(3) var<storage, read_write> fixed_state: array<Stored>;
@group(0) @binding(4) var features: texture_storage_2d_array<rgba32uint, write>;

fn fetch(i: u32, xy: vec2i) -> Pixel {
    let p = clamp(xy, vec2i(0), vec2i(globals.size.xy) - vec2i(1));
    let t = textureLoad(frames, p, i32(slot(i)), 0);
    let ba = unpack2x16float(t.y);
    let raw = vec3f(unpack2x16float(t.x), ba.x);
    var rgb: vec3f;
    if globals.planes.z > 0.5 {
        let x = raw * levels[slot(0u)];
        rgb = pow(x / (vec3f(1.0) + x), vec3f(0.82));
    } else {
        rgb = pow(min(raw, vec3f(1.0)), vec3f(2.2 * 0.82));
    }
    return Pixel(rgb, bitcast<f32>(t.w), unpack2x16float(t.z) * vec2f(globals.size.xy), ba.y);
}

fn sq(x: f32) -> f32 { return x * x; }
fn kernel(d2: f32, sigma: f32) -> f32 { return exp(-0.5 * d2 / sq(sigma)); }

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= globals.size.zw) { return; }
    var s: Input;
    if globals.state.z == 0u {
        s = still(id.xy);
    } else {
        s = moving(id.xy);
    }
    textureStore(features, id.xy, 0, vec4u(packed4(s.p), packed4(s.q)));
    textureStore(features, id.xy, 1, vec4u(packed4(s.r), packed4(s.m0)));
    textureStore(features, id.xy, 2, vec4u(packed4(s.m1), packed4(s.m2)));
}

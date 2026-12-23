// 第五步：缩小的画面上对周围探针插值得到受光，按上一帧的相机找回历史值混合。
// 输出 rgb＝天光加间接受光（线性，不含本表面颜色），a＝沿视线方向的格数；没有表面时 a 为 0。
@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> values: array<u32>;
@group(0) @binding(12) var<storage, read> lit: array<vec4<f32>>;
@group(0) @binding(13) var history: texture_2d<f32>;
@group(0) @binding(14) var out: texture_storage_2d<rgba16float, write>;

// 平时每帧留多少旧值。
const KEEP = 0.85;

fn table_key(at: u32) -> u32 { return keys[at]; }
fn table_value(at: u32) -> u32 { return values[at]; }

struct Gathered {
    light: vec4<f32>,
    frames: f32, // 周围探针里光变得最近的那个，过了几帧
}

fn gather(s: Surface) -> Gathered {
    let p = s.at + s.normal * 0.5 - 0.5;
    let base = vec3<i32>(floor(p));
    let f = p - floor(p);
    var face = select(5u, 4u, s.normal.z > 0.0);
    if (abs(s.normal.x) > 0.5) { face = select(1u, 0u, s.normal.x > 0.0); }
    if (abs(s.normal.y) > 0.5) { face = select(3u, 2u, s.normal.y > 0.0); }
    var sum = vec4<f32>(0.0);
    var frames = CALM;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, (i >> 2u) & 1u);
        let index = find(0u, base + vec3<i32>(o));
        if (index == NONE) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec3<u32>(1u));
        let weight = w.x * w.y * w.z + 1e-4;
        let one = lit[index * 6u + face];
        sum += vec4<f32>(one.rgb * weight, weight);
        frames = min(frames, frames_since(one.a));
    }
    return Gathered(sum, frames);
}

// 上一帧同一个表面点的值；距离对不上的邻居不用。a 是用上的权重。
fn before(at: vec3<f32>) -> vec4<f32> {
    let clip = u.prev_eye_proj * vec4<f32>(at - u.prev_eye.xyz, 1.0);
    if (clip.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    let ndc = clip.xy / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) {
        return vec4<f32>(0.0);
    }
    let q = (uv * vec2<f32>(u.size) - 0.5) / f32(u.limits.x);
    let base = vec2<i32>(floor(q));
    let f = q - floor(q);
    let edge = vec2<i32>(textureDimensions(history)) - 1;
    let expected = clip.w;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1);
        let h = textureLoad(history, clamp(base + o, vec2<i32>(0), edge), 0);
        if (abs(h.a - expected) > 0.02 * expected + 0.1) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec2<i32>(1));
        sum += vec4<f32>(h.rgb, 1.0) * (w.x * w.y + 1e-4);
    }
    return sum;
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let q = vec2<i32>(id.xy);
    if (any(id.xy >= textureDimensions(out))) {
        return;
    }
    let s = surface(q * i32(u.limits.x));
    if (!s.found) {
        textureStore(out, q, vec4<f32>(0.0));
        return;
    }
    let found = gather(s);
    let now = found.light;
    let old = before(s.at);
    var light = now.rgb / max(now.a, 1e-4);
    if (old.a > 0.0) {
        let past = old.rgb / old.a;
        // 探针没覆盖到时沿用历史。
        light = select(past, mix(light, past, kept(found.frames, KEEP)), now.a > 0.0);
    }
    textureStore(out, q, vec4<f32>(light, (u.eye_proj * vec4<f32>(s.at - u.eye.xyz, 1.0)).w));
}

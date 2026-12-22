// 第三步：从最远一级往回合并。本级没挡住的部分，接上一级同方向四个子格的平均。
override LEVEL: u32 = 0u;

@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> values: array<u32>;
@group(0) @binding(5) var<storage, read> probes: array<vec4<i32>>;
@group(0) @binding(8) var<storage, read> bins: array<u32>;
@group(0) @binding(11) var<storage, read_write> merged: array<vec4<f32>>;

fn table_key(at: u32) -> u32 { return keys[at]; }
fn table_value(at: u32) -> u32 { return values[at]; }

// 上一级在 `x` 处、粗方向 `cell` 的平均光：只对存在的探针做三线性。
fn farther(x: vec3<f32>, cell: vec2<u32>) -> vec4<f32> {
    let up = LEVEL + 1u;
    let p = x / spacing(up) - 0.5;
    let base = vec3<i32>(floor(p));
    let f = p - floor(p);
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, (i >> 2u) & 1u);
        let index = find(up, base + vec3<i32>(o));
        if (index == NONE) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec3<u32>(1u));
        let weight = w.x * w.y * w.z + 1e-4;
        let start = up * BINS + index * dirs(up);
        for (var k = 0u; k < 4u; k++) {
            let child = cell * 2u + vec2<u32>(k & 1u, k >> 1u);
            let v = merged[start + child.y * grid_of(up).x + child.x];
            sum += vec4<f32>(v.rgb, 1.0) * weight * v.a;
        }
    }
    if (sum.a > 0.0) {
        return vec4<f32>(sum.rgb / sum.a, 1.0);
    }
    return vec4<f32>(0.0);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = dirs(LEVEL);
    let probe = id.x / n;
    let dir = id.x % n;
    let at = LEVEL * BINS + id.x;
    let info = probes[first_probe(LEVEL) + probe];
    if (info.w == 0) {
        return;
    }
    let count = bins[at * 4u + 3u] & 0xffffu;
    let passed = bins[at * 4u + 3u] >> 16u;
    var own = vec3<f32>(0.0);
    var through = 1.0;
    if (count > 0u) {
        let raw = vec3<u32>(bins[at * 4u], bins[at * 4u + 1u], bins[at * 4u + 2u]);
        own = vec3<f32>(raw) / 256.0 / f32(count);
        through = f32(passed) / f32(count);
    }
    var far = vec4<f32>(0.0);
    if (LEVEL + 1u < CASCADES) {
        let g = grid_of(LEVEL);
        let x = (vec3<f32>(info.xyz) + 0.5) * spacing(LEVEL);
        far = farther(x, vec2<u32>(dir % g.x, dir / g.x));
    }
    let known = max(f32(count > 0u), far.a);
    merged[at] = vec4<f32>(own + through * far.rgb, known);
}

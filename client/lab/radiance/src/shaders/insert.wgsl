// 第一步：为每个有表面的采样像素，登记各级最近的探针。
@group(0) @binding(2) var<storage, read_write> keys: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> values: array<u32>;
@group(0) @binding(4) var<storage, read_write> counters: array<atomic<u32>, 4>;
@group(0) @binding(5) var<storage, read_write> probes: array<vec4<i32>>;

fn insert(c: u32, v: vec3<i32>) {
    let key = probe_key(v);
    var slot = home(key);
    for (var i = 0u; i < 24u; i++) {
        let at = c * TABLE + slot;
        let got = atomicCompareExchangeWeak(&keys[at], 0u, key);
        if (got.exchanged) {
            let index = atomicAdd(&counters[c], 1u);
            if (index < capacity(c)) {
                values[at] = index;
                probes[first_probe(c) + index] = vec4<i32>(v, 1);
            } else {
                values[at] = NONE;
            }
            return;
        }
        if (got.old_value == key) {
            return;
        }
        if (got.old_value != 0u) {
            slot = (slot + 1u) & (TABLE - 1u);
        }
    }
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.xy * 2u + vec2<u32>(u.frame & 1u, (u.frame >> 1u) & 1u);
    if (any(p >= u.size)) {
        return;
    }
    let s = surface(vec2<i32>(p));
    if (!s.found) {
        return;
    }
    let x = s.at + s.normal * 0.5;
    for (var c = 0u; c < CASCADES; c++) {
        insert(c, vec3<i32>(floor(x / spacing(c))));
    }
}

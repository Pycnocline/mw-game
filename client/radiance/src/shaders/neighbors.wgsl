// 合并前的准备：每个探针在上一级的八个邻居只查一次表，各方向合并时直接用下标。
@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> values: array<u32>;
@group(0) @binding(5) var<storage, read> probes: array<vec4<i32>>;
@group(0) @binding(16) var<storage, read_write> near: array<u32>;

override LEVEL: u32 = 0u;

fn table_key(at: u32) -> u32 { return keys[at]; }
fn table_value(at: u32) -> u32 { return values[at]; }

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let probe = first_probe(LEVEL) + id.x;
    if (id.x >= capacity(LEVEL)) {
        return;
    }
    let info = probes[probe];
    if (info.w == 0) {
        return;
    }
    let up = LEVEL + 1u;
    let x = (vec3<f32>(info.xyz) + 0.5) * spacing(LEVEL);
    let base = vec3<i32>(floor(x / spacing(up) - 0.5));
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, (i >> 2u) & 1u);
        near[probe * 8u + i] = find(up, base + vec3<i32>(o));
    }
}

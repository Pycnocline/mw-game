// 按本帧实际登记的探针数写出后面几步的派发大小。
@group(0) @binding(4) var<storage, read_write> counters: array<atomic<u32>, 4>;
@group(0) @binding(17) var<storage, read_write> args: array<u32>;

fn put(slot: u32, items: u32) {
    args[slot * 3u] = (items + 63u) / 64u;
    args[slot * 3u + 1u] = 1u;
    args[slot * 3u + 2u] = 1u;
}

@compute @workgroup_size(1)
fn main() {
    var n: array<u32, 3>;
    for (var c = 0u; c < CASCADES; c++) {
        n[c] = min(atomicLoad(&counters[c]), capacity(c));
        // 第 0～2 项：各级合并，一个方向格一个任务。
        put(c, n[c] * dirs(c));
    }
    // 第 3、4 项：查邻居；第 5 项：受光。
    put(3u, n[0]);
    put(4u, n[1]);
    put(5u, n[0]);
}

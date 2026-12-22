// 在体素网格里沿射线步进；空区块和区块里空的 4×4×4 小块一步跨过。
struct Slot { chunk: vec3<i32>, filled: i32, mask: vec4<u32> }
@group(0) @binding(6) var<storage, read> slots: array<Slot>;
@group(0) @binding(7) var<storage, read> cells: array<u32>;
@group(0) @binding(18) var<storage, read> materials: array<vec4<u32>>;

const SPAN = vec3<i32>(16, 8, 16);

fn slot_of(chunk: vec3<i32>) -> i32 {
    let w = ((chunk % SPAN) + SPAN) % SPAN;
    return w.x + w.z * SPAN.x + w.y * SPAN.x * SPAN.z;
}

fn cell_at(v: vec3<i32>) -> u32 {
    let chunk = v >> vec3<u32>(4u);
    let slot = slot_of(chunk);
    let held = slots[slot];
    if (held.filled == 0 || any(held.chunk != chunk)) {
        return 0u;
    }
    let l = v & vec3<i32>(15);
    return cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
}

// 低 16 位是材质编号，0 是空气；更高的位是光照，不能拿整格是否为 0 判断。
// 24 位是树叶，这里当空气，不挡光。
fn solid(cell: u32) -> bool { return (cell & 0xffffu) != 0u && (cell & 0x1000000u) == 0u; }
fn emission(cell: u32) -> u32 { return (materials[cell & 0xffffu].x >> 24u) & 15u; }

fn block_filled(slot: i32, v: vec3<i32>) -> bool {
    let b = vec3<u32>(v & vec3<i32>(15)) >> vec3<u32>(2u);
    let bit = b.x + b.z * 4u + b.y * 16u;
    return (slots[slot].mask[bit >> 5u] & (1u << (bit & 31u))) != 0u;
}

struct Hit { t: f32, cell: u32, normal: vec3<f32> }

fn march(origin: vec3<f32>, d: vec3<f32>, limit: f32) -> Hit {
    let dir = select(d, vec3<f32>(1e-5), abs(d) < vec3<f32>(1e-5));
    let inv = 1.0 / dir;
    let ahead = vec3<f32>(dir > vec3<f32>(0.0));
    var t = 0.0;
    var normal = vec3<f32>(0.0);
    for (var i = 0u; i < 96u; i++) {
        let p = origin + dir * (t + 0.001);
        let v = vec3<i32>(floor(p));
        let chunk = v >> vec3<u32>(4u);
        let slot = slot_of(chunk);
        var size = 1.0;
        if (slots[slot].filled == 0 || any(slots[slot].chunk != chunk)) {
            size = 16.0;
        } else if (!block_filled(slot, v)) {
            size = 4.0;
        } else {
            let cell = cell_at(v);
            if (solid(cell)) {
                return Hit(t, cell, normal);
            }
        }
        let exit = (floor(p / size) + ahead) * size;
        let each = (exit - origin) * inv;
        t = min(each.x, min(each.y, each.z));
        normal = -sign(dir) * vec3<f32>(each <= vec3<f32>(t));
        if (t > limit) {
            break;
        }
    }
    return Hit(limit * 2.0, 0u, vec3<f32>(0.0));
}

fn albedo(cell: u32) -> vec3<f32> {
    let c = unpack4x8unorm(materials[cell & 0xffffu].x).rgb;
    return pow(c, vec3<f32>(2.2));
}

// 在体素网格里沿射线步进；整块为空的区块一步跨过。
@group(0) @binding(6) var<storage, read> tags: array<vec4<i32>>;
@group(0) @binding(7) var<storage, read> cells: array<u32>;

const SPAN = vec3<i32>(16, 8, 16);

fn slot_of(chunk: vec3<i32>) -> i32 {
    let w = ((chunk % SPAN) + SPAN) % SPAN;
    return w.x + w.z * SPAN.x + w.y * SPAN.x * SPAN.z;
}

fn cell_at(v: vec3<i32>) -> u32 {
    let chunk = v >> vec3<u32>(4u);
    let slot = slot_of(chunk);
    let tag = tags[slot];
    if (tag.w == 0 || any(tag.xyz != chunk)) {
        return 0u;
    }
    let l = v & vec3<i32>(15);
    return cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
}

// 第 15 位是占用位；更高的位存别的信息，不能拿整格是否为 0 判断。
fn solid(cell: u32) -> bool { return (cell & 0x8000u) != 0u; }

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
        let tag = tags[slot_of(chunk)];
        var size = 1.0;
        if (tag.w == 0 || any(tag.xyz != chunk)) {
            size = 16.0;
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
    let c = vec3<f32>(vec3<u32>(cell & 31u, (cell >> 5u) & 31u, (cell >> 10u) & 31u)) / 31.0;
    return pow(c, vec3<f32>(2.2));
}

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
// 25 位是灯笼、火把这类小灯，光照得过去。
fn solid(cell: u32) -> bool { return (cell & 0xffffu) != 0u && (cell & 0x2000000u) == 0u; }

// 这个区块的内容写进来了没有。刚加载、还在排队的区块，槽位里留着别的区块的旧内容。
fn written(chunk: vec3<i32>) -> bool {
    let held = slots[slot_of(chunk)];
    return all(held.chunk == chunk) && held.mask.z == 0u;
}

// 一格空气里的天光和方块光，0 到 1。没有数据的地方按全黑算，宁可少一点光也不漏光。
fn light_in(v: vec3<i32>) -> vec2<f32> {
    let chunk = v >> vec3<u32>(4u);
    if (!written(chunk)) {
        return vec2<f32>(0.0);
    }
    let l = v & vec3<i32>(15);
    let cell = cells[slot_of(chunk) * 4096 + l.x + l.z * 16 + l.y * 256];
    return vec2<f32>(f32((cell >> 16u) & 15u), f32((cell >> 20u) & 15u)) / 15.0;
}

fn block_filled(slot: i32, v: vec3<i32>) -> bool {
    let b = vec3<u32>(v & vec3<i32>(15)) >> vec3<u32>(2u);
    let bit = b.x + b.z * 4u + b.y * 16u;
    return (slots[slot].mask[bit >> 5u] & (1u << (bit & 31u))) != 0u;
}

// 盒子拼成的方块（台阶、栅栏、管道），和打光着色器的 `shape_hit` 是同一套格式。
fn shaped(cell: u32) -> bool { return (cell & 0x3000000u) == 0x3000000u; }

// xyz 是碰到的面朝哪边，w 是距离，没碰到时小于 0。`o` 是起点相对这一格的角。
fn shape_hit(cell: u32, o: vec3<f32>, inv: vec3<f32>) -> vec4<f32> {
    var best = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    let place = materials[cell & 0xffffu].y;
    let five = vec3<u32>(0u, 5u, 10u);
    for (var k = 0u; k < 16u; k++) {
        if (k >= (place >> 16u)) {
            break;
        }
        let part = materials[(place & 0xffffu) + k];
        let arm = (part.y >> 12u) & 7u;
        if (arm > 0u && ((cell >> (25u + arm)) & 1u) == 0u) {
            continue;
        }
        let low = vec3<f32>((vec3(part.x) >> five) & vec3(31u)) / 32.0;
        let high = vec3<f32>(((vec3(part.x) >> (five + 15u)) & vec3(31u)) + 1u) / 32.0;
        let a = (low - o) * inv;
        let b = (high - o) * inv;
        let enter = min(a, b);
        let leave = max(a, b);
        let t = max(enter.x, max(enter.y, enter.z));
        if (t <= 0.0 || t > min(leave.x, min(leave.y, leave.z)) || (best.w >= 0.0 && t >= best.w)) {
            continue;
        }
        var side = vec3<f32>(0.0, 0.0, -sign(inv.z));
        if (enter.x == t) {
            side = vec3<f32>(-sign(inv.x), 0.0, 0.0);
        } else if (enter.y == t) {
            side = vec3<f32>(0.0, -sign(inv.y), 0.0);
        }
        best = vec4<f32>(side, t);
    }
    return best;
}

// `t` 不超过射线长度才算碰到，见 `struck`。
struct Hit { t: f32, cell: u32, normal: vec3<f32> }

fn struck(hit: Hit) -> bool { return (hit.cell & 0xffffu) != 0u; }

fn march(origin: vec3<f32>, d: vec3<f32>, limit: f32) -> Hit {
    let dir = select(d, vec3<f32>(1e-5), abs(d) < vec3<f32>(1e-5));
    let inv = 1.0 / dir;
    let ahead = vec3<f32>(dir > vec3<f32>(0.0));
    var t = 0.0;
    var normal = vec3<f32>(0.0);
    for (var i = 0u; i < 256u; i++) {
        if (i >= u.limits.y) {
            break;
        }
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
            if (shaped(cell)) {
                let part = shape_hit(cell, origin - vec3<f32>(v), inv);
                if (part.w >= 0.0) {
                    return Hit(part.w, cell, part.xyz);
                }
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

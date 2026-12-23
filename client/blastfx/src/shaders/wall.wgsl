// 每格被不被方块占着，从体素网格里查。写进去的是四周通气面数的倒数，0 表示这一格是实的。
struct Slot { chunk: vec4<i32>, mask: vec4<u32> }
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var<storage, read> slots: array<Slot>;
@group(0) @binding(2) var<storage, read> cells: array<u32>;
@group(0) @binding(3) var wall_out: texture_storage_3d<r32float, write>;

fn solid(c: vec3<i32>) -> bool {
    let local = (vec3<f32>(c) + 0.5) * s.main.x;
    // 刚炸开的地方网格还没跟上，先当成空的。
    for (var i = 0; i < s.corner.w; i++) {
        if distance(local, s.holes[i].xyz) < s.holes[i].w { return false; }
    }
    let p = s.corner.xyz + vec3<i32>(floor(local));
    let chunk = p >> vec3(4u);
    let q = chunk & vec3(15, 7, 15);
    let k = u32(q.x + q.z * 16 + q.y * 256);
    if any(slots[k].chunk.xyz != chunk) || slots[k].chunk.w == 0 || slots[k].mask.z == 1u { return false; }
    let r = p & vec3(15);
    let v = cells[k * 4096u + u32(r.x + r.z * 16 + r.y * 256)];
    // 火把、栅栏这类不满一格的不挡气流。
    return (v & 0xffffu) != 0u && (v & (1u << 25u)) == 0u;
}

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    var open = 0.;
    if !solid(c) {
        for (var k = 0; k < 6; k++) {
            var d = vec3(0);
            d[k / 2] = select(-1, 1, (k & 1) == 1);
            let n = c + d;
            let shut = n.y < 0 || (inside(n) && solid(n));
            open += select(1., 0., shut);
        }
        open = 1. / max(open, 1.);
    }
    textureStore(wall_out, c, vec4(open, 0., 0., 0.));
}

// 第二步：每个采样像素从表面发一条射线，按命中距离分摊到各级探针的方向格里。
@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> values: array<u32>;
@group(0) @binding(8) var<storage, read_write> bins: array<atomic<u32>>;
@group(0) @binding(9) var<storage, read> previous: array<u32>;
@group(0) @binding(10) var<storage, read> was: array<vec4<f32>>;

const FIXED = 256.0;

fn table_key(at: u32) -> u32 { return keys[at]; }
fn table_value(at: u32) -> u32 { return values[at]; }

// 上一帧的第 0 级探针给命中点补上再次反弹的光。
fn bounced(x: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let v = vec3<i32>(floor(x + normal * 0.5));
    let key = probe_key(v);
    var slot = home(key);
    for (var i = 0u; i < 24u; i++) {
        let got = previous[slot];
        if (got == key) {
            let index = previous[TABLE + slot];
            if (index == NONE) {
                break;
            }
            return was[index * 6u + face_of(normal)].rgb;
        }
        if (got == 0u) {
            break;
        }
        slot = (slot + 1u) & (TABLE - 1u);
    }
    return vec3<f32>(0.0);
}

fn face_of(n: vec3<f32>) -> u32 {
    if (abs(n.x) > 0.5) { return select(1u, 0u, n.x > 0.0); }
    if (abs(n.y) > 0.5) { return select(3u, 2u, n.y > 0.0); }
    return select(5u, 4u, n.z > 0.0);
}

fn radiance(at: vec3<f32>, hit: Hit) -> vec3<f32> {
    let color = albedo(hit.cell);
    let glow = f32(emission(hit.cell)) / 15.0;
    let facing = max(0.0, dot(hit.normal, u.sun.xyz));
    var direct = vec3<f32>(0.0);
    if (u.sun.w > 0.0 && facing > 0.0) {
        let shadow = march(at + hit.normal * 0.01, u.sun.xyz, 32.0);
        if (!solid(shadow.cell)) {
            direct = u.sun_color.rgb * facing;
        }
    }
    // 最高档的打光已经按方块光算了灯的直射，这里再加就重复了。
    let lamp = select(color * glow * 4.0, vec3<f32>(0.0), u.sun_color.a > 0.5);
    return color * (direct + bounced(at, hit.normal)) + lamp;
}

fn hash(v: u32) -> f32 {
    var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return f32((x >> 22u) ^ x) / 4294967295.0;
}

fn deposit(c: u32, x: vec3<f32>, dir: vec3<f32>, light: vec3<f32>, passed: bool) {
    let index = find(c, vec3<i32>(floor(x / spacing(c))));
    if (index == NONE) {
        return;
    }
    let at = (c * BINS + index * dirs(c) + bin_of(c, dir)) * 4u;
    let q = vec3<u32>(min(light, vec3<f32>(16.0)) * FIXED + 0.5);
    atomicAdd(&bins[at], q.x);
    atomicAdd(&bins[at + 1u], q.y);
    atomicAdd(&bins[at + 2u], q.z);
    // 低 16 位是条数，高 16 位是穿过本级的条数。
    atomicAdd(&bins[at + 3u], 1u | (u32(passed) << 16u));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    // 射线数有固定预算：分辨率越高，每条射线管的像素块越大，各帧轮流取块内不同像素。
    let s2 = u.stride;
    let turn = u.frame % (s2 * s2);
    let p = id.xy * s2 + vec2<u32>(turn % s2, turn / s2);
    if (any(p >= u.size)) {
        return;
    }
    let s = surface(vec2<i32>(p));
    if (!s.found) {
        return;
    }
    let seed = p.x + p.y * u.size.x + (u.frame % 1024u) * u.size.x * u.size.y;
    let y = 1.0 - 2.0 * hash(seed);
    let phi = hash(seed ^ 0x5bd1e995u) * 6.2831853;
    let r = sqrt(max(0.0, 1.0 - y * y));
    var dir = vec3<f32>(r * cos(phi), y, r * sin(phi));
    if (dot(dir, s.normal) < 0.0) {
        dir = -dir;
    }
    let origin = s.at + s.normal * 0.02;
    let hit = march(origin, dir, reach(2u));
    var band = 2u;
    var light = vec3<f32>(0.0);
    if (solid(hit.cell)) {
        light = radiance(origin + dir * hit.t, hit);
        band = select(select(2u, 1u, hit.t <= reach(1u)), 0u, hit.t <= reach(0u));
    }
    let x = s.at + s.normal * 0.5;
    for (var c = 0u; c < band; c++) {
        deposit(c, x, dir, vec3<f32>(0.0), true);
    }
    deposit(band, x, dir, light, false);
}

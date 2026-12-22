// 第二步：每个采样像素从表面发一条射线，按命中距离分摊到各级探针的方向格里。
@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> values: array<u32>;
@group(0) @binding(8) var<storage, read_write> bins: array<atomic<u32>>;
@group(0) @binding(9) var<storage, read> previous: array<u32>;
@group(0) @binding(10) var<storage, read> was: array<vec4<f32>>;

const FIXED = 256.0;

fn table_key(at: u32) -> u32 { return keys[at]; }
fn table_value(at: u32) -> u32 { return values[at]; }

// 命中点收到的天光和再次反弹的光，取上一帧的第 0 级探针；那里没有探针时按格子的天光等级 `sky` 算。
fn bounced(x: vec3<f32>, normal: vec3<f32>, sky: f32) -> vec3<f32> {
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
    return sky_on(normal) * sky * sky;
}

fn face_of(n: vec3<f32>) -> u32 {
    if (abs(n.x) > 0.5) { return select(1u, 0u, n.x > 0.0); }
    if (abs(n.y) > 0.5) { return select(3u, 2u, n.y > 0.0); }
    return select(5u, 4u, n.z > 0.0);
}

// 灯光，和打光着色器的 `lamp_light` 是同一条公式。
fn lamp_light(block: f32) -> vec3<f32> {
    let away = (1.0 - block) * 15.0;
    let near = smoothstep(0.0, 0.2, block) / (1.0 + 0.6 * away * away);
    return vec3<f32>(0.72, 0.38, 0.155) * vec3<f32>(near, near * mix(0.75, 1.0, near), near * mix(0.5, 1.0, near));
}

// 射线什么也没碰到：看见的是天。走到头的那一格天光越弱，说明再往前越可能被挡住。
// 走出了有数据的范围时，按出发那一格算。
fn open_sky(from_cell: vec3<i32>, end: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let there = vec3<i32>(floor(end));
    let sky = light_in(select(from_cell, there, written(there >> vec3<u32>(4u)))).x;
    return sky_from(dir) * sky * sky;
}

// 射线碰到的面往回照多亮：它收到的阳光、天光、灯光和上一帧弹来的光，乘上它自己的颜色。
// 发光的方块不算自己发的光：那是直射，打光时已经逐盏算过。
fn radiance(at: vec3<f32>, hit: Hit) -> vec3<f32> {
    var lit = light_in(vec3<i32>(floor(at + hit.normal * 0.5)));
    // 台阶一类挡光的方块自己那格是黑的，从格子中间的面往外走一整格才出得去。
    if (shaped(hit.cell) && all(lit == vec2<f32>(0.0))) {
        lit = light_in(vec3<i32>(floor(at + hit.normal)));
    }
    var light = lamp_light(lit.y) + bounced(at, hit.normal, lit.x);
    let facing = dot(hit.normal, u.sun.xyz);
    // 天光传不到的地方太阳也照不到，和打光时一样。
    let open = smoothstep(0.35, 0.95, lit.x);
    if (u.sun.w > 0.0 && facing > 0.0 && open > 0.0) {
        let shadow = march(at + hit.normal * 0.01, u.sun.xyz, 32.0);
        if (!struck(shadow)) {
            light += u.sun_color.rgb * facing * open;
        }
    }
    return albedo(hit.cell) * light;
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
    if (!struck(hit)) {
        light = open_sky(vec3<i32>(floor(s.at + s.normal * 0.5)), origin + dir * reach(2u), dir);
    } else {
        light = radiance(origin + dir * hit.t, hit);
        band = select(select(2u, 1u, hit.t <= reach(1u)), 0u, hit.t <= reach(0u));
    }
    let x = s.at + s.normal * 0.5;
    for (var c = 0u; c < band; c++) {
        deposit(c, x, dir, vec3<f32>(0.0), true);
    }
    deposit(band, x, dir, light, false);
}

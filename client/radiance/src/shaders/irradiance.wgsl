// 第四步：每个第 0 级探针折成六个轴向的受光，再和上一帧混合。
// 有的方向格这一帧没有射线。直接平均会随缺了哪几格忽明忽暗，所以先减去按格子天光等级
// 估的天光，平均完再加回来：露天处差值为零，缺几格都不影响。
@group(0) @binding(5) var<storage, read> probes: array<vec4<i32>>;
@group(0) @binding(9) var<storage, read> previous: array<u32>;
@group(0) @binding(10) var<storage, read> was: array<vec4<f32>>;
@group(0) @binding(11) var<storage, read> merged: array<vec4<f32>>;
@group(0) @binding(12) var<storage, read_write> lit: array<vec4<f32>>;

const BLEND = 0.1;

// 一个方向格里的平均天光。
fn flat_sky(d: u32) -> vec3<f32> {
    let cell = vec2<u32>(d % 8u, d / 8u) * 2u;
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        sum += sky_from(direction(1u, cell + vec2<u32>(k & 1u, k >> 1u)));
    }
    return sum * 0.25;
}

fn before(v: vec3<i32>) -> u32 {
    let key = probe_key(v);
    var slot = home(key);
    for (var i = 0u; i < 24u; i++) {
        if (previous[slot] == key) {
            return previous[TABLE + slot];
        }
        if (previous[slot] == 0u) {
            break;
        }
        slot = (slot + 1u) & (TABLE - 1u);
    }
    return NONE;
}

fn axis(f: u32) -> vec3<f32> {
    let toward = select(-1.0, 1.0, (f & 1u) == 0u);
    return toward * vec3<f32>(vec3<u32>(f / 2u) == vec3<u32>(0u, 1u, 2u));
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let probe = id.x;
    let info = probes[probe];
    if (info.w == 0) {
        return;
    }
    let level = light_in(info.xyz).x;
    var sum: array<vec4<f32>, 6>;
    for (var d = 0u; d < 32u; d++) {
        let v = merged[probe * 32u + d];
        let extra = v.rgb - flat_sky(d) * level * level;
        let dir = direction(0u, vec2<u32>(d % 8u, d / 8u));
        for (var f = 0u; f < 6u; f++) {
            let toward = select(-1.0, 1.0, (f & 1u) == 0u);
            let w = max(0.0, dir[f / 2u] * toward) * v.a;
            sum[f] += vec4<f32>(extra * w, w);
        }
    }
    let old = before(info.xyz);
    for (var f = 0u; f < 6u; f++) {
        var light = vec3<f32>(0.0);
        if (sum[f].a > 0.0) {
            light = max(sum[f].rgb / sum[f].a + sky_on(axis(f)) * level * level, vec3<f32>(0.0));
        }
        if (old != NONE) {
            // 这一帧没有射线落到这个朝向时沿用旧值。
            let blend = select(0.0, BLEND, sum[f].a > 0.0);
            light = mix(was[old * 6u + f].rgb, light, blend);
        }
        lit[probe * 6u + f] = vec4<f32>(light, 1.0);
    }
}

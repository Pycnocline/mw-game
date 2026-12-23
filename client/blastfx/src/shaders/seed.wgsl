// 注入新的爆炸、扬尘和拖烟；要换格子大小时顺带把旧场搬过来。
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var<storage, read> sources: array<Source>;
@group(0) @binding(2) var wall: texture_3d<f32>;
@group(0) @binding(3) var vel: texture_3d<f32>;
@group(0) @binding(4) var mat: texture_3d<f32>;
@group(0) @binding(5) var clamped: sampler;
@group(0) @binding(6) var vel_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(7) var mat_out: texture_storage_3d<rgba16float, write>;

const BURST = 1.;
const DUST = 2.;

fn tail(d: f32) -> f32 { return clamp(1. - d, 0., 1.); }

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    let here = vec3<f32>(c) + 0.5;
    var v = vec4(0.);
    var m = vec4(0.);
    let was = here * s.remap.w + s.remap.xyz;
    if all(was >= vec3(0.)) && all(was < SIZE) {
        v = textureSampleLevel(vel, clamped, was / SIZE, 0.);
        m = textureSampleLevel(mat, clamped, was / SIZE, 0.);
    }
    if textureLoad(wall, c, 0).r > 0. {
        for (var i = 0; i < i32(s.main.z); i++) {
            let o = sources[i];
            let away = here - o.at.xyz;
            let r = o.at.w;
            let d = length(away) / r;
            if d > 1.8 { continue; }
            let out = away / max(length(away), 1e-3);
            let turn = o.how.w;
            if o.how.x == BURST {
                if d <= 1. {
                    // 各个方向胀得不一样快，火球才不是一个正圆。
                    let a = sin(out.x * 3.1 + turn) * sin(out.z * 2.7 + turn * 1.7);
                    let b = sin(out.y * 4.3 + out.x * 2. + turn * 0.6);
                    let uneven = max(1. + 0.55 * a + 0.35 * b, 0.15);
                    v.w = min(v.w + o.how.y * (1.2 - d) * uneven, s.more.w);
                    m = vec4(max(m.x, 1.25), min(m.y + 0.8, 1.6), m.z, max(m.w, 1.));
                }
                // 几股火舌先冲出去，拖出不规则的边。
                for (var k = 0; k < 7; k++) {
                    let a = turn * 5.3 + f32(k) * 2.399;
                    let up = 0.05 + 0.85 * (sin(turn * 3.1 + f32(k) * 1.71) * 0.5 + 0.5);
                    let way = normalize(vec3(cos(a), up, sin(a)));
                    let far = distance(away, way * r * 0.8) / max(r * 0.5, 1.5);
                    if far > 1. { continue; }
                    let fast = s.more.z * (0.6 + 0.8 * (sin(a * 7.7) * 0.5 + 0.5));
                    v += vec4(way * fast * (1. - far * 0.6), 0.);
                    m.x = 1.25;
                    m.y = max(m.y, 0.9);
                }
            } else if o.how.x == DUST && d <= 1. {
                // 只在贴着地面的地方扬起来，一簇一簇的，不是一个整齐的圈。
                var ground = false;
                for (var k = 1; k <= 5; k++) {
                    let below = c - vec3(0, k, 0);
                    ground = ground || (below.y >= 0 && textureLoad(wall, below, 0).r == 0.);
                }
                if !ground { continue; }
                let q = here / r * 9. + turn;
                let lump = sin(q.x + sin(q.z * 1.3)) * cos(q.z + cos(q.x * 0.9));
                let k = (1. - d * d) * (0.65 + 0.5 * lump);
                m.z = min(m.z + o.how.y * k, 1.4);
                v += vec4(vec3(out.x, 0.3, out.z) * o.how.z * k, 0.);
            }
        }
    }
    textureStore(vel_out, c, v);
    textureStore(mat_out, c, max(m, vec4(0.)));
}

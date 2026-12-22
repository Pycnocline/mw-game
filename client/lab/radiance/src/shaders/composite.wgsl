// 第五步：按表面点对周围探针插值，乘上该处方块的反照率叠到画面上。
@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> values: array<u32>;
@group(0) @binding(12) var<storage, read> lit: array<vec4<f32>>;

fn table_key(at: u32) -> u32 { return keys[at]; }
fn table_value(at: u32) -> u32 { return values[at]; }

override LINEAR: bool = false;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn add(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let s = surface(vec2<i32>(at.xy));
    if (!s.found) {
        discard;
    }
    let cell = cell_at(vec3<i32>(floor(s.at - s.normal * 0.5)));
    // 空气没有反照率；发光方块自己已经够亮，不再往上叠。
    if (cell == 0u || ((cell >> 16u) & 15u) != 0u) {
        discard;
    }
    let p = s.at + s.normal * 0.5 - 0.5;
    let base = vec3<i32>(floor(p));
    let f = p - floor(p);
    var face = select(5u, 4u, s.normal.z > 0.0);
    if (abs(s.normal.x) > 0.5) { face = select(1u, 0u, s.normal.x > 0.0); }
    if (abs(s.normal.y) > 0.5) { face = select(3u, 2u, s.normal.y > 0.0); }
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, (i >> 2u) & 1u);
        let index = find(0u, base + vec3<i32>(o));
        if (index == NONE) {
            continue;
        }
        let w = select(1.0 - f, f, o == vec3<u32>(1u));
        let weight = w.x * w.y * w.z + 1e-4;
        sum += vec4<f32>(lit[index * 6u + face].rgb * weight, weight);
    }
    if (sum.a <= 0.0) {
        discard;
    }
    let fade = 1.0 - smoothstep(RANGE * 0.75, RANGE, distance(s.at, u.eye.xyz));
    let light = albedo(cell) * sum.rgb / sum.a * fade;
    // 线性画面直接加光量；显示编码的画面先把叠加量也编码，再用滤色混合避免过曝。
    if (LINEAR) {
        return vec4<f32>(light * 0.4, 0.0);
    }
    return vec4<f32>(pow(min(light, vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2)) * 0.6, 0.0);
}

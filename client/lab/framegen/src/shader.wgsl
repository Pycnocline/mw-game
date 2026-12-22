// 按运动外推一帧，步骤见 lib.rs。
struct Params {
    render: vec2<u32>,
    display: vec2<f32>,
    ahead: f32,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var motion: texture_2d<f32>;
// 落点上最近的深度，按位取反后存；零表示没有像素落到这里，越大越近。
@group(0) @binding(3) var<storage, read_write> depths: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> motions: array<atomic<u32>>;

struct Landing {
    index: u32,
    key: u32,
    motion: vec2<f32>,
    inside: bool,
}

fn landing(at: vec2<u32>) -> Landing {
    let m = textureLoad(motion, at, 0).xy;
    let to = floor(vec2<f32>(at) + 0.5 - p.ahead * m * vec2<f32>(p.render));
    let inside = all(to >= vec2(0.)) && all(to < vec2<f32>(p.render));
    let cell = vec2<u32>(max(to, vec2(0.)));
    let key = ~bitcast<u32>(clamp(textureLoad(depth, at, 0), 0., 1.));
    return Landing(cell.y * p.render.x + cell.x, key, m, inside);
}

@compute @workgroup_size(8, 8) fn land(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= p.render) { return; }
    let l = landing(id.xy);
    if l.inside { atomicMax(&depths[l.index], l.key); }
}

@compute @workgroup_size(8, 8) fn claim(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= p.render) { return; }
    let l = landing(id.xy);
    if l.inside && atomicLoad(&depths[l.index]) == l.key {
        atomicStore(&motions[l.index], pack2x16float(l.motion));
    }
}

@group(0) @binding(3) var<storage, read> landed: array<u32>;
@group(0) @binding(4) var<storage, read> moved: array<u32>;
@group(0) @binding(5) var color: texture_2d<f32>;
@group(0) @binding(6) var smooth_sampler: sampler;

// 找背景时最远看这么多像素，每圈加倍。
const RINGS = 8u;

@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    let q = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return vec4(q, 0., 1.);
}

fn slot(c: vec2<i32>) -> u32 {
    if any(c < vec2(0)) || any(c >= vec2<i32>(p.render)) { return 0xffffffffu; }
    return u32(c.y) * p.render.x + u32(c.x);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = at.xy / p.display;
    let size = vec2<f32>(p.render);
    let here = min(vec2<i32>(uv * size), vec2<i32>(p.render) - 1);
    var base = uv;
    var index = slot(here);
    if landed[index] == 0u {
        // 刚露出来的地方：由近到远一圈圈找，取最先碰到的那圈里最远的表面，延伸它的颜色。
        var farthest = 0xffffffffu;
        var reach = 1;
        for (var ring = 0u; ring < RINGS && farthest == 0xffffffffu; ring++) {
            for (var y = -1; y <= 1; y++) {
                for (var x = -1; x <= 1; x++) {
                    let i = slot(here + vec2(x, y) * reach);
                    if i == 0xffffffffu { continue; }
                    let key = landed[i];
                    if key != 0u && key < farthest {
                        farthest = key;
                        index = i;
                        base = (vec2<f32>(here + vec2(x, y) * reach) + 0.5) / size;
                    }
                }
            }
            reach *= 2;
        }
        if farthest == 0xffffffffu { return textureSampleLevel(color, smooth_sampler, uv, 0.); }
    }
    let shift = p.ahead * unpack2x16float(moved[index]);
    // 从画面外进来的内容没有颜色可取，延伸边缘；按本像素的位置算，条纹才连续。
    let beyond = uv + shift;
    if any(beyond < vec2(0.)) || any(beyond > vec2(1.)) { base = uv; }
    let source = base + shift;
    return textureSampleLevel(color, smooth_sampler, source, 0.);
}

// Baseline tier: vertex light, ambient occlusion, fog. World space is Y up.
// A shader pack replaces this file; the entry points and bindings below are
// the contract (see pack.rs).
// 草叶和液面摆动的空间频率：约 0.9、0.8、0.7、0.5，取成每 4096 格整数个周期，换渲染原点时不跳。
const WAVES = vec4(587., 521., 456., 326.) * (6.28318530718 / 4096.);
struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,    // xyz eye, w seconds
    sun: vec4<f32>,         // xyz direction to the sun, w daylight 0..1
    fog: vec4<f32>,         // rgb fog colour, w unused
    range: vec4<f32>,       // x fog start, y fog end, z 1 when target is sRGB, w mip bias
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    light_vp: mat4x4<f32>,  // the shadow fields are for tiers with a sun map
    shadow: vec4<f32>,
    far_vp: mat4x4<f32>,
    far: vec4<f32>,
    // view_proj about the eye: multiply positions minus the eye. Depth stays
    // exact thousands of blocks from the world origin.
    eye_proj: mat4x4<f32>,
    inv_eye_proj: mat4x4<f32>,
    held: vec4<f32>,  // xyz 手里亮着的东西，w 亮度 0..1
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tiles: texture_2d_array<f32>;
@group(1) @binding(1) var tile_sampler: sampler;
@group(1) @binding(4) var tiles_more: texture_2d_array<f32>;

// 层号到 2048 换到第二页。层号整个三角形都一样，分支里取样的导数仍然对。
const PAGE: u32 = 2048u;
fn tile_color(uv: vec2<f32>, tile: u32) -> vec4<f32> {
    if tile >= PAGE { return textureSampleBias(tiles_more, tile_sampler, uv, tile - PAGE, g.range.w); }
    return textureSampleBias(tiles, tile_sampler, uv, tile, g.range.w);
}
// One chunk origin per draw, indexed by the draw's first instance.
@group(2) @binding(0) var<storage, read> origins: array<vec4<f32>>;
// Where the grid these chunks belong to sits in the world, this frame and the
// last. The identity for the still world.
struct Space { now: mat4x4<f32>, was: mat4x4<f32>, ring: vec4<f32> }
@group(2) @binding(7) var<uniform> space: Space;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) a: vec4<u32>, // normal, u, v, ao | flags << 2
    @location(2) l: vec4<u32>, // tile low, tile high, block light, sky light
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) light: vec2<f32>,
    @location(3) shade: f32,
    @location(4) dist: f32,
    @location(5) water: vec3<f32>,
    @location(6) world: vec3<f32>,
    @location(7) @interpolate(flat) flags: u32,
    @location(8) @interpolate(flat) hurt: f32,
}

const FACE_SHADE = array<f32, 6>(0.78, 0.78, 1.0, 0.55, 0.66, 0.66);
const AO_SHADE = array<f32, 4>(1.0, 0.8, 0.62, 0.45);
// Flags 16|32: water tone of the biome (plain, tropical, marsh, cold).
const WATER_TONE = array<vec3<f32>, 4>(
    vec3(1., 1., 1.), vec3(0.62, 1.2, 0.98), vec3(0.9, 1.0, 0.55), vec3(0.66, 0.74, 1.04));

// Codes from 8 up are slanted faces, see `turned_normal` in vertex.rs.
fn normal_of(code: u32) -> vec3<f32> {
    if code < 6u {
        let side = select(1., -1., (code & 1u) != 0u);
        return vec3(select(0., side, code < 2u), select(0., side, code >> 1u == 1u), select(0., side, code >= 4u));
    }
    let k = code - 8u;
    let turn = f32(k % 30u) / 30. * 6.2831853;
    let rise = ((f32(k / 30u) + 0.5) / 8. - 0.5) * 3.14159265;
    return vec3(cos(turn) * cos(rise), sin(rise), sin(turn) * cos(rise));
}

// Codes from 248 up lie on a bent ring: along it, away from its ground, around its section, each
// with both signs. `p` is the position inside the grid; the maths mirrors mw-ring.
fn ring_normal(code: u32, p: vec3<f32>) -> vec3<f32> {
    let r = length(p.xy);
    let out = vec3(p.xy / r, 0.);
    let side = p.z - clamp(p.z, -space.ring.y, space.ring.y);
    let up = normalize(out * select(r - space.ring.x, sign(r - space.ring.x), side == 0.) + vec3(0., 0., side));
    let along = vec3(-out.y, out.x, 0.);
    var n = up;
    if code < 250u { n = along; } else if code >= 252u { n = cross(along, up); }
    return select(n, -n, (code & 1u) != 0u);
}

// Slanted faces blend the three nearest axis shades.
fn face_shade(n: vec3<f32>) -> f32 {
    let w = n * n;
    return w.x * FACE_SHADE[0] + w.z * FACE_SHADE[4] + w.y * select(FACE_SHADE[3], FACE_SHADE[2], n.y > 0.);
}

// 会动的部件：形状共用，姿态按实例给，见 voxel/parts.rs。
struct Part {
    @location(3) x: vec4<f32>, // 变换的三行
    @location(4) y: vec4<f32>,
    @location(5) z: vec4<f32>,
    @location(6) light: vec4<f32>, // 方块光、天光
}

fn part_place(p: Part, at: vec3<f32>) -> vec3<f32> {
    let v = vec4(at, 1.);
    return vec3(dot(p.x, v), dot(p.y, v), dot(p.z, v));
}

fn part_normal(p: Part, n: vec3<f32>) -> vec3<f32> {
    return normalize(vec3(dot(p.x.xyz, n), dot(p.y.xyz, n), dot(p.z.xyz, n)));
}

// 顶点自带的光照换成这台机器所在处的。
fn part_lit(i: In, p: Part) -> In {
    var o = i;
    o.l = vec4(i.l.xy, vec2<u32>(round(p.light.xy * 255.)));
    return o;
}

@vertex fn part_vs(i: In, m: Part) -> Out {
    return outward(part_lit(i, m), part_place(m, i.pos), part_normal(m, normal_of(i.a.x)));
}

@vertex fn vs(i: In, @builtin(instance_index) inst: u32) -> Out {
    var p = i.pos + origins[inst].xyz;
    let flags = i.a.w >> 2u;
    let t = g.eye_time.w;
    if (flags & 1u) != 0u {
        p.x += sin(t * 1.7 + p.z * WAVES.x + p.y) * 0.04;
        p.z += cos(t * 1.3 + p.x * WAVES.y) * 0.04;
    }
    if (flags & 2u) != 0u {
        p.y += sin(t * 1.1 + p.x * WAVES.z + p.z * WAVES.w) * 0.03 - 0.1;
    }
    var n: vec3<f32>;
    if i.a.x < 248u { n = normal_of(i.a.x); } else { n = ring_normal(i.a.x, i.pos + origins[inst].xyz); }
    return outward(i, (space.now * vec4(p, 1.)).xyz, (space.now * vec4(n, 0.)).xyz);
}

fn outward(i: In, p: vec3<f32>, n: vec3<f32>) -> Out {
    let flags = i.a.w >> 2u;
    var o: Out;
    o.water = WATER_TONE[(i.a.w >> 6u) & 3u];
    o.clip = g.eye_proj * vec4(p - g.eye_time.xyz, 1.);
    o.world = p;
    o.flags = flags;
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    // 水面的这两项是流向，贴图按位置铺。
    if (flags & 6u) == 2u { o.uv = i.pos.xz * select(1., 32., (flags & 8u) != 0u); }
    // Flag 8: sub-block model box, uv counted in 1/32 block steps.
    if ((i.a.w >> 2u) & 8u) != 0u { o.uv = o.uv / 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    var block = f32(i.l.z) / 255.;
    if (flags & 4u) != 0u { block = 1.; }
    o.light = vec2(block, f32(i.l.w) / 255. * g.sun.w);
    let hurt = (flags & 19u) == 16u;
    o.hurt = select(0., f32((i.a.w & 3u) + 1u) * 0.25, hurt);
    o.shade = face_shade(n) * select(AO_SHADE[i.a.w & 3u], 1., hurt);
    // 大环比地形融得晚，见 `RingBend::CLEAR`。
    o.dist = distance(p, g.eye_time.xyz) / max(space.ring.z, 1.);
    return o;
}

fn encode(c: vec3<f32>) -> vec4<f32> {
    let v = clamp(c, vec3(0.), vec3(1.));
    return vec4(select(v, pow(v, vec3(2.2)), g.range.z > 0.5), 1.);
}

fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    // 手里的光源离眼睛很近，用到眼睛的距离算。
    let block = max(i.light.x, g.held.w - i.dist / 15.);
    let level = max(i.light.y, block * 0.92);
    let lit = mix(0.07, 1., pow(level, 1.35));
    let warm = vec3(1., 0.93, 0.82) * block + vec3(1.) * (1. - block);
    let colour = tex.rgb * lit * i.shade * mix(vec3(1.), warm, 0.5);
    let f = smoothstep(g.range.x, g.range.y, i.dist);
    return mix(colour, g.fog.rgb, f);
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = tile_color(i.uv, i.tile);
    if is_flame(i.flags) {
        let f = flame_color(i.uv, i.tile, i.world);
        if f.a <= 0. { discard; }
        return encode(mix(f.rgb, g.fog.rgb, smoothstep(g.range.x, g.range.y, i.dist)));
    }
    if tex.a < 0.5 { discard; }
    return encode(shade(i, vec4(tex.rgb * mix(vec3(1.), vec3(1., 0.35, 0.35), i.hurt), tex.a)));
}

// 半透明方块里完全不透明的像素（玻璃的边框）先当实心的画，写了深度，前后次序才对。
@fragment fn rims(i: Out) -> @location(0) vec4<f32> {
    let tex = tile_color(i.uv, i.tile);
    if tex.a < 0.9 || (i.flags & 2u) != 0u { discard; }
    return encode(shade(i, tex));
}

@fragment fn translucent(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // 冰和玻璃的背面不画，缘由见 shaders/surface.wgsl。
    if !front && (i.flags & 2u) == 0u { discard; }
    let tex = tile_color(i.uv, i.tile);
    let f = smoothstep(g.range.x, g.range.y, i.dist);
    let c = encode(shade(i, vec4(tex.rgb * i.water, tex.a)));
    return vec4(c.rgb, tex.a * (1. - f * 0.6));
}

struct Sky { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> }

@vertex fn sky_vs(@builtin(vertex_index) k: u32) -> Sky {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return Sky(vec4(p, 1., 1.), p);
}

@fragment fn sky_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    let up = clamp(dir.y, 0., 1.);
    var c = mix(g.horizon.rgb, g.zenith.rgb, pow(up, 0.55));
    let sun = max(dot(dir, g.sun.xyz), 0.);
    c += vec3(1., 0.85, 0.6) * (pow(sun, 900.) * 2. + pow(sun, 12.) * 0.18 * g.sun.w);
    let below = smoothstep(0., -0.15, dir.y);
    return encode(mix(c, g.fog.rgb, below));
}

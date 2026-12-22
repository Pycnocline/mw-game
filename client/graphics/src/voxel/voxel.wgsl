// Baseline tier: vertex light, ambient occlusion, fog. World space is Y up.
// A shader pack replaces this file; the entry points and bindings below are
// the contract (see pack.rs).
struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,    // xyz eye, w seconds
    sun: vec4<f32>,         // xyz direction to the sun, w daylight 0..1
    fog: vec4<f32>,         // rgb fog colour, w unused
    range: vec4<f32>,       // x fog start, y fog end, z 1 when target is sRGB, w mip bias
    zenith: vec4<f32>,
    horizon: vec4<f32>,
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tiles: texture_2d_array<f32>;
@group(1) @binding(1) var tile_sampler: sampler;
// One chunk origin per draw, indexed by the draw's first instance.
@group(2) @binding(0) var<storage, read> origins: array<vec4<f32>>;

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
}

const FACE_SHADE = array<f32, 6>(0.78, 0.78, 1.0, 0.55, 0.66, 0.66);
const AO_SHADE = array<f32, 4>(1.0, 0.8, 0.62, 0.45);
// Flags 16|32: water tone of the biome (plain, tropical, marsh, cold).
const WATER_TONE = array<vec3<f32>, 4>(
    vec3(1., 1., 1.), vec3(0.62, 1.2, 0.98), vec3(0.9, 1.0, 0.55), vec3(0.66, 0.74, 1.04));

@vertex fn vs(i: In, @builtin(instance_index) inst: u32) -> Out {
    var p = i.pos + origins[inst].xyz;
    let flags = i.a.w >> 2u;
    let t = g.eye_time.w;
    if (flags & 1u) != 0u {
        p.x += sin(t * 1.7 + p.z * 0.9 + p.y) * 0.04;
        p.z += cos(t * 1.3 + p.x * 0.8) * 0.04;
    }
    if (flags & 2u) != 0u {
        p.y += sin(t * 1.1 + p.x * 0.7 + p.z * 0.5) * 0.03 - 0.1;
    }
    var o: Out;
    o.water = WATER_TONE[(i.a.w >> 6u) & 3u];
    o.clip = g.view_proj * vec4(p, 1.);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    // Flag 8: sub-block model box, uv counted in 1/32 block steps.
    if ((i.a.w >> 2u) & 8u) != 0u { o.uv = o.uv / 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    var block = f32(i.l.z) / 255.;
    if (flags & 4u) != 0u { block = 1.; }
    o.light = vec2(block, f32(i.l.w) / 255. * g.sun.w);
    o.shade = FACE_SHADE[i.a.x] * AO_SHADE[i.a.w & 3u];
    o.dist = distance(p, g.eye_time.xyz);
    return o;
}

fn encode(c: vec3<f32>) -> vec4<f32> {
    let v = clamp(c, vec3(0.), vec3(1.));
    return vec4(select(v, pow(v, vec3(2.2)), g.range.z > 0.5), 1.);
}

fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    let level = max(i.light.y, i.light.x * 0.92);
    let lit = mix(0.07, 1., pow(level, 1.35));
    let warm = vec3(1., 0.93, 0.82) * i.light.x + vec3(1.) * (1. - i.light.x);
    let colour = tex.rgb * lit * i.shade * mix(vec3(1.), warm, 0.5);
    let f = smoothstep(g.range.x, g.range.y, i.dist);
    return mix(colour, g.fog.rgb, f);
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    if tex.a < 0.5 { discard; }
    return encode(shade(i, tex));
}

@fragment fn translucent(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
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
    let far = g.inv_view_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w - g.eye_time.xyz);
    let up = clamp(dir.y, 0., 1.);
    var c = mix(g.horizon.rgb, g.zenith.rgb, pow(up, 0.55));
    let sun = max(dot(dir, g.sun.xyz), 0.);
    c += vec3(1., 0.85, 0.6) * (pow(sun, 900.) * 2. + pow(sun, 12.) * 0.18 * g.sun.w);
    let below = smoothstep(0., -0.15, dir.y);
    return encode(mix(c, g.fog.rgb, below));
}

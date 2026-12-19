// High tier: baseline lighting plus sun shadows (PCF), light shafts and water
// reflections. Same bindings and entry points as the baseline, plus `shadow_vs`
// and group 3. World space is Y up.
struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,    // xyz eye, w seconds
    sun: vec4<f32>,         // xyz direction to the sun, w daylight 0..1
    fog: vec4<f32>,
    range: vec4<f32>,       // x fog start, y fog end, z 1 when target is sRGB
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    light_vp: mat4x4<f32>,
    shadow: vec4<f32>,      // x 1 when the shadow map is valid, y texel size, z radius
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tiles: texture_2d_array<f32>;
@group(1) @binding(1) var tile_sampler: sampler;
// One chunk origin per draw, indexed by the draw's first instance.
@group(2) @binding(0) var<storage, read> origins: array<vec4<f32>>;
@group(3) @binding(0) var shadow_map: texture_depth_2d;
@group(3) @binding(1) var shadow_cmp: sampler_comparison;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) a: vec4<u32>, // normal, u, v, ao | flags << 2
    @location(2) l: vec4<u32>, // tile low, tile high, block light, sky light
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) light: vec3<f32>, // block, sky * daylight, raw sky
    @location(3) shade: f32,
    @location(4) world: vec3<f32>,
    @location(5) @interpolate(flat) face: u32,
    @location(6) @interpolate(flat) flags: u32,
}

const FACE_SHADE = array<f32, 6>(0.78, 0.78, 1.0, 0.55, 0.66, 0.66);
const AO_SHADE = array<f32, 4>(1.0, 0.8, 0.62, 0.45);
const NORMALS = array<vec3<f32>, 6>(
    vec3(1., 0., 0.), vec3(-1., 0., 0.), vec3(0., 1., 0.),
    vec3(0., -1., 0.), vec3(0., 0., 1.), vec3(0., 0., -1.));

fn displaced(i: In, origin: vec3<f32>) -> vec3<f32> {
    var p = i.pos + origin;
    let t = g.eye_time.w;
    if ((i.a.w >> 2u) & 1u) != 0u {
        p.x += sin(t * 1.7 + p.z * 0.9 + p.y) * 0.04;
        p.z += cos(t * 1.3 + p.x * 0.8) * 0.04;
    }
    if ((i.a.w >> 2u) & 2u) != 0u {
        p.y += sin(t * 1.1 + p.x * 0.7 + p.z * 0.5) * 0.03 - 0.1;
    }
    return p;
}

@vertex fn shadow_vs(i: In, @builtin(instance_index) inst: u32) -> @builtin(position) vec4<f32> {
    // shadow_vs is not guaranteed to run every frame; render static geometry
    // so cached shadow maps do not drift against animated foliage/water.
    return g.light_vp * vec4(i.pos + origins[inst].xyz, 1.);
}

@vertex fn vs(i: In, @builtin(instance_index) inst: u32) -> Out {
    let p = displaced(i, origins[inst].xyz);
    var o: Out;
    o.clip = g.view_proj * vec4(p, 1.);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    o.tile = i.l.x | (i.l.y << 8u);
    var block = f32(i.l.z) / 255.;
    if ((i.a.w >> 2u) & 4u) != 0u { block = 1.; }
    let sky = f32(i.l.w) / 255.;
    o.light = vec3(block, sky * g.sun.w, sky);
    o.shade = FACE_SHADE[i.a.x] * AO_SHADE[i.a.w & 3u];
    o.world = p;
    o.face = i.a.x;
    o.flags = i.a.w >> 2u;
    return o;
}

fn encode(c: vec3<f32>) -> vec4<f32> {
    let v = clamp(c, vec3(0.), vec3(1.));
    return vec4(select(v, pow(v, vec3(2.2)), g.range.z > 0.5), 1.);
}

// 1 = lit by the sun, 0 = in shadow. Outside the map everything counts as lit.
fn visibility(p: vec3<f32>, bias: f32) -> f32 {
    if g.shadow.x < 0.5 { return 1.; }
    let l = g.light_vp * vec4(p, 1.);
    let uv = vec2(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    if any(uv < vec2(0.)) || any(uv > vec2(1.)) || l.z > 1. { return 1.; }
    let d = l.z - bias;
    let t = g.shadow.y;
    var v = 0.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            v += textureSampleCompareLevel(shadow_map, shadow_cmp, uv + vec2(f32(x), f32(y)) * t, d);
        }
    }
    return v / 9.;
}

fn sky_colour(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0., 1.);
    var c = mix(g.horizon.rgb, g.zenith.rgb, pow(up, 0.55));
    let s = max(dot(dir, g.sun.xyz), 0.);
    return c + vec3(1., 0.85, 0.6) * (pow(s, 900.) * 2. + pow(s, 12.) * 0.18 * g.sun.w);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

// Light shafts: march from the eye to the fragment and count sunlit samples.
fn shafts(world: vec3<f32>, frag: vec2<f32>) -> f32 {
    if g.shadow.x < 0.5 { return 0.; }
    let eye = g.eye_time.xyz;
    let to = world - eye;
    let len = min(length(to), g.shadow.z * 0.9);
    let dir = normalize(to);
    let steps = 14;
    let step = len / f32(steps);
    var acc = 0.;
    for (var k = 0; k < steps; k++) {
        let s = (f32(k) + hash(frag + vec2(f32(k))) ) * step;
        acc += visibility(eye + dir * s, 0.002);
    }
    let phase = 0.35 + 0.65 * pow(max(dot(dir, g.sun.xyz), 0.), 4.);
    return acc * step * 0.011 * phase * g.sun.w;
}

fn lit_colour(i: Out, tex: vec4<f32>) -> vec3<f32> {
    let n = NORMALS[i.face];
    let ambient = max(i.light.y, i.light.x * 0.92);
    let base = mix(0.07, 1., pow(ambient, 1.35));
    let sun = max(dot(n, g.sun.xyz), 0.) * i.light.z * g.sun.w;
    let direct = sun * visibility(i.world + n * 0.04, 0.0006);
    let warm = vec3(1., 0.93, 0.82) * i.light.x + vec3(1.) * (1. - i.light.x);
    let sun_tint = vec3(1., 0.96, 0.88);
    let light = base * (0.62 + 0.5 * direct) * sun_tint;
    let c = tex.rgb * light * i.shade * mix(vec3(1.), warm, 0.5);
    let f = smoothstep(g.range.x, g.range.y, distance(i.world, g.eye_time.xyz));
    return mix(c, g.fog.rgb, f);
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSample(tiles, tile_sampler, i.uv, i.tile);
    if tex.a < 0.5 { discard; }
    let c = lit_colour(i, tex) + vec3(1., 0.9, 0.7) * shafts(i.world, i.clip.xy);
    return encode(c);
}

@fragment fn translucent(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSample(tiles, tile_sampler, i.uv, i.tile);
    var c = lit_colour(i, tex);
    var alpha = tex.a;
    if (i.flags & 2u) != 0u {
        let t = g.eye_time.w;
        let n = normalize(vec3(sin(i.world.x * 1.7 + t) * 0.05, 1., cos(i.world.z * 1.3 + t * 1.2) * 0.05));
        let v = normalize(i.world - g.eye_time.xyz);
        let fres = 0.02 + 0.98 * pow(1. - max(dot(-v, n), 0.), 5.);
        c = mix(c, sky_colour(reflect(v, n)), fres);
        alpha = mix(alpha, 1., fres);
    }
    let f = smoothstep(g.range.x, g.range.y, distance(i.world, g.eye_time.xyz));
    c += vec3(1., 0.9, 0.7) * shafts(i.world, i.clip.xy);
    return vec4(encode(c).rgb, alpha * (1. - f * 0.6));
}

struct Sky { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> }

@vertex fn sky_vs(@builtin(vertex_index) k: u32) -> Sky {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return Sky(vec4(p, 1., 1.), p);
}

@fragment fn sky_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w - g.eye_time.xyz);
    let below = smoothstep(0., -0.15, dir.y);
    return encode(mix(sky_colour(dir), g.fog.rgb, below));
}

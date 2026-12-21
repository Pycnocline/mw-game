// High tier: baseline lighting plus sun shadows (PCF), light shafts and water
// reflections. Same bindings and entry points as the baseline, plus `shadow_vs`
// and group 3. World space is Y up.
struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye_time: vec4<f32>,    // xyz eye, w seconds
    sun: vec4<f32>,         // xyz direction to the sun, w daylight 0..1
    fog: vec4<f32>,
    range: vec4<f32>,       // x fog start, y fog end, z 1 when target is sRGB, w mip bias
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
        let gust = 0.6 + 0.4 * sin(t * 0.35 + p.x * 0.05 + p.z * 0.04);
        p.x += (sin(t * 1.7 + p.z * 0.9 + p.y) * 0.05 + sin(t * 3.1 + p.x * 1.7) * 0.015) * gust;
        p.z += cos(t * 1.3 + p.x * 0.8) * 0.05 * gust;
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
    // Flag 8: sub-block model box, uv counted in 1/32 block steps.
    if ((i.a.w >> 2u) & 8u) != 0u { o.uv = o.uv / 32.; }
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

// Shadow map coordinates of a world point: xy = uv, z = depth to compare.
// z < 0 means the point is off the map and counts as lit.
fn shadow_coord(p: vec3<f32>, bias: f32) -> vec3<f32> {
    if g.shadow.x < 0.5 { return vec3(-1.); }
    let l = g.light_vp * vec4(p, 1.);
    let uv = vec2(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    if any(uv < vec2(0.)) || any(uv > vec2(1.)) || l.z > 1. { return vec3(-1.); }
    return vec3(uv, max(l.z - bias, 0.));
}

// One comparison (the sampler filters 2x2 texels). For callers that already
// average many points, such as the light shafts.
fn sunlit(p: vec3<f32>, bias: f32) -> f32 {
    let c = shadow_coord(p, bias);
    if c.z < 0. { return 1.; }
    return textureSampleCompareLevel(shadow_map, shadow_cmp, c.xy, c.z);
}

// 1 = lit by the sun, 0 = in shadow. 3x3 filtered, for surface shadow edges.
fn visibility(p: vec3<f32>, bias: f32) -> f32 {
    let c = shadow_coord(p, bias);
    if c.z < 0. { return 1.; }
    let uv = c.xy;
    let d = c.z;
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
    var c = mix(g.horizon.rgb, g.zenith.rgb, pow(up, 0.45));
    let s = max(dot(dir, g.sun.xyz), 0.);
    // Warm haze around the sun, a hard disc in the middle.
    return c + vec3(1., 0.8, 0.5) * (pow(s, 1200.) * 2.5 + pow(s, 8.) * 0.22 * g.sun.w + pow(s, 3.) * 0.05 * g.sun.w);
}

// Value in [0, 1) for a lattice point. Integer arithmetic only, so two cells
// that share a corner get bit-identical values on every GPU. A sin-based float
// hash does not: drivers may evaluate `dot(i + offset, k)` differently per call
// site, and the difference shows up as hard seams through the clouds.
fn hash(c: vec2<i32>) -> f32 {
    let q = bitcast<vec2<u32>>(c);
    var h = (q.x * 0x8da6b343u) ^ (q.y * 0xd8163841u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32((h ^ (h >> 16u)) >> 8u) / 16777216.;
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3. - 2. * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), u.x),
               mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var a = 0.5;
    var q = p;
    var v = 0.;
    for (var k = 0; k < 5; k++) {
        v += a * vnoise(q);
        q = q * 2.03 + vec2(17.1, 9.2);
        a *= 0.5;
    }
    return v;
}

// Soft drifting cloud deck: a lit top with a shaded underside, tinted by the sun.
fn clouds(dir: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    if dir.y < 0.02 { return base; }
    let t = g.eye_time.w;
    let plane = dir.xz / (dir.y + 0.25);
    let p = plane * 2.2 + vec2(t * 0.012, t * 0.004);
    let n = fbm(p);
    let cover = smoothstep(0.40, 0.66, n);
    // Sample a little toward the sun to darken the cloud's far side.
    let toward = fbm(p + g.sun.xz * 0.12);
    let shade = clamp(0.55 + (n - toward) * 3., 0.35, 1.);
    let lit = mix(vec3(0.62, 0.68, 0.8), vec3(1., 0.97, 0.92), shade);
    let tint = lit * mix(vec3(0.35, 0.38, 0.5), vec3(1., 0.97, 0.94), g.sun.w);
    // Thin out toward the horizon so the deck fades into the haze.
    let fade = smoothstep(0.04, 0.4, dir.y);
    return mix(base, tint, cover * 0.92 * fade);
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
        let s = (f32(k) + hash(vec2<i32>(frag) + vec2(k))) * step;
        acc += sunlit(eye + dir * s, 0.002);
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
    // Lantern light is a warm amber that only shows where block light beats the sky.
    let lamp = clamp(i.light.x - i.light.y * 0.8, 0., 1.);
    let warm = mix(vec3(1.), vec3(1.25, 0.9, 0.58), lamp);
    // Sun is warm and golden; shadow and ambient take the sky's colour.
    let sun_tint = mix(vec3(1.), vec3(1.12, 0.98, 0.8), g.sun.w);
    let cool = mix(vec3(1.), mix(vec3(0.82, 0.9, 1.08), g.zenith.rgb * 1.6 + 0.35, 0.3), i.light.y * g.sun.w);
    let ambient_light = base * cool * 0.84;
    let sun_light = direct * sun_tint * 0.7 * base;
    let light = ambient_light + sun_light;
    var c = tex.rgb * light * i.shade * warm;
    // Gentle filmic lift: more saturation and contrast like a graded render.
    let luma = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(vec3(luma), c, 1.12);
    c = c * (1. + 0.05 * smoothstep(0.4, 1., luma));
    let d = distance(i.world, g.eye_time.xyz);
    let f = smoothstep(g.range.x, g.range.y, d);
    // Distant haze brightens toward the sun.
    let sunward = pow(max(dot(normalize(i.world - g.eye_time.xyz), g.sun.xyz), 0.), 6.);
    let haze = g.fog.rgb + vec3(0.18, 0.1, 0.02) * sunward * g.sun.w;
    return mix(c, haze, f * f * (3. - 2. * f));
}

@fragment fn opaque(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
    if tex.a < 0.5 { discard; }
    let c = lit_colour(i, tex) + vec3(1., 0.9, 0.7) * shafts(i.world, i.clip.xy);
    return encode(c);
}

@fragment fn translucent(i: Out) -> @location(0) vec4<f32> {
    let tex = textureSampleBias(tiles, tile_sampler, i.uv, i.tile, g.range.w);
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
    var c = sky_colour(dir);
    c = clouds(dir, c);
    return encode(mix(c, g.fog.rgb, below));
}

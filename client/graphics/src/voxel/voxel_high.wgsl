// High tier: the shared sky and surface lighting (see `shaders/`), with filtered
// shadow edges, soft clouds and light shafts. Only what differs lives here.

fn sunlit(s: vec3<f32>) -> f32 {
    if g.shadow.x < 0.5 { return 1.; }
    // Four comparisons between texel centres. Each is filtered over 2x2 texels, so
    // together they soften the edge over about three texels.
    let t = g.shadow.y * 0.75;
    let v = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(-t, -t), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(t, -t), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(-t, t), s.z)
        + textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2(t, t), s.z);
    return mix(v / 4., 1., shadow_edge(s));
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

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var a = 0.5;
    var q = p;
    var v = 0.;
    for (var k = 0; k < octaves; k++) {
        v += a * vnoise(q);
        q = q * 2.03 + vec2(17.1, 9.2);
        a *= 0.5;
    }
    return v;
}

// Soft drifting cloud deck: a lit top with a shaded underside, pink at dusk.
fn soft_clouds(dir: vec3<f32>, back: vec3<f32>, octaves: i32) -> vec3<f32> {
    if !on(FX_CLOUDS) || dir.y < 0.02 { return back; }
    let t = g.eye_time.w;
    let plane = dir.xz / (dir.y + 0.25);
    let p = plane * 2.2 + vec2(t * 0.012, t * 0.004);
    let n = fbm(p, octaves);
    let cover = smoothstep(0.40, 0.66, n);
    if cover <= 0. { return back; }
    // Sample a little toward the sun to darken the cloud's far side.
    let toward = fbm(p + g.sun.xz * 0.12, octaves);
    let shade = clamp(0.55 + (n - toward) * 3., 0.35, 1.);
    let day = mix(vec3(0.62, 0.68, 0.8), vec3(1., 0.97, 0.92), shade)
        * mix(vec3(0.35, 0.38, 0.5), vec3(1., 0.97, 0.94), g.sun.w);
    let rose = mix(vec3(0.52, 0.36, 0.52), vec3(1., 0.70, 0.60), shade) * smoothstep(-0.2, 0.1, g.sun.y);
    var c = mix(day, rose, g.zenith.w * 0.85);
    c *= mix(1., 0.2, smoothstep(0.02, -0.2, g.sun.y));
    c = max(c, back * 1.25 + vec3(0.010, 0.012, 0.020));
    // Thin out toward the horizon so the deck fades into the haze.
    return mix(back, c, cover * 0.92 * smoothstep(0.04, 0.4, dir.y));
}

fn cloud_layer(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    return soft_clouds(dir, back, 5);
}

// Ripples hide fine detail, so the reflection gets by with fewer octaves.
fn mirrored_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    return soft_clouds(dir, back, 3);
}

// One comparison at a world position. For the shafts, which average many points.
fn air_sunlit(p: vec3<f32>) -> f32 {
    let l = g.light_vp * vec4(p, 1.);
    let uv = vec2(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    if any(uv < vec2(0.)) || any(uv > vec2(1.)) || l.z > 1. { return 1.; }
    return textureSampleCompareLevel(shadow_map, shadow_cmp, uv, max(l.z - 0.002, 0.));
}

// Light shafts: march from the eye to the fragment and count sunlit samples.
fn shafts(world: vec3<f32>, frag: vec2<f32>) -> f32 {
    if g.shadow.x < 0.5 || !on(FX_SHAFTS) { return 0.; }
    let eye = g.eye_time.xyz;
    let to = world - eye;
    let len = min(length(to), g.shadow.z * 0.9);
    let dir = normalize(to);
    let steps = 14;
    let step = len / f32(steps);
    var acc = 0.;
    for (var k = 0; k < steps; k++) {
        let s = (f32(k) + hash(vec2<i32>(frag) + vec2(k))) * step;
        acc += air_sunlit(eye + dir * s);
    }
    let phase = 0.35 + 0.65 * pow(max(dot(dir, g.sun.xyz), 0.), 4.);
    return acc * step * 0.011 * phase * g.sun.w;
}

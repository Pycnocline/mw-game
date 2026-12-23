struct Layers {
    @location(0) albedo: vec4<f32>,
    @location(1) shape: vec4<f32>,
    @location(2) light: vec4<f32>,
    @location(3) material: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// 火从热到冷的几级颜色，一级一级地变，不做平滑过渡。
struct Fire { color: vec3<f32>, bright: f32 }
fn fire(heat: f32) -> Fire {
    if heat > 1.00 { return Fire(vec3(1.00, 0.93, 0.66), 8.); }
    if heat > 0.80 { return Fire(vec3(1.00, 0.78, 0.30), 5.); }
    if heat > 0.62 { return Fire(vec3(1.00, 0.57, 0.13), 3.6); }
    if heat > 0.45 { return Fire(vec3(0.95, 0.37, 0.07), 2.4); }
    if heat > 0.31 { return Fire(vec3(0.62, 0.17, 0.06), 1.1); }
    return Fire(vec3(0.), 0.);
}

struct Bit { full: f32, a: vec3<f32>, puff: f32 }

// 一个小方块有多满。`c` 是小方块的编号。
fn bit_at(c: vec3<f32>) -> Bit {
    let q = (c + 0.5) / (CELLS * FINE);
    let a = look(q);
    let heat = a.x * 1.25;
    let thickness = (a.y + a.z) * 1.6;
    if thickness < 0.04 && heat < 0.2 { return Bit(0., a, 0.); }
    // 团块跟着烟一起往上走。
    let p = c / FINE - vec3(0.3, 1., 0.12) * u.eye.w * 1.6;
    let big = textureSampleLevel(noise, smooth_, p / 34., 0.).r;
    let small = textureSampleLevel(noise, smooth_, p / 13. + 0.37, 0.).r;
    let puff = big * 0.82 + small * 0.18;
    // 边缘按团块啃出缺口，团块上再有小团块；散的时候一颗颗掉，不是整片变淡。
    let dusty = a.z / max(a.y + a.z, 0.01);
    let bite = 1. - smoothstep(0.38, 0.78, puff);
    let grit = (hash3(vec3<i32>(c)) - 0.5) * mix(0.05, 0.3, dusty);
    let full = max(thickness - (1.15 + 0.25 * smoothstep(0.3, 0.8, u.origin.w)) * bite - 0.1 + grit * (1. - 0.5 * thickness), 1.2 * (heat - 0.25 - 0.9 * bite));
    return Bit(clamp(full * 5., 0., 1.), a, puff);
}

struct Hit { at: vec3<f32>, t: f32, face: vec3<f32>, cell: vec3<f32>, bit: Bit }

fn march(eye: vec3<f32>, dir: vec3<f32>) -> Hit {
    // 换成小方块为单位的坐标。
    let unit = u.origin.w / FINE;
    let start = (eye - u.origin.xyz) / unit;
    let inv = 1. / select(dir, vec3(1e-6), abs(dir) < vec3(1e-6));
    let whole = CELLS * FINE;
    let t0 = -start * inv;
    let t1 = (whole - start) * inv;
    let lo = min(t0, t1);
    let hi = max(t0, t1);
    var t = max(max(lo.x, max(lo.y, lo.z)), 0.) + 1e-3;
    let end = min(hi.x, min(hi.y, hi.z)) - 1e-3;
    var none: Hit;
    none.t = -1.;
    let up = vec3<f32>(dir > vec3(0.));
    var steps = 0;
    while t < end && steps < 420 {
        steps++;
        let p = start + dir * t;
        let block = floor(p / BRICK);
        if textureLoad(coarse, vec3<i32>(block), 0).r < 0.01 {
            let far = ((block + up) * BRICK - start) * inv;
            t = max(min(far.x, min(far.y, far.z)), t) + 1e-3;
            continue;
        }
        let c = floor(p);
        let bit = bit_at(c);
        if bit.full > 0. {
            // 越稀的地方方块越小，散掉时一颗颗缩没，不用半透明。
            let half = 0.5 * min(0.35 + 1.6 * bit.full, 1.);
            let a = (c + 0.5 - half - start) * inv;
            let b = (c + 0.5 + half - start) * inv;
            let near = min(a, b);
            let away = max(a, b);
            let hit = max(near.x, max(near.y, near.z));
            if hit < min(away.x, min(away.y, away.z)) && hit > 0. {
                let face = -sign(dir) * vec3<f32>(near == vec3(hit));
                return Hit(eye + dir * hit * unit, hit * unit, face, c, bit);
            }
        }
        let far = (c + up - start) * inv;
        t = max(min(far.x, min(far.y, far.z)), t) + 1e-3;
    }
    return none;
}

fn thick(q: vec3<f32>) -> f32 {
    let a = look(q);
    return a.x + a.y + a.z;
}

@fragment fn smoke_fs(@builtin(position) at: vec4<f32>) -> Layers {
    let dir = normalize(from_eye(at.xy, 0.5));
    let hit = march(u.eye.xyz, dir);
    if hit.t < 0. { discard; }
    let q = (hit.cell + 0.5) / (CELLS * FINE);
    let e = 5. / CELLS;
    let slope = vec3(
        thick(q - vec3(e.x, 0., 0.)) - thick(q + vec3(e.x, 0., 0.)),
        thick(q - vec3(0., e.y, 0.)) - thick(q + vec3(0., e.y, 0.)),
        thick(q - vec3(0., 0., e.z)) - thick(q + vec3(0., 0., e.z)));
    // 坡度太平时方向不可靠，让它慢慢归零，不要忽左忽右。
    let round = slope / (length(slope) + 0.12);
    // 以朝上为主：单靠坡度，翻滚时方块会从亮忽然跳到黑，看着晃眼。
    // 团块的明暗主要由下面取平均的光来画。
    let n = normalize(hit.face * 0.1 + round * 0.4 + vec3(0., 1., 0.));
    // 光按烟团外面一小片取平均，相邻的方块深浅才连得上，不会一块亮一块暗地闪。
    var b = vec4(0.);
    for (var k = 0; k < 8; k++) {
        let away = vec3(f32(k & 1), f32((k >> 1) & 1), f32((k >> 2) & 1)) * 3.6 - 1.8;
        let w = q + (round * 2.8 + away) / CELLS;
        b += textureSampleLevel(glow, clamped, w, 0.) / 8.;
    }
    let spot = hash3(vec3<i32>(hit.cell));
    let a = hit.bit.a;
    // 表面往里看一点取温度；鼓出来的地方先凉，缝里还亮着。
    let inner = look(q - n * 1.4 / CELLS).x;
    let heat = max(a.x, inner) * 1.25 + (spot - 0.5) * 0.05 - (hit.bit.puff - 0.55) * 1.1;
    let burn = fire(heat);
    let soot = a.y;
    let dust = a.z;
    let age = 1. - clamp(soot * 1.5, 0., 1.);
    var smoke = mix(vec3(0.40, 0.395, 0.40), vec3(0.68, 0.685, 0.70), age);
    smoke = mix(smoke, vec3(0.76, 0.67, 0.54), clamp(dust * 1.4 / max(soot + dust, 0.02), 0., 1.));
    smoke *= 0.985 + 0.03 * spot;
    // 背光面慢慢暗下去，没有硬的明暗交界；凹处按大团块再暗一点。
    let toward = dot(round, u.sun.xyz) * 0.5 + 0.5;
    smoke *= mix(0.42, 1., smoothstep(0.1, 0.85, toward)) * mix(0.78, 1., smoothstep(0.4, 0.68, hit.bit.puff));
    // 火映在烟上：越靠近火越红。
    let near_fire = clamp(b.y * 3.2, 0., 1.);
    var color = mix(smoke, vec3(0.93, 0.42, 0.14), near_fire * 0.75);
    var bright = near_fire * near_fire * 1.5;
    if burn.bright > 0. { color = burn.color; bright = burn.bright; }
    let open = mix(0.6, 1., b.w);
    let sun = mix(0.45, 1., smoothstep(0.02, 0.85, b.x));
    var o: Layers;
    o.albedo = vec4(color, 1.);
    o.shape = vec4(fold(n), open, 1.);
    o.light = vec4(sun, 0., sqrt(min(bright, 60.) / 64.), 0.);
    o.material = vec4(1., 0., MARK, 0.);
    let clip = u.eye_proj * vec4(hit.at - u.eye.xyz, 1.);
    o.depth = clip.z / clip.w;
    return o;
}

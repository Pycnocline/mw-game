// 渗水的地面淋雨以后：草皮低处的积水，湿布上的水膜。在打光那步算，才能查四周的方块。
// 种类记在几何贴图的面编号里：SOAKED 加上种类，都是朝上的平面。
const SOAKED = 249u;
const CLOTH = 1u;
const TURF = 2u;
const TURF_POOL = 0.95;  // 草皮上的水最多盖住几成，剩下的是露出水面的草
const STEEP_SHINE = 0.3; // 从高处往下看浅水，倒影留几成
const POOL_GLEAM = 1.6;   // 反光带里的水洼有多亮，湿草是 0 到 1.6
const PALE = 0.7;         // 低太阳时，浅水映出的天有几成褪成白的
const FILM_SHINE = 0.35;  // 湿布贴着表面、正对太阳看时映出几成

// 渗水面的种类借金属那一格存，见 surface.rs。
fn soaked_kind(metal: f32, packed: f32) -> u32 { return select(0u, u32(metal * 2. + 0.5), soaks_up(packed)); }

// depth 是积水盖住几成，n 是水面的法线，reeds 是四周的草有多密。
struct Standing { depth: f32, n: vec3<f32>, reeds: f32 }

fn turf_pool(kind: u32, to: vec3<f32>, sky: f32) -> Standing {
    var o = Standing(0., vec3(0., 1., 0.), 0.);
    let wet = g.far.w * smoothstep(0.93, 0.99, sky);
    if kind != TURF || wet <= 0. { return o; }
    let eye = floor(g.eye_time.xz);
    let spot = Spot(vec2<i32>(eye) + g.origin.xz * 4096, to.xz + (g.eye_time.xz - eye));
    // 水洼边沿踩着贴图的像素格走。比泥地的积水碎，一洼两三格，洼与洼之间露着草皮。
    var inch = spot;
    inch.local = (floor(spot.local * 16.) + 0.5) / 16.;
    let low = soft_noise(lattice(inch, 3, 5, vec2(0.))) * 0.55 + soft_noise(lattice(inch, 8, 5, vec2(17.))) * 0.45;
    let edge = 1. - wet * 0.5;
    // 水浅的地方草尖还露在外面，一格一格地没进水里；远了一格不到一个像素，按平均算，免得闪。
    let shallow = smoothstep(edge, edge + 0.16, low);
    let texel = cell_hash(vec2<i32>(floor(spot.local * 16.)) + spot.base * 16);
    let sunk = smoothstep(texel * 0.6, texel * 0.6 + 0.4, shallow);
    let pool = wet * mix(sunk, shallow, smoothstep(6., 14., length(to))) * TURF_POOL;
    if pool <= 0. { return o; }
    let lie = lie_of(to);
    o.depth = pool * lie.x;
    o.reeds = lie.y;
    o.n = normalize(o.n + drops(spot, length(to)) + stirred(spot));
    return o;
}

// 风吹得水面微微起伏，低太阳的倒影拉成一道道亮纹。
fn stirred(p: Spot) -> vec3<f32> {
    let drift = vec2(g.eye_time.w * 0.35, g.eye_time.w * 0.2);
    let x = soft_noise(lattice(p, 3, 1, drift)) - 0.5;
    let z = soft_noise(lattice(p, 4, 1, 9.3 - drift)) - 0.5;
    return vec3(x, 0., z) * 0.05;
}

// 地势：x 是这里留得住几成水，y 是四周的草有多密。水从坡边流走，丛生的草根旁边也留不住。
fn lie_of(to: vec3<f32>) -> vec2<f32> {
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let at = to + fract(g.eye_time.xyz) - vec3(0., 0.5, 0.);
    let own = vec3<i32>(floor(at));
    let within = at.xz - floor(at.xz);
    // 网格还没读到，不知道地势，当作留不住。
    if !holds(base + own) { return vec2(0.); }
    for (var up = 1; up <= 2; up++) {
        if (grid_cell(base + own + vec3(0, up, 0)) & GRID_SHAPED) == GRID_SHAPED { return vec2(0.); }
    }
    var drop = 9.;
    var stems = 0.;
    var reeds = 0.;
    for (var z = -2; z <= 2; z++) {
        for (var x = -2; x <= 2; x++) {
            let cell = own + vec3(x, 0, z);
            let gap = max(max(vec2<f32>(vec2(x, z)) - within, within - vec2<f32>(vec2(x, z)) - 1.), vec2(0.));
            let away = length(gap);
            if !holds(base + cell) { drop = min(drop, away); }
            let above = grid_cell(base + cell + vec3(0, 1, 0));
            if (above & 0xffffu) == 0u && (above & (1u << 27u)) != 0u {
                stems = max(stems, 1. - away);
                reeds += 1. / 25.;
            }
        }
    }
    return vec2(smoothstep(1.3, 2.4, drop) * (1. - 0.75 * smoothstep(0., 1., stems)), reeds);
}

// 这一格站得住水：实心的，或者本来就是水。
fn holds(v: vec3<i32>) -> bool {
    let cell = grid_cell(v);
    return (cell & 0xffffu) != 0u || (cell & (1u << 26u)) != 0u;
}

// 水浅，往下看多半看见水底的草皮，天光和太阳只在贴着地面看时盖过它。
fn skimmed(v: vec3<f32>) -> f32 { return 1. - smoothstep(0.03, 0.18, v.y); }

// 贴着水面看，四周的草挡在天边前面，水里映出的是草，不是一片灰天。
fn among_reeds(seen: vec3<f32>, s: Skin, to: vec3<f32>, v: vec3<f32>, reeds: f32, room: vec3<f32>) -> vec3<f32> {
    let hidden = (1. - smoothstep(0.1, 0.6, v.y)) * min(reeds * 1.6, 0.8);
    let low_sun = day.haze.w * (1. - smoothstep(0.3, 0.5, g.sun.y));
    let sky = mix(seen, vec3(bright_of(seen)), PALE * low_sun);
    return mix(sky * mix(STEEP_SHINE, 1., skimmed(v)), room * s.albedo * 1.5, hidden);
}

// 湿布的细丝挂着断断续续的水膜，迎着低太阳那一侧映出天边的亮光，越斜越亮。
fn cloth_film(kind: u32, s: Skin, v: vec3<f32>, wet: f32) -> vec3<f32> {
    if kind != CLOTH || wet <= 0. { return vec3(0.); }
    let e = 1. - facing_eye(s, v);
    let flat = max(length(v.xz) * length(g.sun.xz), 1e-4);
    let sunward = 0.25 + 0.75 * smoothstep(-0.2, 1., -dot(v.xz, g.sun.xz) / flat);
    return outside(reflect(-v, s.n), 0.4) * (FILM_SHINE * e * e * sunward * min(wet / 0.3, 1.));
}

// 湿了以后表面有多粗。
fn wet_rough(rough: f32, wet: f32) -> f32 {
    return mix(rough, min(rough, 0.3), smoothstep(0.3, 0.5, wet) * 0.85);
}

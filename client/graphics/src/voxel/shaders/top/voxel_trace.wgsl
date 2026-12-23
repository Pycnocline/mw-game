// 画面里找不到倒影时，在体素网格里沿反射方向找。空区块和区块里空的 4×4×4 小块一步跨过。
// 网格布局见 grid.rs；没有网格时绑的是全零的小缓冲，步数为 0，不进循环。
struct GridSlot { chunk: vec3<i32>, filled: i32, mask: vec4<u32> } // mask.z 为 1：内容还没写进来
struct Tracing {
    steps: f32,
    reach: f32,
    rough: f32, // 更粗糙的面不找
    turn: f32,  // 第几组方向，0 不散开
    rays: f32,
    lamps: f32, // 没有阴影图的灯，每个像素最多给几盏查遮挡
}
@group(1) @binding(6) var<uniform> tracing: Tracing;
@group(1) @binding(7) var<storage, read> grid_slots: array<GridSlot>;
@group(1) @binding(8) var<storage, read> grid_cells: array<u32>;
@group(1) @binding(9) var<storage, read> grid_materials: array<vec4<u32>>;
@group(1) @binding(10) var grid_tiles: texture_2d_array<f32>;
@group(1) @binding(11) var grid_tiles_more: texture_2d_array<f32>;
@group(1) @binding(12) var grid_sampler: sampler;

const GRID_SPAN = vec3<i32>(16, 8, 16);
const GRID_LEAFY = 1u << 24u;     // 贴图有洞，透明处穿过去
const GRID_SHAPED = 3u << 24u;    // 盒子拼成的方块，材质里放的是盒子从哪一项开始、有几个
const GRID_LAMP_ONLY = 1u << 25u; // 不是整格的灯，材质里放的是两个盒子和亮处的颜色

fn grid_slot(chunk: vec3<i32>) -> i32 {
    let w = ((chunk % GRID_SPAN) + GRID_SPAN) % GRID_SPAN;
    return w.x + w.z * GRID_SPAN.x + w.y * GRID_SPAN.x * GRID_SPAN.z;
}

// 这一格的区块已经加载，内容还没写进来。
fn grid_waiting(v: vec3<i32>) -> bool {
    let chunk = v >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    return grid_slots[slot].mask.z != 0u && all(grid_slots[slot].chunk == chunk);
}

fn grid_cell(v: vec3<i32>) -> u32 {
    let chunk = v >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    // 网格边上还没读到的区块按露天的空气算。
    if any(grid_slots[slot].chunk != chunk) || grid_slots[slot].mask.z != 0u { return 15u << 16u; }
    let l = v & vec3<i32>(15);
    return grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
}

// 贴图第 `level` 层的颜色。编号与 surface.wgsl 相同，2048 起在第二页。
fn grid_tile(uv: vec2<f32>, tile: u32, level: f32) -> vec4<f32> {
    if tile >= PAGE { return textureSampleLevel(grid_tiles_more, grid_sampler, uv, tile - PAGE, level); }
    return textureSampleLevel(grid_tiles, grid_sampler, uv, tile, level);
}

// 粗糙的面朝四面八方反光：按粗糙度给法线随机偏一点，每个像素每帧不同，由时域累积平均成模糊的倒影。
fn scattered(n: vec3<f32>, alpha: f32, pixel: vec2<f32>, part: f32) -> vec3<f32> {
    if tracing.turn == 0. { return n; }
    let p = pixel + 5.588238 * tracing.turn;
    let a = fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
    let b = fract(a * 13. + 0.61803399 * tracing.turn);
    // 几条射线各占一圈。最外面那一成偏得太远，只会闪，不要。
    let q = (part + b) / tracing.rays * 0.9;
    let far = alpha * sqrt(q / (1. - q));
    let side = normalize(cross(n, select(vec3(0., 1., 0.), vec3(1., 0., 0.), abs(n.y) > 0.9)));
    let turn = a * 6.2831853 + part * 2.3999632;
    return normalize(n + (side * cos(turn) + cross(n, side) * sin(turn)) * far);
}

// 面上一点的贴图坐标，朝向和区块网格一致：侧面 u 向右、v 向下，顶底面沿 +X、+Z。
fn grid_uv(p: vec3<f32>, face: u32) -> vec2<f32> {
    switch face {
        case 0u: { return vec2(-p.z, -p.y); }
        case 1u: { return vec2(p.z, -p.y); }
        case 4u: { return vec2(p.x, -p.y); }
        case 5u: { return vec2(-p.x, -p.y); }
        default: { return p.xz; }
    }
}

struct Traced {
    light: vec3<f32>,
    found: f32, // 1 照到东西
    open: f32,  // 1 一路没有挡住，外面的天空看得见
}

// 射线碰到的面。`end` 见下面三个常量，只有碰到时其余几项才有意义。
struct Met {
    end: u32,
    cell: vec3<i32>,
    side: vec3<f32>,
    hit: vec3<f32>, // 相对相机所在那一格的角
    shown: vec3<f32>,
    glow: u32,
    unsure: bool, // 路上穿过了还没写进来的区块
}
const MET_NOTHING = 0u; // 走到头也没有挡住
const MET_BLOCK = 1u;
const MET_LIMIT = 2u;   // 步数用完了
// 不找灯时的 `lamp`，走不到的一格。
const NO_LAMP = vec3<i32>(2147483647);

const LAMP_DARK = vec3(0.2); // 灯上不发光的部分的颜色

// 一格里的灯。`o` 是起点相对这一格的角，`inv` 是方向的倒数。没碰到时 `t` 小于 0。
struct LampHit { t: f32, side: vec3<f32>, glow: bool }
fn lamp_hit(m: vec4<u32>, o: vec3<f32>, inv: vec3<f32>) -> LampHit {
    var best = LampHit(-1., vec3(0.), false);
    for (var k = 1; k < 3; k++) {
        let bits = m[k];
        if (bits >> 31u) == 0u { continue; }
        let five = vec3<u32>(0u, 5u, 10u);
        let low = vec3<f32>((vec3(bits) >> five) & vec3(31u)) / 32.;
        let high = vec3<f32>(((vec3(bits) >> (five + 15u)) & vec3(31u)) + 1u) / 32.;
        let a = (low - o) * inv;
        let b = (high - o) * inv;
        let enter = min(a, b);
        let leave = max(a, b);
        let t = max(enter.x, max(enter.y, enter.z));
        if t <= 0. || t > min(leave.x, min(leave.y, leave.z)) || (best.t >= 0. && t >= best.t) { continue; }
        var side = vec3(0., 0., -sign(inv.z));
        if enter.x == t { side = vec3(-sign(inv.x), 0., 0.); } else if enter.y == t { side = vec3(0., -sign(inv.y), 0.); }
        best = LampHit(t, side, (bits & (1u << 30u)) != 0u);
    }
    return best;
}

// 盒子拼成的方块一格里最多几个盒子，和 `SHAPE_BOXES` 一致。
const SHAPE_BOXES = 16;

// 一格里的盒子。参数同 `lamp_hit`，`cell` 的 26–31 位是连着哪几个方向，没连上的臂不算。
// 没碰到时 `t` 小于 0。`tiles` 是碰到的盒子的六面贴图。
struct ShapeHit { t: f32, side: vec3<f32>, tiles: vec3<u32> }
fn shape_hit(cell: u32, o: vec3<f32>, inv: vec3<f32>) -> ShapeHit {
    var best = ShapeHit(-1., vec3(0.), vec3(0u));
    let place = grid_materials[cell & 0xffffu].y;
    let five = vec3<u32>(0u, 5u, 10u);
    for (var k = 0u; k < u32(SHAPE_BOXES); k++) {
        if k >= (place >> 16u) { break; }
        let part = grid_materials[(place & 0xffffu) + k];
        let arm = (part.y >> 12u) & 7u;
        if arm > 0u && ((cell >> (25u + arm)) & 1u) == 0u { continue; }
        let low = vec3<f32>((vec3(part.x) >> five) & vec3(31u)) / 32.;
        let high = vec3<f32>(((vec3(part.x) >> (five + 15u)) & vec3(31u)) + 1u) / 32.;
        let a = (low - o) * inv;
        let b = (high - o) * inv;
        let enter = min(a, b);
        let leave = max(a, b);
        let t = max(enter.x, max(enter.y, enter.z));
        if t <= 0. || t > min(leave.x, min(leave.y, leave.z)) || (best.t >= 0. && t >= best.t) { continue; }
        var side = vec3(0., 0., -sign(inv.z));
        if enter.x == t { side = vec3(-sign(inv.x), 0., 0.); } else if enter.y == t { side = vec3(0., -sign(inv.y), 0.); }
        best = ShapeHit(t, side, part.yzw);
    }
    return best;
}

fn face_from(side: vec3<f32>) -> u32 {
    return select(select(4u + u32(side.z < 0.), 2u + u32(side.y < 0.), side.y != 0.), u32(side.x < 0.), side.x != 0.);
}

// `start` 相对相机，`dir` 是单位向量，`wide` 是每走一格倒影模糊开多少格，最远走 `reach` 格。
// `lamp` 是要找的灯在哪一格，走到就停；途中发光的方块不算挡住，和灯影图一致。
fn walk_grid(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32, lamp: vec3<i32>) -> Met {
    // 整格和零头分开算，离原点很远也不丢精度。
    let base = vec3<i32>(floor(g.eye_time.xyz));
    var met = Met(MET_NOTHING, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, false);
    let o = start + fract(g.eye_time.xyz);
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    let inv = 1. / d;
    let ahead = vec3<f32>(d > vec3(0.));
    var t = 0.;
    var side = vec3(0.);
    for (var i = 0; i < i32(tracing.steps); i++) {
        let p = o + d * (t + 0.0015);
        let v = base + vec3<i32>(floor(p));
        if all(v == lamp) { return met; }
        let chunk = v >> vec3<u32>(4u);
        let slot = grid_slot(chunk);
        var size = 1;
        if any(grid_slots[slot].chunk != chunk) || grid_slots[slot].filled == 0 {
            size = 16;
            met.unsure = met.unsure || (all(grid_slots[slot].chunk == chunk) && grid_slots[slot].mask.z != 0u);
        } else {
            let b = vec3<u32>(v & vec3<i32>(15)) >> vec3<u32>(2u);
            let bit = b.x + b.z * 4u + b.y * 16u;
            if (grid_slots[slot].mask[bit >> 5u] & (1u << (bit & 31u))) == 0u {
                size = 4;
            } else {
                let cell = grid_cell(v);
                if (cell & GRID_SHAPED) == GRID_SHAPED {
                    let part = shape_hit(cell, o - vec3<f32>(v - base), inv);
                    if part.t >= 0. {
                        let face = face_from(part.side);
                        let hit = o + d * part.t;
                        let tile = (part.tiles[face / 2u] >> (16u * (face & 1u))) & 0xfffu;
                        let level = log2(max(f32(textureDimensions(grid_tiles).x) * part.t * wide, 1.));
                        let tex = grid_tile(fract(grid_uv(hit, face)), tile, level);
                        if tex.a >= 0.5 {
                            // 盒子四周的光取这一格自己的；挡光的方块自己那格是黑的，取面外侧那格。
                            let own = v - vec3<i32>(part.side);
                            let dark = ((cell >> 16u) & 0xffu) == 0u;
                            return Met(MET_BLOCK, select(own, v, dark), part.side, hit, tex.rgb, 0u, met.unsure);
                        }
                    }
                } else if (cell & GRID_LAMP_ONLY) != 0u {
                    if lamp.x == NO_LAMP.x {
                        let m = grid_materials[cell & 0xffffu];
                        let part = lamp_hit(m, o - vec3<f32>(v - base), inv);
                        // 灯是小盒子，四周的光就取它自己这一格的。
                        if part.t >= 0. {
                            let shown = select(LAMP_DARK, unpack4x8unorm(m.w).rgb, part.glow);
                            return Met(MET_BLOCK, v - vec3<i32>(part.side), part.side, o + d * part.t, shown, select(0u, 1u, part.glow), met.unsure);
                        }
                    }
                } else if (cell & 0xffffu) != 0u && t > 0. {
                    let m = grid_materials[cell & 0xffffu];
                    let face = face_from(side);
                    let tile = (m[1u + face / 2u] >> (16u * (face & 1u))) & 0xffffu;
                    let hit = o + d * t;
                    let texels = f32(textureDimensions(grid_tiles).x) * t * wide;
                    let level = log2(max(texels, 1.));
                    let tex = grid_tile(fract(grid_uv(hit, face)), tile, level);
                    let glow = m.x >> 24u;
                    let passes = glow > 0u && lamp.x != NO_LAMP.x;
                    if ((cell & GRID_LEAFY) == 0u || tex.a >= 0.5) && !passes {
                        return Met(MET_BLOCK, v, side, hit, tex.rgb, glow, met.unsure);
                    }
                }
            }
        }
        // 走到这一块的边界。整数算边界，远处也不会卡在边上。
        let low = vec3<f32>((v & vec3<i32>(-size)) - base);
        let each = (low + ahead * f32(size) - o) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        side = -sign(d) * vec3<f32>(each <= vec3(t));
        // 正好穿过棱时只认一个面。
        if side.y != 0. { side = vec3(0., side.y, 0.); } else if side.x != 0. { side = vec3(side.x, 0., 0.); }
        if t > reach { break; }
    }
    if t <= reach { met.end = MET_LIMIT; }
    return met;
}

// 沿 `dir` 看过去有多亮。参数同上，`mover` 是这条线上最先碰到的会动的模型，方块挡在它前面时才看不见它。
fn trace_grid(start: vec3<f32>, dir: vec3<f32>, wide: f32, mover: BodySeen) -> Traced {
    let there = mover.body.t;
    let met = walk_grid(start, dir, wide, select(tracing.reach, there, there >= 0.), NO_LAMP);
    let block = met.end == MET_BLOCK && !met.unsure;
    if there >= 0. && !(block && dot(met.hit - fract(g.eye_time.xyz) - start, dir) < there) {
        return Traced(body_light(mover.body, start, dir, mover.shown), 1., 0.);
    }
    // 前面也许还挡着没写进来的方块，看见什么都不作数。
    if met.unsure { return Traced(vec3(0.), 0., 0.); }
    if met.end != MET_BLOCK { return Traced(vec3(0.), 0., select(0., 1., met.end == MET_NOTHING)); }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let light = grid_light(base, met.hit, met.cell + vec3<i32>(met.side), met.side, met.shown, met.glow);
    return Traced(light, 1., 0.);
}

// 照到的面有多亮，和画面里同一套光。`outer` 是面外侧那一格，天光和方块光取它的。
fn grid_light(base: vec3<i32>, hit: vec3<f32>, outer: vec3<i32>, n: vec3<f32>, shown: vec3<f32>, glow: u32) -> vec3<f32> {
    let air = grid_cell(outer);
    let lit = vec4(f32((air >> 16u) & 15u) / 15., f32((air >> 20u) & 15u) / 15., 0., 0.);
    let world = vec3<f32>(base) + hit;
    let c = albedo(shown);
    if glow > 0u && on(FX_LAMP) { return c * PLAIN_GLOW; }
    return c * received(world, n, lit, 0.85);
}

// 凹凸：按材质图的高度，在一格一格的像素之间走，走到哪格就画哪格，侧壁是干净的直面。
// 只改颜色和法线，不改深度，方块的轮廓仍是平的。
@group(1) @binding(2) var surfaces: texture_2d_array<f32>; // 粗糙度、金属、发光（开方）、高度，高度 0 表示没有材质图
@group(1) @binding(3) var details: texture_2d_array<f32>;  // 法线 xy、透光（高 4 位）、渗水（1 位）和像素级别（低 3 位）、缝隙遮蔽
// 第二页，见 surface.wgsl 的 tile_color。
@group(1) @binding(5) var surfaces_more: texture_2d_array<f32>;
@group(1) @binding(6) var details_more: texture_2d_array<f32>;

fn tile_grad(uv: vec2<f32>, tile: u32, x: vec2<f32>, y: vec2<f32>) -> vec4<f32> {
    if tile >= PAGE { return textureSampleGrad(tiles_more, tile_sampler, uv, tile - PAGE, x, y); }
    return textureSampleGrad(tiles, tile_sampler, uv, tile, x, y);
}
fn surface_grad(uv: vec2<f32>, tile: u32, x: vec2<f32>, y: vec2<f32>) -> vec4<f32> {
    if tile >= PAGE { return textureSampleGrad(surfaces_more, tile_sampler, uv, tile - PAGE, x, y); }
    return textureSampleGrad(surfaces, tile_sampler, uv, tile, x, y);
}
fn detail_grad(uv: vec2<f32>, tile: u32, x: vec2<f32>, y: vec2<f32>) -> vec4<f32> {
    if tile >= PAGE { return textureSampleGrad(details_more, tile_sampler, uv, tile - PAGE, x, y); }
    return textureSampleGrad(details, tile_sampler, uv, tile, x, y);
}
fn surface_load(p: vec2<i32>, tile: u32, level: i32) -> vec4<f32> {
    if tile >= PAGE { return textureLoad(surfaces_more, p, tile - PAGE, level); }
    return textureLoad(surfaces, p, tile, level);
}
fn detail_load(p: vec2<i32>, tile: u32, level: i32) -> vec4<f32> {
    if tile >= PAGE { return textureLoad(details_more, p, tile - PAGE, level); }
    return textureLoad(details, p, tile, level);
}

const RELIEF_DEPTH = 0.14;   // 高度 0 到 1 对应的格数
const RELIEF_NEAR = 14.;      // 从这么远开始变浅
const RELIEF_FAR = 24.;      // 到这里完全变平
const RELIEF_STEPS = 48;     // 绝大多数视线几步就停，只有贴着面看才走这么远
const RELIEF_SUN_STEPS = 24;

// 贴图坐标在世界里的样子：u、v 每走一格时世界位置怎么动，以及朝外的方向。
struct Frame { u: vec3<f32>, v: vec3<f32>, n: vec3<f32> }

// 用屏幕上相邻像素的差推出来，斜放的花瓣和叶簇也对。`n` 决定正反。
fn frame_of(at: vec3<f32>, uv: vec2<f32>, n: vec3<f32>) -> Frame {
    let px = dpdx(at);
    let py = dpdy(at);
    let ux = dpdx(uv);
    let uy = dpdy(uv);
    let area = ux.x * uy.y - ux.y * uy.x;
    if abs(area) < 1e-12 { return Frame(vec3(0.), vec3(0.), n); }
    return Frame((px * uy.y - py * ux.y) / area, (py * ux.x - px * uy.x) / area, n);
}

// 方向换到贴图坐标：xy 沿 u、v，z 朝外。
fn to_tile(f: Frame, d: vec3<f32>) -> vec3<f32> {
    return vec3(dot(d, f.u) / max(dot(f.u, f.u), 1e-6), dot(d, f.v) / max(dot(f.v, f.v), 1e-6), dot(d, f.n));
}

// 透光、渗水和像素级别挤在一个通道里，整层同一个值，取样不会混。
fn thinness(packed: f32) -> f32 { return f32(u32(packed * 255. + 0.5) >> 4u) / 15.; }

// 草皮和布这样的面，水会渗下去或挂在细丝上，只变湿，不积成一片水。
fn soaks_up(packed: f32) -> bool { return (u32(packed * 255. + 0.5) & 8u) != 0u; }

// 小贴图放大后，画上去的一个像素是一块相同的像素。在缩小后的那一级走，一步正好一块。
fn drawn_level(tile: u32) -> i32 {
    return i32(u32(detail_load(vec2(0), tile, 0).z * 255. + 0.5) & 7u);
}

fn hollow(cell: vec2<i32>, tile: u32, side: i32, level: i32) -> f32 {
    let p = ((cell % side) + side) % side;
    let h = surface_load(p, tile, level).a;
    return sunken(h);
}

// 材质图的高度换成凹下去多少格，没有材质图时是 0。
fn sunken(h: f32) -> f32 { return select((1. - h) * RELIEF_DEPTH, 0., h == 0.); }

// 这张贴图有没有材质图。没有时整张的高度都是 0，看一个像素就够。
fn mapped(tile: u32) -> bool { return surface_load(vec2(0), tile, 0).a > 0.; }

struct Relief {
    uv: vec2<f32>,
    // 撞在侧壁上时朝外的方向，贴图坐标；否则为零。
    wall: vec2<f32>,
    deep: f32,
    // 侧壁有多高，单位格。
    rise: f32,
}

// 视线从表面进来，落在哪一格的哪个高度。`d` 是贴图坐标里的视线方向，z 为负。
fn sink(uv: vec2<f32>, d: vec3<f32>, tile: u32, shrink: f32) -> Relief {
    let level = drawn_level(tile);
    let side = i32(textureDimensions(surfaces, level).x);
    let size = f32(side);
    let go = d.xy / max(-d.z, 0.05) * size; // 每深一格横移多少像素
    let start = uv * size;
    var cell = vec2<i32>(floor(start));
    let turn = select(vec2(-1), vec2(1), go >= vec2(0.));
    let pace = 1. / max(abs(go), vec2(1e-5));
    // 走到下一条竖线、横线时的深度。
    var next = (select(start - floor(start), floor(start) + 1. - start, go >= vec2(0.))) * pace;
    var z = 0.;
    var wall = vec2(0.);
    var landed = false;
    var above = 0.; // 上一格的底有多深
    var rise = 0.;
    for (var k = 0; k < RELIEF_STEPS; k++) {
        let floor_at = hollow(cell, tile, side, level) * shrink;
        // 进来时已经低于这格的表面，就是撞上了它的侧壁。
        if z > floor_at + 1e-5 { landed = true; rise = above - floor_at; break; }
        wall = vec2(0.);
        above = floor_at;
        let leave = min(next.x, next.y);
        if leave >= floor_at { z = floor_at; landed = true; break; }
        z = leave;
        if next.x < next.y {
            cell.x += turn.x;
            next.x += pace.x;
            wall = vec2(-f32(turn.x), 0.);
        } else {
            cell.y += turn.y;
            next.y += pace.y;
            wall = vec2(0., -f32(turn.y));
        }
    }
    // 走不完就当落在这一格的底上，不画悬空的侧壁。
    if !landed { wall = vec2(0.); }
    // 取这一格里的点，侧壁上的点正好在格线上，往里收一点。
    let low = vec2<f32>(cell);
    let p = clamp(start + go * z, low + 0.02, low + 0.98);
    return Relief(p / size, wall, z, rise);
}

// 从落点朝太阳走，看旁边的凸起挡不挡得住。`l` 是贴图坐标里指向太阳的方向，z 为正。
fn relief_sun(base: Relief, l: vec3<f32>, tile: u32, shrink: f32) -> f32 {
    if l.z <= 0.01 || base.deep <= 0. { return 1.; }
    let level = drawn_level(tile);
    let side = i32(textureDimensions(surfaces, level).x);
    let size = f32(side);
    let go = l.xy / l.z * size;
    let start = base.uv * size + base.wall * 0.03;
    var cell = vec2<i32>(floor(start));
    let turn = select(vec2(-1), vec2(1), go >= vec2(0.));
    let pace = 1. / max(abs(go), vec2(1e-5));
    var next = (select(start - floor(start), floor(start) + 1. - start, go >= vec2(0.))) * pace;
    for (var k = 0; k < RELIEF_SUN_STEPS; k++) {
        let risen = min(next.x, next.y);
        let z = base.deep - risen;
        if z <= 0. { return 1.; }
        if next.x < next.y {
            cell.x += turn.x;
            next.x += pace.x;
        } else {
            cell.y += turn.y;
            next.y += pace.y;
        }
        if z > hollow(cell, tile, side, level) * shrink + 1e-4 { return 0.; }
    }
    // 太阳几乎贴着面，走这么远还没出坑，算照不到。
    return 0.;
}

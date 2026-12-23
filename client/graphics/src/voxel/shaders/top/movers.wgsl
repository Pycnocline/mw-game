// 倒影里会动的模型：玩家（第一人称时自己也在）、生物、掉落物和载具。
// 它们不在体素网格里，每帧把面排成一棵包围盒树送来，布局见 voxel/movers.rs：
// 第 0 项是节点数和第一个面在哪一项，然后每个节点两项、每个面三项。
// 打光和半透明的第 1 组在同一个编号上绑它。没有模型时节点数为 0，一步不走。
@group(1) @binding(13) var<storage, read> movers: array<vec4<u32>>;

const MOVER_NODES = 384;   // 一条射线最多看几个节点，正常几十个就走完
const MOVER_NEAR = 0.002;  // 比这还近的是射线出发的那个面
const MOVER_HOLES = 3;     // 最多穿过几层贴图上的洞
const MOVER_WAKE = 0.12;   // 离模型的盒子这么近也算擦过：它上一帧可能就在这里，单位格

// 这个像素的射线有没有擦过会动的模型。
var<private> mover_brushed: bool;

fn any_movers() -> bool { return movers[0].x > 0u; }

// 射线碰到的面。`t` 小于 0 是没碰到。
struct Body {
    t: f32,
    n: vec3<f32>,
    uv: vec2<f32>,
    drawn: f32,      // 一格里有几张贴图那么宽，挑清晰度用
    look: u32,       // 贴图、标志、遮蔽
    light: u32,      // 高 16 位是方块光、天光
}
const NO_BODY = Body(-1., vec3(0.), vec2(0.), 1., 0u, 0u);

fn mover_uv(bits: u32, look: u32) -> vec2<f32> {
    let uv = vec2(f32(bits & 255u), f32((bits >> 8u) & 255u));
    return select(uv, uv / 32., ((look >> 16u) & FINE_UV) != 0u);
}

// 面 `k` 上离射线最近的一点；在面外、背对射线或不在 `low` 到 `high` 之间时 t 小于 0。
fn meet_quad(k: u32, o: vec3<f32>, d: vec3<f32>, low: f32, high: f32) -> Body {
    let at = movers[movers[0].y + k * 3u];
    let one = movers[movers[0].y + k * 3u + 1u];
    let two = movers[movers[0].y + k * 3u + 2u];
    let a = bitcast<vec3<f32>>(one.xyz);
    let b = bitcast<vec3<f32>>(two.xyz);
    let n = cross(a, b);
    let facing = dot(n, d);
    if facing >= 0. { return NO_BODY; }
    let from_o = bitcast<vec3<f32>>(at.xyz) - o;
    let t = dot(from_o, n) / facing;
    if t <= low || t >= high { return NO_BODY; }
    let p = d * t - from_o;
    let nn = dot(n, n);
    let x = dot(cross(p, b), n) / nn;
    let y = dot(cross(a, p), n) / nn;
    if x < 0. || y < 0. || x > 1. || y > 1. { return NO_BODY; }
    let uv = mover_uv(one.w, at.w);
    let across = mover_uv(one.w >> 16u, at.w) - uv;
    let along = mover_uv(two.w, at.w) - uv;
    let drawn = max(length(across) / length(a), length(along) / length(b));
    return Body(t, n / sqrt(nn), uv + across * x + along * y, drawn, at.w, two.w);
}

// 从 `start`（相对相机）沿单位向量 `dir`，在 `low` 到 `high` 格之间最先碰到哪个面。
fn meet_mover(start: vec3<f32>, dir: vec3<f32>, low: f32, high: f32) -> Body {
    var best = NO_BODY;
    var far = high;
    let o = start + g.eye_time.xyz;
    let d = select(dir, vec3(1e-6), abs(dir) < vec3(1e-6));
    let inv = 1. / d;
    let count = movers[0].x;
    var i = 0u;
    for (var k = 0; k < MOVER_NODES; k++) {
        if i >= count { break; }
        let lo = movers[1u + 2u * i];
        let hi = movers[2u + 2u * i];
        let a = (bitcast<vec3<f32>>(lo.xyz) - o) * inv;
        let b = (bitcast<vec3<f32>>(hi.xyz) - o) * inv;
        let enter = min(a, b);
        let leave = max(a, b);
        // 平平的一片盒子没有厚度，留一点余量。
        let slack = MOVER_WAKE * abs(inv);
        let t = max(enter.x - slack.x, max(enter.y - slack.y, enter.z - slack.z));
        let out = min(leave.x + slack.x, min(leave.y + slack.y, leave.z + slack.z));
        if t > min(far, out) || out < low {
            i = lo.w;
            continue;
        }
        let held = hi.w >> 24u;
        mover_brushed = mover_brushed || held > 0u;
        for (var q = 0u; q < 4u; q++) {
            if q >= held { break; }
            let one = meet_quad((hi.w & 0xffffffu) + q, o, d, low, far);
            if one.t >= 0. {
                best = one;
                far = one.t;
            }
        }
        // 先序排列：里层的节点紧跟在后面，叶子的下一个就是跳过它以后的那个。
        i += 1u;
    }
    return best;
}

// `at`（相对相机）是不是在某个模型的面上。画面里的一点属于会动的模型时，画面只看得见它朝镜头的那一面，
// 倒影要的往往是另一面，不能拿来用。
fn on_mover(at: vec3<f32>) -> bool {
    let p = at + g.eye_time.xyz;
    let slack = 0.015 + length(at) * 0.002;
    let count = movers[0].x;
    var i = 0u;
    for (var k = 0; k < MOVER_NODES; k++) {
        if i >= count { break; }
        let lo = movers[1u + 2u * i];
        let hi = movers[2u + 2u * i];
        if any(p < bitcast<vec3<f32>>(lo.xyz) - slack) || any(p > bitcast<vec3<f32>>(hi.xyz) + slack) {
            i = lo.w;
            continue;
        }
        let held = hi.w >> 24u;
        for (var q = 0u; q < 4u; q++) {
            if q >= held { break; }
            let first = movers[0].y + ((hi.w & 0xffffffu) + q) * 3u;
            let a = bitcast<vec3<f32>>(movers[first + 1u].xyz);
            let b = bitcast<vec3<f32>>(movers[first + 2u].xyz);
            let away = p - bitcast<vec3<f32>>(movers[first].xyz);
            let n = cross(a, b);
            let nn = dot(n, n);
            let x = dot(cross(away, b), n) / nn;
            let y = dot(cross(a, away), n) / nn;
            let edge = slack / vec2(length(a), length(b));
            if abs(dot(away, n)) < slack * sqrt(nn) && x > -edge.x && x < 1. + edge.x && y > -edge.y && y < 1. + edge.y {
                return true;
            }
        }
        i += 1u;
    }
    return false;
}

fn body_tile(b: Body) -> u32 { return b.look & 0xffffu; }

// 贴图取第几级。`away` 是倒影离镜头一共多远，`wide` 是每走一格模糊开多少格。
// `size` 是一张贴图边长多少像素。
fn body_level(b: Body, size: f32, away: f32, wide: f32) -> f32 {
    return log2(max(size * b.drawn * max(b.t * wide, away * 0.0007), 1.));
}

// 碰到的面有多亮，和主画面里直接看它时同一套光。`shown` 是贴图的颜色。
fn body_light(b: Body, start: vec3<f32>, dir: vec3<f32>, shown: vec3<f32>) -> vec3<f32> {
    let flags = (b.look >> 16u) & 255u;
    let ao = b.look >> 24u;
    let c = albedo(hurt_rgb(shown, hurt_level(flags, ao)));
    if (flags & EMISSIVE) != 0u && on(FX_LAMP) { return c * PLAIN_GLOW; }
    let lit = vec4(f32(b.light >> 24u), f32((b.light >> 16u) & 255u), 0., 0.) / 255.;
    let world = start + dir * b.t + g.eye_time.xyz;
    return c * received(world, b.n, lit, select(AO[ao & 3u], 1., is_hurt(flags)));
}

// 碰到的模型和那一点的颜色。
struct BodySeen { body: Body, shown: vec3<f32> }

// 打光通道里用：最先碰到的模型，贴图上的洞穿过去。
fn mover_ahead(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32) -> BodySeen {
    if !any_movers() { return BodySeen(NO_BODY, vec3(0.)); }
    var low = MOVER_NEAR;
    for (var k = 0; k < MOVER_HOLES; k++) {
        let b = meet_mover(start, dir, low, reach);
        if b.t < 0. { break; }
        let size = f32(textureDimensions(grid_tiles).x);
        let tex = grid_tile(b.uv, body_tile(b), body_level(b, size, length(start) + b.t, wide));
        if tex.a >= 0.5 { return BodySeen(b, tex.rgb); }
        low = b.t;
    }
    return BodySeen(NO_BODY, vec3(0.));
}

// 玻璃和冰里自己的样子：rgb 是亮度，a 是走了多远，没有时小于 0。这一步读不到体素网格，不知道中间有没有墙，
// 只认镜头跟前的身体：看得见这块玻璃，它们之间就没有东西挡着。
const SELF_NEAR = 2.5;
fn self_in_glass(start: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    if !any_movers() { return vec4(-1.); }
    var low = MOVER_NEAR;
    for (var k = 0; k < MOVER_HOLES; k++) {
        let b = meet_mover(start, dir, low, length(start) + SELF_NEAR);
        if b.t < 0. || length(start + dir * b.t) > SELF_NEAR { break; }
        let tile = body_tile(b);
        let level = body_level(b, f32(textureDimensions(tiles).x), length(start) + b.t, 0.002);
        var tex: vec4<f32>;
        if tile >= PAGE { tex = textureSampleLevel(tiles_more, tile_sampler, b.uv, tile - PAGE, level); }
        else { tex = textureSampleLevel(tiles, tile_sampler, b.uv, tile, level); }
        if tex.a >= 0.5 { return vec4(body_light(b, start, dir, tex.rgb), b.t); }
        low = b.t;
    }
    return vec4(-1.);
}

// 把自己叠到玻璃的倒影上。`echo` 是画面里找到的东西，比自己近的留着。
fn with_self(mirrored: vec3<f32>, start: vec3<f32>, dir: vec3<f32>, echo: Echo) -> vec3<f32> {
    let me = self_in_glass(start, dir);
    if me.a < 0. { return mirrored; }
    let nearer = echo.seen * f32(length(echo.at - start) < me.a);
    return mix(me.rgb, mirrored, nearer);
}

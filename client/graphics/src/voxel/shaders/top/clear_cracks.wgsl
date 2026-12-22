// 冰里面的裂纹和气泡。裂纹是立在冰里的一片片薄面：地面划成不规则的小块，视线从一块走进
// 另一块，就是穿过了一道裂纹。换块的地方才算，所以看到的是连续的面，不是一层层错开的线。
const CRACK_STEPS = 22;
const CRACK_DEEP = 2.4;   // 看进去多深
const CRACK_FAR = 40.;    // 这么远以外不再往里看，只留平均的发白
const LINE_FAR = 110.;    // 冰面上的裂口看得到多远
const BUBBLE_CELL = 0.34;

struct Block {
    id: vec2<i32>,
    next: vec2<i32>,
    gap: f32, // 离最近那条边多远
}

// `p` 落在哪一小块里。
fn block_at(p: vec2<f32>) -> Block {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    var b = Block(cell, cell, 0.);
    var one = 9.;
    var two = 9.;
    var centre = vec2(0.);
    var other = vec2(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = cell + vec2(x, y);
            let seed = vec2(cell_hash(c), cell_hash(c + vec2(371, 113)));
            let at = vec2(f32(x), f32(y)) + 0.1 + 0.8 * seed;
            let d = distance(at, f);
            if d < one {
                two = one;
                b.next = b.id;
                other = centre;
                one = d;
                centre = at;
                b.id = c;
            } else if d < two {
                two = d;
                b.next = c;
                other = at;
            }
        }
    }
    b.gap = (two * two - one * one) / (2. * max(distance(centre, other), 1e-3));
    return b;
}

// 连续的随机起伏，0 到 1。
fn smooth_noise(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3. - 2. * f);
    return mix(mix(cell_hash(c), cell_hash(c + vec2(1, 0)), s.x),
        mix(cell_hash(c + vec2(0, 1)), cell_hash(c + vec2(1, 1)), s.x), s.y);
}

// 裂纹面微微弯着往下走。
fn crack_plan(p: vec3<f32>, size: f32) -> vec2<f32> {
    let bend = vec2(sin(p.y * 1.3 + p.z * 0.7), cos(p.y * 1.1 + p.x * 0.8)) * 0.05;
    let ragged = vec2(smooth_noise(p.xz * 2.3), smooth_noise(p.zx * 2.3 + 17.)) * 0.07;
    return (p.xz + bend + ragged) / size;
}

// 两块之间的裂纹有多明显：有的没裂开，其余深浅不一，往深处渐渐没了。
fn crack_shown(a: vec2<i32>, b: vec2<i32>, p: vec3<f32>, deep: f32) -> f32 {
    let pair = a + b;
    // 成片地裂：有的地方密，有的地方整块完好，铺满一片湖也不像渔网。
    let luck = cell_hash(pair * 3 + vec2(7, 59)) + 1.3 * (smooth_noise(p.xz * 0.11 + 5.) - 0.55);
    let long = 0.35 + 1.9 * cell_hash(pair * 5 + vec2(211, 23));
    let streak = smooth_noise(vec2((p.x + p.z) * 5., p.y * 1.7));
    return smoothstep(0.3, 0.6, luck) * (1. - smoothstep(0.1, 1., deep / long)) * (0.4 + 0.6 * streak);
}

// 冰里的花纹按贴图的像素格来画：落在同一格里的像素都从格子中心往里看，看到的是同一样东西。
struct Texel {
    own: vec3<f32>,  // 格子中心，在冰自己的空间里
    wide: f32,       // 一格多宽
    coarse: f32,     // 放粗了几倍
}

// `n` 是面朝哪边，`fine` 是一格方块上画几个像素，`width` 是屏幕像素的长边盖住几格。
// 像素比屏幕还细时成倍放粗，远处才不会闪；两档之间一格一格地换，看不到分界线。
fn texel_of(p: vec3<f32>, n: vec3<f32>, fine: f32, width: f32) -> Texel {
    let level = min(max(log2(width * fine) + 0.5, 0.), log2(fine));
    let low = floor(level);
    let big = vec3<i32>(floor(p * fine / exp2(low + 1.) + 1e-3));
    let flat_big = select(select(big.xy, big.zy, abs(n.x) > 0.5), big.xz, abs(n.y) > 0.5);
    let up = cell_hash(flat_big + vec2(83, 47)) < smoothstep(0.1, 0.9, level - low);
    let coarser = min(exp2(low + select(0., 1., up)), fine);
    let per = fine / coarser;
    let snapped = (floor(p * per + 1e-3) + 0.5) / per;
    return Texel(mix(snapped, p, abs(n)), 1. / per, coarser);
}

// 冰面上薄薄的霜：一片一片，分几档深浅，边上带零散的像素。
fn frost_at(t: Texel, n: vec3<f32>) -> f32 {
    let q = select(select(t.own.xy, t.own.zy, abs(n.x) > 0.5), t.own.xz, abs(n.y) > 0.5);
    let patches = 0.65 * smooth_noise(q * 0.9 + 31.) + 0.35 * smooth_noise(q * 3.1);
    let loose = cell_hash(vec2<i32>(floor(q / t.wide))) - 0.5;
    return floor(clamp((patches - 0.42) * 2.6 + loose * 0.35 / t.coarse, 0., 0.99) * 4.) / 3.;
}

struct Inner {
    white: f32, // 裂纹和气泡朝眼睛散出来的份额，已扣掉路上的损失
    left: f32,  // 后面的光还剩几成
}

// 从冰面 `start` 沿 `dir` 往里看 `path` 格。`fade` 是冰每格损失多少，`width` 是像素宽几格。
fn inner_of(start: vec3<f32>, dir: vec3<f32>, path: f32, fade: f32, width: f32, away: f32) -> Inner {
    var o = Inner(0., 1.);
    let seen = 1. - smoothstep(CRACK_FAR * 0.5, CRACK_FAR, away);
    let lines = 1. - smoothstep(LINE_FAR * 0.4, LINE_FAR, away);
    let reach = min(path, CRACK_DEEP);
    if lines > 0. && reach > 0. {
        for (var layer = 0; layer < 2; layer++) {
            let size = select(0.85, 2.7, layer == 0);
            let full = select(0.05, 0.17, layer == 0);
            let strength = full * seen;
            if seen <= 0. && layer == 1 { break; }
            var last = block_at(crack_plan(start, size));
            // 冰面上露出来的裂口是一条亮线。
            // 大约一格像素宽，不做渐变，和方块贴图一样是一格格画出来的。
            let line = step(last.gap * size, width * 0.55) * min(1., pow(0.05 / max(width, 1e-4), 0.6));
            let open = line * crack_shown(last.id, last.next, start, 0.) * full * select(seen, lines, layer == 0) * 4.;
            o.white += o.left * open;
            o.left *= 1. - open;
            let across = max(length(dir.xz), 0.12);
            let steps = select(CRACK_STEPS / 2, CRACK_STEPS, layer == 0);
            var before = select(reach, 0., seen > 0.);
            for (var k = 1; k <= steps; k++) {
                if before >= reach { break; }
                // 离边还远就大步走，走到边上再细走：既不漏掉小块，也不用抖动去遮。
                let t = min(before + max(last.gap * size * 0.9 / across, reach / f32(steps) * 0.3), reach);
                let now = block_at(crack_plan(start + dir * t, size));
                if any(now.id != last.id) {
                    // 两头离边各多远，按比例找到穿过去的地方。
                    let at = mix(before, t, last.gap / max(last.gap + now.gap, 1e-4));
                    let p = start + dir * at;
                    let veil = crack_shown(last.id, now.id, p, at) * strength;
                    o.white += o.left * veil * exp(-fade * at);
                    o.left *= 1. - veil;
                }
                last = now;
                before = t;
            }
        }
        if seen > 0. {
            let foam = bubbles(start, dir, reach, fade, width) * seen;
            o.white += o.left * foam;
            o.left *= 1. - foam;
        }
    }
    let haze = 0.05 * (1. - seen) * min(path, 1.);
    o.white += haze;
    o.left *= 1. - haze;
    return o;
}

// 一串串小气泡：每个小格子里最多一个，看视线从它旁边多近擦过。
fn bubbles(start: vec3<f32>, dir: vec3<f32>, reach: f32, fade: f32, width: f32) -> f32 {
    var sum = 0.;
    for (var k = 0; k < 6; k++) {
        let t = (f32(k) + 0.5) * BUBBLE_CELL * 0.8;
        if t > reach { break; }
        let cell = floor((start + dir * t) / BUBBLE_CELL);
        let c = vec2<i32>(cell.xz);
        // 气泡往上冒时冻住，同一列里常常连着好几个。
        if cell_hash(c + vec2(19, 401)) < 0.88 { continue; }
        let id = c * 7 + vec2(i32(cell.y) * 13, i32(cell.y) * 29);
        let luck = cell_hash(id);
        if luck < 0.5 { continue; }
        // 大多很小，偶尔有个大的。
        let big = 2. * luck - 1.;
        let size = 0.012 + 0.06 * big * big * big;
        let centre = (cell + 0.15 + 0.7 * vec3(mix(cell_hash(c), cell_hash(id + vec2(9, 2)), 0.4), cell_hash(id + vec2(3, 5)), mix(cell_hash(c + vec2(41, 7)), cell_hash(id + vec2(1, 8)), 0.4))) * BUBBLE_CELL;
        let to = centre - start;
        let along = dot(to, dir);
        let miss = length(to - dir * along);
        // 气泡边上全反射，中间透亮。小的就是一个像素。
        let edge = max(width, 0.002);
        let disc = step(miss, max(size, edge * 0.55));
        let rim = select(1., 0.3, size > edge * 1.2 && miss < size - edge * 0.8);
        sum += disc * rim * step(0., along) * step(along, reach) * exp(-fade * along) * min(1., size / edge);
    }
    return min(sum * 0.6, 0.7);
}

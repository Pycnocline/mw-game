// 树冠：树叶方块的面和罩在外面的叶簇。一格是许多朝向杂乱的叶子，不映天，也不整片朝上；
// 叶子疏密不匀，明暗按一团一团的起伏走，背着太阳看也分得出团块。

// 天光在枝叶间来回散几次才出来，比单层叶子亮这么多，也更绿。
const CANOPY_ROOM = vec3(1.6, 1.7, 1.1);
// 阴天漏进树冠深处的散光是头顶天光的几倍，叶子之间来回反射也算在内。
const CANOPY_DEEP = vec3(3.6, 3.1, 1.4);
// 团块最暗处还剩几成光。
const CLUMP_DARK = 0.3;
// 远处的树冠挖掉几成。
const FAR_GAPS = 0.27;
// 远处树冠的顶面比正侧面亮这么多倍。
const CROWN_LIT = 2.8;
// 枝叶挡着枝叶，光还能从缝里绕进来，遮蔽最多压到几成。
const CANOPY_LEAST = 0.55;

// 是不是树冠：写几何贴图时把整格乱叶子的粗糙度记成 1，自带的贴图里别的叶子到不了。
fn canopied(s: Skin) -> f32 { return select(0., smoothstep(0.96, 0.99, s.rough), s.thin > 0.); }

// 写几何贴图时问的：透光的整格方块，或者叶簇。花瓣也是贴片，它的 v 从 1 起；草片的 `sunk` 不是负数。
fn in_canopy(i: Solid, slant: bool, sunk: f32) -> bool {
    if (i.flags & CARD) != CARD { return !slant; }
    return sunk < 0. && i.uv.y < 1.;
}

// 颜色越浅，来回反射越接近把光全还出来，不能超过照进来的。
fn canopy_room(c: vec3<f32>) -> vec3<f32> { return CANOPY_ROOM / (1. + (CANOPY_ROOM - 1.) * c); }

// 直接见不到天的枝叶靠别处漏进来的散光，这是天光的下限。阴天整片天都在发光，漏进来的最多；
// 晴天的光大多从一个方向来，少得多。天光传不到的地方没有。
fn leaked_in(c: vec3<f32>, open: f32) -> vec3<f32> {
    let share = CANOPY_ROOM * CANOPY_DEEP * mix(0.35, 1., day.cloud.w);
    return sky_on(vec3(0., 1., 0.)) * share / (1. + share * c) / canopy_room(c) * smoothstep(0.1, 0.5, open);
}

// 三维的起伏，0 到 1，每 `down` 格方块分成 `up` 份。整格用整数算，走到多远都不碎、不跳。
fn puff(base: vec3<i32>, local: vec3<f32>, up: i32, down: i32) -> f32 {
    let k = base * up;
    let rest = ((k % down) + down) % down;
    let q = (vec3<f32>(rest) + local * f32(up)) / f32(down);
    let c = (k - rest) / down + vec3<i32>(floor(q));
    let t = q - floor(q);
    let s = t * t * (3. - 2. * t);
    var level: array<f32, 2>;
    for (var j = 0; j < 2; j++) {
        let p = c.xz + (c.y + j) * vec2(37, 101);
        level[j] = mix(mix(cell_hash(p), cell_hash(p + vec2(1, 0)), s.x),
            mix(cell_hash(p + vec2(0, 1)), cell_hash(p + vec2(1, 1)), s.x), s.z);
    }
    return mix(level[0], level[1], s.y);
}

// 相对相机的一点落在团块的亮处还是暗处，乘在遮蔽上。大团约 1.6 格，小团约半格。
fn clumped(at: vec3<f32>) -> f32 {
    let eye = floor(g.eye_time.xyz);
    let base = vec3<i32>(eye) + vec3(g.origin.x, 0, g.origin.z) * 4096;
    let local = at + (g.eye_time.xyz - eye);
    let lush = puff(base, local, 5, 8) * 0.65 + puff(base, local, 20, 11) * 0.35;
    return mix(CLUMP_DARK, 1., smoothstep(0.32, 0.66, lush));
}

// 远处看不清枝叶，靠顶亮底暗显出树冠是圆的：顶面迎着天，底面背着天。只乘天光，灯和太阳照旧。
fn crowned(face: vec3<f32>, to: vec3<f32>) -> f32 {
    return mix(1., select(1. + 0.3 * face.y, mix(1., CROWN_LIT, face.y), face.y > 0.), smoothstep(25., 60., length(to)));
}

// 这个区块的内层面要不要省：近处叶子上的孔看得清，全省掉就从孔里看穿一棵空心树。按整个区块定，一个面的四角才一致。
fn shell_only(inst: u32) -> bool { return length(settled(origins[inst].xyz + 8.) - g.eye_time.xyz) > 32.; }

// 不远不近的树叶方块：贴图上的小孔前后凑巧对上，就漏出一个孤零零的亮点。这一段不留孔，补成深处的叶子；
// 轮廓由外面的叶簇撑着。走近了孔够大，看着就是孔；远了另挖小孔，见 `far_gap`。
fn plugged(drawn: f32) -> bool { return drawn > 0.12 && drawn < 0.55; }

// 远处的树叶方块外面没有叶簇，贴图上的小孔也缩没了，整棵树成了实心的方块堆。树冠只画外壳，这里再挖出密密的小孔，
// 看得见后面。孔按八分之一格一块，疏密随团块变；再远一块不到一个像素，换成四分之一格，更远就不挖。
// `drawn` 是正对着看时一个像素盖住几个画上去的像素，同一棵树的各面一起变；`wide` 是一个像素最宽处盖住几格方块。
fn far_gap(at: vec3<f32>, n: vec3<f32>, drawn: f32, wide: f32) -> bool {
    let part = smoothstep(0.45, 0.65, drawn) * (1. - smoothstep(0.2, 0.3, wide));
    if part <= 0. { return false; }
    let eye = floor(g.eye_time.xyz);
    let base = vec3<i32>(eye) + vec3(g.origin.x, 0, g.origin.z) * 4096;
    let local = at + (g.eye_time.xyz - eye) - n * 0.02;
    let fine = select(4, 8, wide < 0.11);
    let c = base * fine + vec3<i32>(floor(local * f32(fine)));
    let loose = mix(0.5, 1.5, smoothstep(0.3, 0.7, puff(base, local, 2, 3)));
    return cell_hash(c.xz + c.y * vec2(37, 101)) < FAR_GAPS * loose * part;
}

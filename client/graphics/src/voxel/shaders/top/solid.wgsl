// 最高档第一步：不透明方块只写几何和材质，不打光。像素只留最前面的一层，后面的打光只算一次。
struct Solid {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) normal: vec3<f32>,
    @location(3) light: vec3<f32>,   // 天光、方块光、遮蔽
    @location(4) @interpolate(flat) flags: u32,
    @location(5) at: vec3<f32>,      // 相对相机的位置
    @location(6) @interpolate(flat) face: u32,
    @location(7) block: f32,         // 这一格真正的方块光，发光的方块也不当成最亮
    @location(8) @interpolate(flat) hurt: f32,
}
// 四张薄贴图，格式见 voxel/deferred.rs。
struct Layers {
    @location(0) albedo: vec4<f32>,  // 显示空间的颜色；a 是面法线的编号（normal_of）除以 255，转过角度的模型记 TURNED，大环记 LOFTY
    @location(1) shape: vec4<f32>,   // xy 折成正方形的像素法线，z 遮蔽（含缝隙），a 凹凸自己投下的影子（1 照得到）
    @location(2) light: vec4<f32>,   // 天光、方块光、发光（开方，1 是 64 倍）、透光
    @location(3) material: vec4<f32>,// 粗糙度、金属、灯的高光（开方，1 是 LAMP_SHINE）、湿润
}
// 面不朝着编号能表示的方向，打光时改看像素法线；LOFTY 是大环上的面，见 air.wgsl。
const TURNED = 255u;
const LOFTY = 254u;

// 顶点要插值的部分，不透明和半透明共用。
fn surface_of(i: In, world: vec3<f32>, normal: vec3<f32>) -> Solid {
    let flags = i.a.w >> 2u;
    var o: Solid;
    o.clip = on_film(world);
    o.at = world - g.eye_time.xyz;
    // 会动的部件和格子自己带着转角，编号说的是转动之前的方向。门槛要窄，慢慢转起来时明暗才不会跳。
    o.face = select(TURNED, i.a.x, dot(normal, normal_of(i.a.x)) > 0.99999);
    if space.ring.z > 0. { o.face = select(TURNED, LOFTY, space.ring.z > 1.); }
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    o.normal = normal;
    o.block = f32(i.l.z) / 255.;
    o.light = vec3(f32(i.l.w) / 255., select(o.block, 1., (flags & EMISSIVE) != 0u), select(AO[i.a.w & 3u], 1., is_hurt(flags)));
    o.hurt = hurt_level(flags, i.a.w & 3u);
    o.flags = flags;
    return o;
}

@vertex fn solid_vs(i: In, @builtin(instance_index) inst: u32) -> Solid {
    return surface_of(i, placed(i, inst), face_normal(i, inst));
}

@vertex fn part_solid_vs(i: In, m: Part) -> Solid {
    return surface_of(part_lit(i, m), part_place(m, i.pos), part_normal(m, normal_of(i.a.x)));
}

// 单位向量和正方形上一点互换：先投到八面体，再把下半边翻到四角。
fn fold(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let q = select((1. - abs(p.yx)) * select(vec2(-1.), vec2(1.), p >= vec2(0.)), p, n.z >= 0.);
    return q * 0.5 + 0.5;
}

fn unfold(q: vec2<f32>) -> vec3<f32> {
    let p = q * 2. - 1.;
    var n = vec3(p, 1. - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.);
    n.x += select(t, -t, n.x >= 0.);
    n.y += select(t, -t, n.y >= 0.);
    return normalize(n);
}

// 灯的高光最多记到正常受光的多少倍。
const LAMP_SHINE = 16.;
// 没有材质图、只有游戏说它在发光的方块，按这个倍数亮。
const PLAIN_GLOW = 2.4;
const LEAF_ROUGH = 0.7;
const BESIDE_FLAME = 0.88;
// 一株花草最底下比顶端暗这么多。
const ROOT_SHADE = 0.55;
// 阳光竖直穿过一格高的草，被挡掉的程度（取指数）。草丛之间已经在阴影图里互相投影，这里只补同一丛里的。
const TUFT_DENSE = 0.2;

@fragment fn solid_fs(i: Solid) -> Layers { return solid_layers(i); }
// 平面倒影也用它，入口之间不能互相调用。
fn solid_layers(i: Solid) -> Layers {
    let ux = dpdx(i.uv);
    let uy = dpdy(i.uv);
    if is_flame(i.flags) { return flame_layers(i); }
    let f = frame_of(i.at, i.uv, i.normal);
    // 花草、叶簇和转过角度的模型，面不朝着 NORMALS 里的任何一个方向。
    let sways = (i.flags & SWAY) != 0u;
    let flat_out = cross(f.u, f.v);
    let slant = abs(dot(flat_out, i.normal)) < select(0.995, 0.95, sways) * length(flat_out);
    let away = length(i.at);
    let to = i.at / max(away, 1e-4);

    var uv = i.uv;
    var wall = vec3(0.);
    var sun = 1.;
    var deep = 0.;
    var steep = 0.;
    // 一个像素盖住不止一个画上去的像素时也变平，不然缝会断成一截截虚线。
    let drawn = f32(textureDimensions(surfaces, drawn_level(i.tile)).x) * max(length(ux), length(uy));
    let shrink = (1. - smoothstep(RELIEF_NEAR, RELIEF_FAR, away)) * (1. - smoothstep(0.7, 1.7, drawn));
    // 缩小的掉落物和模型只用法线：凹凸的深浅按整格大小的贴图算。
    let whole = abs(dot(f.u, f.u) - 1.) < 0.1 && abs(dot(f.v, f.v) - 1.) < 0.1;
    if shrink > 0. && whole && !sways && !slant && mapped(i.tile) && on(FX_RELIEF) {
        let hit = sink(uv, to_tile(f, to), i.tile, shrink);
        uv = hit.uv;
        deep = hit.deep;
        wall = f.u * hit.wall.x + f.v * hit.wall.y;
        // 几乎看不出的起伏不画侧壁，也不投影子，只靠法线，缓坡才不会变成一条条黑线。
        steep = smoothstep(0.006, 0.022, hit.rise);
        sun = mix(1., relief_sun(hit, to_tile(f, g.sun.xyz), i.tile, shrink), smoothstep(0.004, 0.02, deep));
    }
    let tex = tile_grad(uv, i.tile, ux * exp2(g.range.w), uy * exp2(g.range.w));
    if tex.a < 0.5 { discard; }
    let skin = surface_grad(uv, i.tile, ux, uy);
    let fine = detail_grad(uv, i.tile, ux, uy);

    var n = i.normal;
    var flat_n = i.normal;
    let sunk = below_tip(i.flags, i.uv);
    let canopy = thinness(fine.z) > 0. && in_canopy(i, slant, sunk);
    if canopy && !slant && far_gap(i.at, i.normal, drawn, f32(textureDimensions(surfaces, drawn_level(i.tile)).x)) { discard; }
    if slant {
        var out = normalize(flat_out);
        if dot(out, to) > 0. { out = -out; }
        // 交叉的面片没有真正的朝向：一半朝上，草地远看才是一片而不是一明一暗。
        n = select(out, normalize(out + vec3(0., 1.2, 0.)), sways);
        // 叶簇跟着背后的树叶方块走，不然它吃到的天光多，在树冠上亮成一张网。
        if canopy { n = normalize(i.normal + out * 0.4); }
        flat_n = out;
    }
    if on(FX_RELIEF) {
        {
            let tilt = (fine.xy * 255. - 128.) / 127.;
            let rise = sqrt(max(1. - dot(tilt, tilt), 0.));
            n = normalize(unit_or_zero(f.u) * tilt.x + unit_or_zero(f.v) * tilt.y + n * max(rise, 0.05));
            if steep > 0. && dot(wall, wall) > 0. { n = normalize(mix(n, normalize(wall), steep * 0.7)); }
        }
    }
    // 叶面有一层蜡，没有材质图时也比泥土光滑。
    var rough = select(skin.r, LEAF_ROUGH, skin.a == 0. && sways);
    // 相机的整格和零头分开算，走到几十万格外水面也不碎。
    let eye = floor(g.eye_time.xz);
    let spot = Spot(vec2<i32>(eye) + g.origin.xz * 4096, i.at.xz + (g.eye_time.xz - eye));
    let wet = dampness(spot, i.light.x, f32(i.face == 2u && !slant && !sways), sunken(skin.a), soaks_up(fine.z));
    let pool = clamp(wet * 2. - 1., 0., 1.);
    if pool > 0. {
        // 积水把凹凸填平，只剩水面自己的波纹。
        n = normalize(mix(n, vec3(0., 1., 0.) + drops(spot, away), pool));
        sun = mix(sun, 1., pool);
    }
    let kind = soaked_kind(skin.g, fine.z);
    // 缝的侧壁没有打磨过，不映东西。
    rough = mix(rough, max(rough, 0.75), steep);
    // 发光的方块整个记成最亮。材质图说不发光的部分（火把的杆、灯框）只当作紧挨着火，灯弱时照得也弱。
    let beside = (i.flags & EMISSIVE) != 0u && skin.a > 0. && skin.b < 0.05;
    let lamp = facing_lamp(select(i.light.y, min(i.block + 0.13, BESIDE_FLAME), beside), i.at, flat_n, n, to, wet_rough(rough, wet), sways);
    var o: Layers;
    let code = select(select(i.face, TURNED, slant && !sways && i.face != LOFTY), SOAKED + kind, kind > 0u && i.face == 2u && !slant && !sways);
    o.albedo = vec4(hurt_rgb(tex.rgb, i.hurt), f32(code) / 255.);
    var ao = i.light.z;
    var thin = thinness(fine.z) * select(0., 1., on(FX_LEAVES));
    if slant && sways && sunk >= 0. {
        // 根部埋在草丛里，照不到天。草片的顶点已经带了这份遮蔽。
        if (i.flags & CARD) != CARD { ao *= mix(1., ROOT_SHADE, smoothstep(0.2, 1., sunk)); }
        // 草尖和花穗又薄又没有别的叶子挡着，透过来的光最多。
        // 太阳升高后光从上面照进草丛，草身也透亮。
        let stem = mix(0.15, 1.1, smoothstep(0.15, 0.5, g.sun.y));
        thin = min(thin * mix(1.7, stem, smoothstep(0., 0.6, sunk)), 1.);
        // 太阳越低，光要横穿越多的草才照到下半截，逆光时只有草尖亮。
        sun *= exp(-TUFT_DENSE * max(sunk - 0.1, 0.) / max(g.sun.y, 0.1));
    }
    // 树冠是许多朝向杂乱的叶子，不会整块反光；光要穿过一整格枝叶，透过来的也少。
    if canopy { rough = 1.; thin *= select(0.35, 1., slant); }
    // 缝里照不到多少天光，侧壁还要再减一些，凹凸在阴影里也看得出来。
    let gap = fine.w * fine.w * (1. - 0.25 * steep);
    o.shape = vec4(fold(n), ao * gap, sun);
    let told = select(0., sqrt(PLAIN_GLOW / 64.), (i.flags & EMISSIVE) != 0u);
    let glow = select(skin.b, told, skin.a == 0.);
    o.light = vec4(i.light.x, lamp.block, glow, thin);
    o.material = vec4(rough, select(skin.g, 0., kind > 0u), sqrt(lamp.shine / LAMP_SHINE), wet);
    return o;
}

// 雨后有多湿：0 干，0.5 湿透，再往上是积水，1 时完全是水面。露天才湿，屋檐下和洞里是干的。
// 水先积在缝里（`deep` 是贴图上凹下去多少格，远处凹凸画平了也不变），再漫上来。
fn dampness(p: Spot, sky: f32, top: f32, deep: f32, soaks: bool) -> f32 {
    let wet = g.far.w * smoothstep(0.93, 0.99, sky);
    if wet <= 0. { return 0.; }
    // 细丝之间留着空气，不会像石头那样湿得发亮。
    if soaks { return 0.3 * wet; }
    // 积水连成片，边缘由两层大小不同的起伏决定，越湿漫得越开。
    let low = soft_noise(lattice(p, 1, 5, vec2(0.))) * 0.7 + soft_noise(lattice(p, 5, 8, vec2(17.))) * 0.3;
    let edge = 1. - wet * 0.62;
    let pool = top * wet * smoothstep(edge, edge + 0.12, low + min(deep * 5., 0.3));
    return 0.5 * wet + 0.5 * pool * (2. - wet);
}

// 雨点在积水上砸出的一圈圈涟漪，给出法线的偏移。雨停了就平静下来。
fn drops(p: Spot, away: f32) -> vec3<f32> {
    let rain = smoothstep(0.5, 0.9, g.shadow.w) * (1. - smoothstep(12., 30., away));
    if rain <= 0. { return vec3(0.); }
    var bend = vec2(0.);
    for (var k = 0; k < 3; k++) {
        // 三层网格错开，每格每隔一阵落一滴，位置每次都换。
        let q = lattice(p, 9, 4, f32(k) * vec2(3.7, 9.1));
        let cell = q.cell;
        let clock = g.eye_time.w * 1.3 + cell_hash(cell + k * 57) * 8.;
        let turn = i32(floor(clock));
        let age = clock - floor(clock);
        let seed = cell + turn * vec2(31, 17);
        let spot = vec2(cell_hash(seed), cell_hash(seed + 91)) * 0.5 + 0.25;
        let out = q.at - spot;
        let r = length(out);
        let front = r - age * 0.5;
        let ring = sin(front * 55.) * exp(-front * front * 180.) * (1. - age) * (1. - smoothstep(0.2, 0.25, r));
        bend += out / max(r, 1e-3) * ring;
    }
    return vec3(bend.x, 0., bend.y) * 0.07 * rain;
}

// 地面上的一点：离相机最近的整格，加上离它多远。
struct Spot { base: vec2<i32>, local: vec2<f32> }

// 落在哪个网格里、在格里的什么位置。
struct Lattice { cell: vec2<i32>, at: vec2<f32> }

// 每 `down` 格方块分成 `up` 个网格。大坐标全用整数算，不丢精度。
fn lattice(p: Spot, up: i32, down: i32, shift: vec2<f32>) -> Lattice {
    let k = p.base * up;
    let rest = ((k % down) + down) % down;
    let q = (vec2<f32>(rest) + p.local * f32(up)) / f32(down) + shift;
    return Lattice((k - rest) / down + vec2<i32>(floor(q)), q - floor(q));
}

struct Lamp { block: f32, shine: f32 }

// 方块光只记强弱，不记灯在哪边。看它往哪边变亮就知道：朝着灯的坡亮一些，背着的暗一些。
// 结果仍写成方块光，等于把这一点挪得离灯近一些或远一些。`shine` 是灯在表面上的高光。
fn facing_lamp(block: f32, at: vec3<f32>, flat_n: vec3<f32>, n: vec3<f32>, to: vec3<f32>, rough: f32, sways: bool) -> Lamp {
    let px = dpdx(at);
    let py = dpdy(at);
    let up = cross(px, py);
    let area = dot(up, up);
    let bx = dpdx(block);
    let by = dpdy(block);
    // 一株花草只有一个方块光，看不出灯在哪边。
    if sways || block <= 0.02 || area < 1e-16 { return Lamp(block, 0.); }
    // 方块光在这个面上变化最快的方向，长度是每格变多少。
    let rise = (cross(py, up) * bx + cross(up, px) * by) / area * 15.;
    let toward = normalize(rise + flat_n * max(1. - length(rise), 0.35));
    // 很暗的地方方块光分不细，不再调整。
    let sure = smoothstep(0.17, 0.33, block);
    let nl = max(dot(n, toward), 0.);
    let gain = mix(1., clamp(nl / max(dot(flat_n, toward), 0.05), 0.35, 1.6), sure);
    let away = (1. - block) * 15.;
    let moved = sqrt(max((1. + LAMP_FALL * away * away) / gain - 1., 0.) / LAMP_FALL);
    // 灯是一团火或一个方块，高光比太阳宽。
    let a = max(rough * rough, 0.1);
    let h = normalize(toward - to + n * 1e-3);
    let nh = max(dot(n, h), 0.);
    let q = nh * nh * (a * a - 1.) + 1.;
    let nv = max(abs(dot(n, to)), 0.05);
    let open = 0.5 / max(mix(2. * nl * nv, nl + nv, a), 1e-3);
    let shine = min(a * a / (q * q) * open * nl, LAMP_SHINE) * sure;
    // 挪得再远也不归零：近处的灯靠它判断这里照不照得到，归零会把灯光整个略过，凹缝就成了黑块。
    return Lamp(clamp(1. - moved / 15., block * 0.6, 1.), shine);
}

fn unit_or_zero(v: vec3<f32>) -> vec3<f32> { return v / max(length(v), 1e-6); }

fn soft_noise(p: Lattice) -> f32 {
    let t = p.at;
    let s = t * t * (3. - 2. * t);
    let k = p.cell;
    return mix(mix(cell_hash(k), cell_hash(k + vec2(1, 0)), s.x),
        mix(cell_hash(k + vec2(0, 1)), cell_hash(k + vec2(1, 1)), s.x), s.y);
}

// 草、花和叶簇的影子：别的方块已经画过，这里挪到画面外；按贴图镂空，影子才是草叶的形状。
struct Plant {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
}

@vertex fn plant_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> Plant {
    let flags = i.a.w >> 2u;
    var o: Plant;
    o.clip = select(vec4(2., 2., 2., 1.), g.light_vp * vec4(settled(i.pos + origins[inst].xyz), 1.), (flags & CARD) == CARD);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@fragment fn plant_shadow_fs(i: Plant) {
    if tile_alpha(i.uv, i.tile) < 0.5 { discard; }
}

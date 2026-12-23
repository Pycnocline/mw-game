// 最高档近处的太阳影子：按贴图镂空，影子才是花叶的形状；树冠一团一团地漏光。
// 玻璃边框投影时的顶点，见 glass_frame.wgsl。
struct Plant {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
}

// 树叶挡住太阳时每一层漏下几成光。一束光要穿过好几层，漏到地上的只剩零星几块。
const SHADE_GAPS = 0.78;

// 影子里的一点。整格方块和交叉成十字的花草走 block_shadow_vs，叶簇和草片走 plant_shadow_vs。
struct Caster {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) flags: u32,
    @location(3) own: vec3<f32>, // 结构自己的坐标，结构转动时漏光的图案跟着树叶走
}

fn caster(i: In, inst: u32, seen: bool) -> Caster {
    var o: Caster;
    o.flags = i.a.w >> 2u;
    o.own = i.pos + origins[inst].xyz;
    o.clip = select(vec4(2., 2., 2., 1.), g.light_vp * vec4(settled(o.own), 1.), seen);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (o.flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@vertex fn block_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> Caster {
    let flags = i.a.w >> 2u;
    return caster(i, inst, (flags & CARD) != CARD && !is_flame(flags));
}
@vertex fn plant_shadow_vs(i: In, @builtin(instance_index) inst: u32) -> Caster {
    return caster(i, inst, ((i.a.w >> 2u) & CARD) == CARD);
}

@fragment fn leafy_shadow_fs(i: Caster) {
    let face = cross(dpdx(i.own), dpdy(i.own));
    let level = max(abs(face.x), max(abs(face.y), abs(face.z))) > 0.99 * length(face);
    let thin = thinness(detail_load(vec2(0), i.tile, 0).z) > 0.;
    let card = (i.flags & CARD) == CARD;
    // 花草的茎只有一两个像素宽，影子一虚就没了，四面各加粗一格半。
    if !level && !card {
        var a = tile_alpha(i.uv, i.tile);
        for (var k = 0; k < 4; k++) {
            let side = vec2(f32((k & 1) * 2 - 1), f32((k & 2) - 1)) * 0.09;
            a = max(a, tile_alpha(clamp(i.uv + side, vec2(0.01), vec2(0.99)), i.tile));
        }
        if a < 0.5 { discard; }
        return;
    }
    if tile_alpha(i.uv, i.tile) < 0.5 { discard; }
    // 树冠一团一团地漏光：叶子层层叠着，只靠贴图上的小孔光漏不到地上。
    let crown = thin && select(level, below_tip(i.flags, i.uv) < 0. && i.uv.y < 1., card);
    if crown {
        let whole = floor(i.own);
        let base = vec3<i32>(whole) + vec3(g.origin.x, 0, g.origin.z) * 4096;
        // puff 的值挤在中间，按这个区间换成漏几成。
        if puff(base, i.own - whole, 2, 1) < 0.28 + 0.44 * SHADE_GAPS { discard; }
    }
}

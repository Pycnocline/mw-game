//! 参数化曲线、圆环、螺旋楼梯算法与 `Arch` / `Ring` / `Stair` 栅格化。
//!
//! 全部基于 `i64` / `i128` 纯整数计算，零 `f32`/`f64`，对负坐标严格无撕裂。

use crate::compile::{compile_site_pieces, ChunkOp, CompiledSite};
use crate::ir::{Axis2, Pass, Piece};
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_world::BlockId;
use mw_worldgen::access::SIZE;
use mw_worldgen::biome::Biome;

/// 纯整数平方根（向下取整，防溢出）。
pub fn isqrt_i64(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let (mut lo, mut hi, mut ans, ni) = (1i128, i128::from(n), 0i128, i128::from(n));
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        if mid <= ni / mid {
            ans = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    ans as i64
}

/// 整数抛物线拱券高度：`y = rise - (dx*dx*rise)/(half*half)`（`i128` 防溢出）。
pub fn arch_height(dx: i64, half: i64, rise: i64) -> i64 {
    if half == 0 || rise <= 0 {
        return rise.max(0);
    }
    let (mut d, mut h, r) = (
        i128::from(dx).abs(),
        i128::from(half).abs(),
        i128::from(rise),
    );
    if d >= h {
        return 0;
    }
    while h > 1
        && (d.checked_mul(d).and_then(|d2| d2.checked_mul(r)).is_none()
            || h.checked_mul(h).is_none())
    {
        d >>= 1;
        h >>= 1;
    }
    let drop = d * d * r / (h * h);
    (r - drop).max(0) as i64
}

/// 对奇偶跨度均严格左右对称的整数拱券曲线高度。
pub fn arch_curve_y(offset: i64, span: i64, rise: i64) -> i64 {
    if span <= 1 {
        return rise.max(0);
    }
    let twice_half = span - 1;
    arch_height(2 * offset - twice_half, twice_half, rise)
}

/// 纯整数圆环或八角环局部偏移点集（严格 X/Z 对称）。
pub fn ring_points(radius: i16, thickness: i16, octagon: bool) -> Vec<[i16; 2]> {
    let r_out = i64::from(radius.max(0));
    let t = i64::from(thickness.max(1));
    let ri_strict = r_out - t;
    let r_in = (ri_strict + 1).max(0);
    let ro2 = r_out * r_out;
    let oct_out = r_out + (r_out * 414) / 1000;
    let base_in = (r_in - 1).max(0);
    let oct_in = base_in + (base_in * 414) / 1000;
    let mut out = Vec::new();
    for dz in -r_out..=r_out {
        for dx in -r_out..=r_out {
            let inside = if octagon {
                let (cheb, manh) = (dx.abs().max(dz.abs()), dx.abs() + dz.abs());
                cheb <= r_out && manh <= oct_out && (r_in == 0 || cheb >= r_in || manh > oct_in)
            } else {
                let d2 = dx * dx + dz * dz;
                d2 <= ro2 && (ri_strict < 0 || d2 > ri_strict * ri_strict)
            };
            if inside {
                out.push([dx as i16, dz as i16]);
            }
        }
    }
    out
}

/// 生成沿周长连续攀爬的螺旋楼梯踏步坐标（相邻步高恒为 `1`）。
pub fn spiral_stair_steps(center: [i16; 3], inner_r: i16, outer_r: i16, y1: i16) -> Vec<[i16; 3]> {
    let r = outer_r.max(inner_r).max(1);
    let (y0, top) = (center[1].min(y1), center[1].max(y1));
    let (ir, ri, perim) = (inner_r.clamp(0, r), i64::from(r), 8 * i64::from(r));
    let mut steps = Vec::new();
    for y in y0..=top {
        let idx = i64::from(y - y0).rem_euclid(perim);
        let (dx, dz) = if idx < 2 * ri {
            (-ri + idx, -ri)
        } else if idx < 4 * ri {
            (ri, -ri + idx - 2 * ri)
        } else if idx < 6 * ri {
            (ri - (idx - 4 * ri), ri)
        } else {
            (-ri, ri - (idx - 6 * ri))
        };
        for s in 0..=(r - ir) {
            let scale = ri - i64::from(s);
            steps.push([
                center[0] + (dx * scale / ri) as i16,
                y,
                center[2] + (dz * scale / ri) as i16,
            ]);
        }
    }
    steps
}

/// 将 `Arch` / `Ring` / `Stair` 参数化原语栅格化为世界坐标写入操作。
pub fn rasterize_piece(
    anchor: [i64; 3],
    biome: Biome,
    piece: &Piece,
    palette: &BlockPalette,
    out: &mut Vec<ChunkOp>,
) {
    let mut emit = |lx: i16, ly: i16, lz: i16, block: BlockId| {
        let wy = anchor[1] + i64::from(ly);
        if (1..255).contains(&wy) {
            out.push(ChunkOp {
                pass: Pass::Shell,
                world: [anchor[0] + i64::from(lx), wy, anchor[2] + i64::from(lz)],
                block,
            });
        }
    };
    match *piece {
        Piece::Arch {
            origin,
            span,
            rise,
            depth,
            axis,
            token,
        } => {
            let (blk, sp) = (palette.resolve(biome, token), i64::from(span.max(1)));
            for i in 0..sp {
                let y = arch_curve_y(i, sp, i64::from(rise)) as i16;
                for d in 0..i16::from(depth.max(1)) {
                    let (lx, lz) = if axis == Axis2::X {
                        (origin[0] + i as i16, origin[2] + d)
                    } else {
                        (origin[0] + d, origin[2] + i as i16)
                    };
                    emit(lx, origin[1] + y, lz, blk);
                }
            }
        }
        Piece::Ring {
            base,
            radius,
            height,
            thickness,
            token,
        } => {
            let blk = palette.resolve(biome, token);
            let pts = ring_points(i16::from(radius), i16::from(thickness), false);
            for dy in 0..i16::from(height.max(1)) {
                for &[dx, dz] in &pts {
                    emit(base[0] + dx, base[1] + dy, base[2] + dz, blk);
                }
            }
        }
        Piece::Stair {
            from,
            to,
            width,
            spiral,
            token,
        } => {
            let blk = palette.resolve(biome, token);
            if spiral {
                let r = (to[0] - from[0]).abs().max((to[2] - from[2]).abs()).max(1);
                let inner = (r - i16::from(width.max(1)) + 1).max(0);
                for p in spiral_stair_steps(from, inner, r, to[1]) {
                    emit(p[0], p[1], p[2], blk);
                }
            } else {
                let dx = i64::from(to[0] - from[0]);
                let dy = i64::from(to[1] - from[1]);
                let dz = i64::from(to[2] - from[2]);
                let steps = dx.abs().max(dz.abs()).max(dy.abs()).max(1);
                let (hw, along_x) = (i16::from(width.max(1)) / 2, dx.abs() >= dz.abs());
                for t in 0..=steps {
                    let x = from[0] + (dx * t / steps) as i16;
                    let z = from[2] + (dz * t / steps) as i16;
                    let y = from[1] + (dy * t / steps) as i16;
                    for w in -hw..=hw {
                        let (lx, lz) = if along_x { (x, z + w) } else { (x + w, z) };
                        emit(lx, y, lz, blk);
                    }
                }
            }
        }
        _ => {}
    }
}

/// 完整编译站点原语（合并 S1 长方体与 S2 `Arch` / `Ring` / `Stair`）。
pub fn compile_all_pieces(
    site: &PlannedSite,
    pieces: &[Piece],
    palette: &BlockPalette,
) -> CompiledSite {
    let mut compiled = compile_site_pieces(site, pieces, palette);
    let mut extra = Vec::new();
    for piece in pieces {
        rasterize_piece(
            site.anchor,
            site.metrics.dominant_biome,
            piece,
            palette,
            &mut extra,
        );
    }
    for op in extra {
        let key = (
            op.world[0].div_euclid(SIZE),
            op.world[1].div_euclid(SIZE),
            op.world[2].div_euclid(SIZE),
        );
        compiled.buckets.entry(key).or_default().push(op);
    }
    for ops in compiled.buckets.values_mut() {
        ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    }
    compiled
}

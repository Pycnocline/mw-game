//! 缺口定位，以及判断某格改动是否碰到已检测的范围。

use mw_world::{coord, BlockAccess, BlockId, BlockPos};
use std::collections::BTreeSet;

use crate::interior::{Interior, Run};
use crate::shell::{Shell, NEAR};

/// 单次检测最多报告的缺口格数。
pub const MAX_GAPS: usize = 64;

/// 判断缺口在顶上还是在侧墙时，向前寻找外壳的最远距离。
const PROBE: i32 = 64;

/// 从内部游程 `from` 沿 `step` 走进了敞开列，返回缺口所在的一段（列与高度范围）。
///
/// 敞开列在顶高处向四个水平方向都能碰到外壳，视为顶上的洞；否则是侧墙的洞，
/// 位置就是当前这段游程。
pub(crate) fn locate<W, F>(
    world: &W,
    classify: &F,
    spent: &mut u64,
    from: Run,
    step: [i32; 3],
) -> Run
where
    W: BlockAccess + ?Sized,
    F: Fn(BlockId) -> Shell,
{
    let out = BlockPos::new(
        from.x + coord(step[0]),
        from.hi + 1,
        from.z + coord(step[2]),
    );
    let mut roofed = |dir: [i32; 3]| {
        let mut at = out;
        for _ in 0..PROBE {
            at = at.offset(dir);
            *spent += 1;
            match world.block(at).map(classify) {
                Some(Shell::Open) => {}
                Some(_) => return true,
                None => break,
            }
        }
        false
    };
    let open = world.block(out).map(classify) == Some(Shell::Open);
    if open && NEAR.iter().take(4).all(|&d| roofed(d)) {
        return Run {
            x: out.x,
            z: out.z,
            lo: out.y,
            hi: out.y,
        };
    }
    from
}

/// 把一段缺口并入集合，到上限为止。
pub(crate) fn record(gaps: &mut BTreeSet<BlockPos>, at: Run) {
    for y in at.lo..=at.hi {
        if gaps.len() >= MAX_GAPS {
            break;
        }
        gaps.insert(BlockPos::new(at.x, y, at.z));
    }
}

/// `pos` 在内部或与内部相邻。
pub(crate) fn touches(interior: &Interior, pos: BlockPos) -> bool {
    interior.contains(pos) || NEAR.iter().any(|&d| interior.contains(pos.offset(d)))
}

/// `pos` 在某个缺口的同一列或水平相邻的列里。
///
/// 顶或底破了的那一列，缺口记在相邻的内部游程上，破的那格可能在任意高度，所以不比高度。
pub(crate) fn near<'a>(gaps: impl IntoIterator<Item = &'a BlockPos>, pos: BlockPos) -> bool {
    gaps.into_iter()
        .any(|g| g.x.abs_diff(pos.x) + g.z.abs_diff(pos.z) <= 1)
}

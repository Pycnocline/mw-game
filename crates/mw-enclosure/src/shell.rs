//! 边界分类、检测上限与边界摘要。

use mw_world::{BlockAccess, BlockId, BlockPos, Coord};
use std::collections::BTreeSet;

use crate::interior::Interior;

/// 一个方块在围合检测里的作用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    /// 不构成边界：空气、设备、管线等，计入内部。
    Open,
    /// 墙、顶、地板、过滤器等外壳方块。
    Wall,
    /// 门。无论开关都算边界，开关状态由上一层从世界读取。
    Door,
}

/// 检测上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// 单间内部格数上限。
    pub max_cells: u64,
    /// 一段竖直内部空间的最大格数；超过视为没有顶或底。
    pub max_height: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_cells: 4_000_000,
            max_height: 64,
        }
    }
}

/// 六个方向，顺序固定：摘要里按下标区分朝向。
pub const NEAR: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
    [0, 1, 0],
    [0, -1, 0],
];

/// 一个边界面的摘要项。各面相加得到摘要，因此与遍历顺序无关。
pub(crate) fn face(pos: BlockPos, dir: usize, shell: Shell) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let words = [pos.x, pos.y, pos.z, dir as Coord, shell as Coord];
    for byte in words.iter().flat_map(|w| w.to_le_bytes()) {
        h = (h ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 按已保存的内部游程重算边界摘要，用于载入时核对，不重新洪泛。
///
/// 任一边界格未加载或已不再是边界时返回 `None`。结果与 [`crate::Formed::digest`]
/// 不相等时应重新检测。
pub fn digest<W, F>(world: &W, interior: &Interior, classify: F) -> Option<u64>
where
    W: BlockAccess + ?Sized,
    F: Fn(BlockId) -> Shell,
{
    let mut sum = 0_u64;
    for run in interior.runs() {
        for y in run.lo..=run.hi {
            let here = BlockPos::new(run.x, y, run.z);
            for (dir, step) in NEAR.iter().enumerate() {
                let next = here.offset(*step);
                if interior.contains(next) {
                    continue;
                }
                let shell = classify(world.block(next)?);
                if shell == Shell::Open {
                    return None;
                }
                sum = sum.wrapping_add(face(next, dir, shell));
            }
        }
    }
    Some(sum)
}

/// 已成形的空间边界里变开放的格，按坐标排序，最多 [`crate::MAX_GAPS`] 个。没载入的格不算。
pub(crate) fn holes<W, F>(world: &W, interior: &Interior, classify: F) -> Vec<BlockPos>
where
    W: BlockAccess + ?Sized,
    F: Fn(BlockId) -> Shell,
{
    let mut out = BTreeSet::new();
    for run in interior.runs() {
        for y in run.lo..=run.hi {
            let here = BlockPos::new(run.x, y, run.z);
            for step in NEAR {
                let next = here.offset(step);
                if !interior.contains(next) && world.block(next).map(&classify) == Some(Shell::Open)
                {
                    out.insert(next);
                    if out.len() >= crate::MAX_GAPS {
                        return out.into_iter().collect();
                    }
                }
            }
        }
    }
    out.into_iter().collect()
}

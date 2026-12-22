//! 从核心出发，找出哪些方块算同一辆载具。
use crate::catalog::Catalog;
use crate::fleet::Fleet;
use mw_vehicle::{Part, DIRS};
use mw_world::{BlockAccess, BlockId, BlockPos};
use std::collections::BTreeSet;
use std::fmt;

/// 一辆载具最多多少格。
pub const MOST: usize = 4096;

/// 为什么不能出发。这时世界没有改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// 这里不是载具核心。
    NoCore,
    /// 超过 [`MOST`] 格，多半是和房子连在一起了。
    TooMany,
    /// 有一格还没加载。
    Unloaded(BlockPos),
    /// 这一格里有东西带不走，例如装着物品的箱子。
    Holds(BlockPos),
    /// 这一格上了锁，或不许改动。
    Locked(BlockPos),
    /// 太长，或离世界中心太远。
    OutOfRange,
    /// 前面的空地放不下。
    Crowded,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = |p: &BlockPos| format!("（{}，{}，{}）", p.x, p.y, p.z);
        match self {
            Self::NoCore => f.write_str("这里不是载具核心"),
            Self::TooMany => write!(f, "相连的方块超过 {MOST} 格，先和建筑断开"),
            Self::Unloaded(p) => write!(f, "{}还没加载", at(p)),
            Self::Holds(p) => write!(f, "{}的箱子或机器还不能带上车，先拆掉", at(p)),
            Self::Locked(p) => write!(f, "{}上了锁", at(p)),
            Self::OutOfRange => f.write_str("太长，或离世界中心太远"),
            Self::Crowded => f.write_str("放不下，前面要有一块够大的空地"),
        }
    }
}

impl std::error::Error for Stop {}

impl Fleet {
    /// 从 `core` 出发会带走哪些格子，不改动任何东西。宿主先据此核对权限、备好区块。
    ///
    /// # Errors
    ///
    /// 与 [`Fleet::launch`] 相同，但不核对长度和锁。
    pub fn reach(
        world: &dyn BlockAccess,
        catalog: &Catalog,
        core: BlockPos,
        holds: &dyn Fn(BlockPos, BlockId) -> bool,
    ) -> Result<Vec<BlockPos>, Stop> {
        gather(world, catalog, core, holds)
    }
}

/// 和核心连着、能带走的全部格子。面贴着算连着，气囊布之间棱贴着也算，和物理那边一致。
pub(crate) fn gather(
    world: &dyn BlockAccess,
    catalog: &Catalog,
    core: BlockPos,
    holds: &dyn Fn(BlockPos, BlockId) -> bool,
) -> Result<Vec<BlockPos>, Stop> {
    if !world.block(core).is_some_and(|b| catalog.is_core(b)) {
        return Err(Stop::NoCore);
    }
    let mut seen = BTreeSet::from([core]);
    let mut todo = vec![(core, false)];
    while let Some((at, cloth)) = todo.pop() {
        for d in near(cloth) {
            let n = at.offset(d);
            if seen.contains(&n) {
                continue;
            }
            let block = world.block(n).ok_or(Stop::Unloaded(n))?;
            let Some(cell) = catalog.cell(block) else {
                continue;
            };
            let next = cell.part == Part::Envelope;
            let touching = d.iter().filter(|v| **v != 0).count() == 1;
            if !touching && !next {
                continue;
            }
            if holds(n, block) {
                return Err(Stop::Holds(n));
            }
            if seen.len() >= MOST {
                return Err(Stop::TooMany);
            }
            seen.insert(n);
            todo.push((n, next));
        }
    }
    Ok(seen.into_iter().collect())
}

/// 要看的邻格：六个面；气囊布再加十二条棱。
fn near(cloth: bool) -> impl Iterator<Item = [i32; 3]> {
    let edges = (0..27)
        .map(|i| [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1])
        .filter(move |d| cloth && d.iter().filter(|v| **v != 0).count() == 2);
    DIRS.into_iter().chain(edges)
}

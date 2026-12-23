//! 从核心出发，找出哪些方块算同一辆载具。
use crate::catalog::Catalog;
use crate::fleet::Fleet;
use crate::loose::LOOSE_MOST;
use mw_vehicle::{Part, DIRS};
use mw_world::{BlockAccess, BlockId, BlockPos};
use std::collections::BTreeSet;
use std::fmt;

/// 一辆载具最多多少格。
pub const MOST: usize = 4096;

/// 天然方块连成一片超过这么多格就是地面，不超过的算玩家搭上去的。
const PATCH: usize = 256;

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
    /// 没有可搬运的方块。
    Empty,
    /// 同时存在的无核心下落体（含残骸）已达 [`LOOSE_MOST`]。
    Busy,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = |p: &BlockPos| format!("（{}，{}，{}）", p.x, p.y, p.z);
        match self {
            Self::NoCore => f.write_str("这里不是载具核心"),
            Self::TooMany => write!(
                f,
                "相连的方块超过 {MOST} 格，先和建筑断开，或拿掉太大的机器"
            ),
            Self::Unloaded(p) => write!(f, "{}还没加载", at(p)),
            Self::Holds(p) => write!(f, "{}的箱子或机器还不能带上车，先拆掉", at(p)),
            Self::Locked(p) => write!(f, "{}上了锁", at(p)),
            Self::OutOfRange => f.write_str("太长，或离世界中心太远"),
            Self::Crowded => f.write_str("放不下，前面要有一块够大的空地"),
            Self::Empty => f.write_str("没有可搬运的方块"),
            Self::Busy => write!(f, "同时下落或待清理的残骸已达 {LOOSE_MOST} 个"),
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
    let mut ground = BTreeSet::new();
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
            // 门和火把跟着它靠着的那一格走，自己不把别的方块连进来。
            let from_leaning = world.block(at).is_some_and(|b| catalog.leans(b).is_some());
            match catalog.leans(block) {
                Some(way) if n.offset(way) != at => continue,
                None if from_leaning => continue,
                _ => {}
            }
            if catalog.wild(block) && is_ground(world, catalog, n, &mut ground) {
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

/// 这一格天然方块是不是地面的一部分。`ground` 记着已经认出来的地面。
fn is_ground(
    world: &dyn BlockAccess,
    catalog: &Catalog,
    from: BlockPos,
    ground: &mut BTreeSet<BlockPos>,
) -> bool {
    if ground.contains(&from) {
        return true;
    }
    let mut patch = BTreeSet::from([from]);
    let mut todo = vec![from];
    while let Some(at) = todo.pop() {
        for n in DIRS.into_iter().map(|d| at.offset(d)) {
            let block = world.block(n);
            // 没加载的地方说不准，当作地面。
            let far = block.is_none() || ground.contains(&n) || patch.len() > PATCH;
            if far {
                ground.append(&mut patch);
                return true;
            }
            let joins = block.is_some_and(|b| catalog.wild(b) && catalog.cell(b).is_some());
            if joins && patch.insert(n) {
                todo.push(n);
            }
        }
    }
    false
}

/// 要看的邻格：六个面；气囊布再加十二条棱。
fn near(cloth: bool) -> impl Iterator<Item = [i32; 3]> {
    let edges = (0..27)
        .map(|i| [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1])
        .filter(move |d| cloth && d.iter().filter(|v| **v != 0).count() == 2);
    DIRS.into_iter().chain(edges)
}

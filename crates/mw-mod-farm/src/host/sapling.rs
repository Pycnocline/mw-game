//! 树苗：种在泥土或草地上，过一段游戏时间长成树。宿主负责把方块写回自己的世界。

use mw_world::BlockPos;
use mw_worldgen::land::Species;
use mw_worldgen::trees::planted_cells;
use std::collections::BTreeMap;

/// 树苗长成树需要的游戏时间。
pub const SAPLING_GROW_MS: u64 = 480_000;

/// `(树苗方块, 原木方块, 树叶方块, 树种)`。树苗的物品名是方块名去掉 `base:`。
const SAPLINGS: [(&str, &str, &str, Species); 4] = [
    ("base:sapling_oak", "base:log", "base:leaves", Species::Oak),
    (
        "base:sapling_birch",
        "base:log_birch",
        "base:leaves_birch",
        Species::Birch,
    ),
    (
        "base:sapling_pine",
        "base:log_pine",
        "base:leaves_pine",
        Species::Pine,
    ),
    (
        "base:sapling_steam",
        "base:log_steam",
        "base:leaves_steam",
        Species::Steam,
    ),
];

/// 全部树苗方块名。
pub fn sapling_blocks() -> impl Iterator<Item = &'static str> {
    SAPLINGS.iter().map(|s| s.0)
}

/// 手持这个物品能种下的树苗方块。
pub fn sapling_for_item(item: &str) -> Option<&'static str> {
    sapling_blocks().find(|b| b.strip_prefix("base:") == Some(item))
}

/// 长成一棵树要改的格子。`name_at` 给出某格的方块名，区块没读入返回 `None`。
/// 树干位置被别的东西挡住时返回 `None`，树叶只填空气。
pub fn grow_edits(
    seed: i64,
    pos: BlockPos,
    sapling: &str,
    name_at: &dyn Fn(BlockPos) -> Option<String>,
) -> Option<Vec<(BlockPos, &'static str)>> {
    let &(_, log, leaves, species) = SAPLINGS.iter().find(|s| s.0 == sapling)?;
    let (logs, crown) = planted_cells(seed, pos.x, pos.y, pos.z, species);
    let at = |c: [i32; 3]| BlockPos::new(c[0], c[1], c[2]);
    let open = |n: &str| n == "base:air" || n.starts_with("base:leaves");
    let mut edits = Vec::new();
    for cell in logs.into_iter().map(at) {
        if cell != pos && !name_at(cell).is_some_and(|n| open(&n)) {
            return None;
        }
        edits.push((cell, log));
    }
    for cell in crown.into_iter().map(at) {
        if !edits.iter().any(|e| e.0 == cell) && name_at(cell).as_deref() == Some("base:air") {
            edits.push((cell, leaves));
        }
    }
    Some(edits)
}

/// 还没长成的树苗：位置到长成时刻。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saplings(pub(super) BTreeMap<BlockPos, u64>);

impl Saplings {
    /// 记下一棵刚种下（或被挡住、稍后再试）的树苗。
    pub fn plant(&mut self, pos: BlockPos, now: u64) {
        self.0.insert(pos, now.saturating_add(SAPLING_GROW_MS));
    }
    /// 取出到期且区块已读入的树苗。
    pub fn take_due(&mut self, now: u64, loaded: impl Fn(BlockPos) -> bool) -> Vec<BlockPos> {
        let due: Vec<BlockPos> = self
            .0
            .iter()
            .filter(|(&p, &at)| at <= now && loaded(p))
            .map(|(&p, _)| p)
            .collect();
        for p in &due {
            self.0.remove(p);
        }
        due
    }
}

#[cfg(test)]
mod tests;

//! 载具上的箱子和熔炉存在哪。
//!
//! 箱子表和熔炉表按世界坐标记内容。载具上的格子不在世界里，这里给每一格配一个固定的、
//! 世界永远不会载入的远处坐标，叫“口袋”。内容放进口袋后，存档、窗口和熔炉推进都照旧能用。
use crate::chests::{Chest, Chests, SharedChest};
use crate::furnaces::{Furnace, Furnaces, SharedFurnace, FURNACE_SLOTS};
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos};
use std::sync::{Arc, RwLock};

/// 每个空间在水平方向占多宽，等于空间坐标的全部取值范围。
const WIDE: i32 = 1 << 16;
/// 口袋所在的高度，远超世界能载入的范围。
const HIGH: i32 = 1 << 30;
/// 横着排多少个空间后换一行。
const ROW: u32 = 1 << 15;

/// 空间里一格对应的口袋。
pub(crate) fn pocket(key: SpaceKey, cell: BlockPos) -> BlockPos {
    let side = |n: u32| (n as i32 - (ROW / 2) as i32) * WIDE;
    BlockPos::new(
        side(key.0 % ROW) + cell.x,
        HIGH + cell.y,
        side(key.0 / ROW % ROW) + cell.z,
    )
}

/// 口袋对应空间里的哪一格；普通世界坐标返回 `None`。
pub(crate) fn pocketed(at: BlockPos) -> Option<(SpaceKey, BlockPos)> {
    if at.y < HIGH - WIDE {
        return None;
    }
    let half = WIDE / 2;
    let split = |v: i32| {
        let n = (v + half).div_euclid(WIDE);
        ((n + (ROW / 2) as i32) as u32, v - n * WIDE)
    };
    let ((low, x), (high, z)) = (split(at.x), split(at.z));
    Some((SpaceKey(high * ROW + low), BlockPos::new(x, at.y - HIGH, z)))
}

impl Chests {
    /// 口袋里的箱子；没有就按方块 `block` 的型号放一个空的。
    pub(crate) fn pocket_chest(&mut self, at: BlockPos, block: BlockId) -> Option<SharedChest> {
        if let Some(c) = self.chests.get(&at) {
            return Some(c.clone());
        }
        let &(_, slots, cap) = self.kinds.iter().find(|k| k.0 == block)?;
        let mut chest = Chest::new(slots, self.items.clone());
        chest.cap = cap;
        self.restore(at, chest);
        self.chests.get(&at).cloned()
    }

    /// 取下一处的箱子，内容原样交出。
    fn detach(&mut self, at: BlockPos) -> Option<SharedChest> {
        let chest = self.remove_entry(at)?;
        self.guards.remove_chest(at, &chest);
        Some(chest)
    }

    fn attach(&mut self, at: BlockPos, chest: SharedChest) {
        self.guards.chest(at, &chest);
        self.insert_entry(at, chest);
    }
}

impl Furnaces {
    /// 口袋里的熔炉，没有就放一座空的。
    pub(crate) fn pocket_furnace(&mut self, at: BlockPos) -> Option<SharedFurnace> {
        if self.peek(at).is_none() {
            self.restore(at, Furnace::new());
        }
        self.peek(at)
    }

    fn detach(&mut self, at: BlockPos) -> Option<SharedFurnace> {
        let f = self.entries.remove(&at)?;
        self.guards.remove_furnace(at, &f);
        Some(f)
    }

    fn attach(&mut self, at: BlockPos, f: SharedFurnace) {
        self.guards.furnace(at, &f);
        self.entries.insert(at, f);
    }
}

/// 把一批箱子和熔炉换个位置。先全部取下再放，互换位置也不会丢。
pub(crate) fn rehome(chests: &mut Chests, furnaces: &mut Furnaces, moves: &[(BlockPos, BlockPos)]) {
    let boxes: Vec<_> = moves
        .iter()
        .filter_map(|&(from, to)| Some((to, chests.detach(from)?)))
        .collect();
    let fires: Vec<_> = moves
        .iter()
        .filter_map(|&(from, to)| Some((to, furnaces.detach(from)?)))
        .collect();
    for (to, c) in boxes {
        chests.attach(to, c);
    }
    for (to, f) in fires {
        furnaces.attach(to, f);
    }
}

/// 取走一处的箱子或熔炉，返回里面的东西。
pub(crate) fn empty(chests: &mut Chests, furnaces: &mut Furnaces, at: BlockPos) -> Vec<ItemStack> {
    let mut out = Vec::new();
    if let Some(c) = chests.detach(at) {
        let c = c.read().unwrap_or_else(|e| e.into_inner());
        out.extend(c.slots().iter().flatten().copied());
    }
    if let Some(f) = furnaces.detach(at) {
        f.retire();
        let f = f.read().unwrap_or_else(|e| e.into_inner());
        out.extend((0..FURNACE_SLOTS).filter_map(|i| f.slot(i)));
    }
    out.retain(|s| s.count > 0);
    out
}

/// 一处箱子或熔炉里的东西，不取走。
pub(crate) fn peek(chests: &Chests, furnaces: &Furnaces, at: BlockPos) -> Vec<ItemStack> {
    let mut out = Vec::new();
    if let Some(c) = chests.chests.get(&at) {
        let c = c.read().unwrap_or_else(|e| e.into_inner());
        out.extend(c.slots().iter().flatten().copied());
    }
    if let Some(f) = furnaces.peek(at) {
        let f = f.read().unwrap_or_else(|e| e.into_inner());
        out.extend((0..FURNACE_SLOTS).filter_map(|i| f.slot(i)));
    }
    out.retain(|s| s.count > 0);
    out
}

/// 把暂时没处放的东西留在口袋里。
pub(crate) fn keep(chests: &mut Chests, at: BlockPos, stacks: Vec<ItemStack>) {
    let mut chest = Chest::new(stacks.len().max(1), chests.items.clone());
    chest.slots = stacks.into_iter().map(Some).collect();
    chests.attach(at, Arc::new(RwLock::new(chest)));
}

/// 全部有内容的口袋。
pub(crate) fn all(chests: &Chests, furnaces: &Furnaces) -> Vec<BlockPos> {
    let keys = chests.chests.keys().chain(furnaces.entries.keys());
    keys.copied().filter(|p| pocketed(*p).is_some()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pockets_round_trip_and_never_collide() {
        let edge = mw_space_store::LIMIT;
        let cells = [[0, 0, 0], [-edge, -edge, -edge], [edge - 1; 3], [5, -7, 9]];
        let mut seen = std::collections::BTreeSet::new();
        for key in [0, 1, 2, ROW - 1, ROW, ROW + 1, 1 << 29] {
            for [x, y, z] in cells {
                let cell = BlockPos::new(x, y, z);
                let at = pocket(SpaceKey(key), cell);
                assert_eq!(pocketed(at), Some((SpaceKey(key), cell)));
                assert!(seen.insert(at));
            }
        }
        assert_eq!(pocketed(BlockPos::new(3, 4_000, -8)), None);
    }
}

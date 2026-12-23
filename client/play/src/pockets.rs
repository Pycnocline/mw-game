//! 载具上的箱子和熔炉存在哪。
//!
//! 坐标怎么换见 `mw_fleet::pocket`。内容放进口袋后，存档、窗口和熔炉推进都照旧能用。
use crate::chests::{Chest, Chests, SharedChest};
use crate::furnaces::{Furnace, Furnaces, SharedFurnace, FURNACE_SLOTS};
pub(crate) use mw_fleet::{pocket, pocketed};
use mw_items::{ItemId, ItemStack};
use mw_space_store::LIMIT;
use mw_world::{BlockId, BlockPos};
use std::sync::{Arc, RwLock};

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

/// 往口袋里再放一些，按编号给出，一组放不下就分几组。
pub(crate) fn stow(chests: &mut Chests, at: BlockPos, items: Vec<(u32, u32)>) {
    let mut all = match chests.detach(at) {
        Some(c) => std::mem::take(&mut c.write().unwrap_or_else(|e| e.into_inner()).slots),
        None => Vec::new(),
    };
    for (item, mut left) in items {
        let most = crate::dropped::max_stack_or(&chests.items, item).max(1);
        while left > 0 {
            let part = left.min(most);
            all.push(Some(ItemStack::new(ItemId(item), part)));
            left -= part;
        }
    }
    keep(chests, at, all.into_iter().flatten().collect());
}

/// `from` 那一格没处放的货：留在同一辆载具上够不着的高处，不和正在用的箱子混在一起。
pub(crate) fn set_adrift(chests: &mut Chests, from: BlockPos, items: Vec<(u32, u32)>) {
    let top = pocketed(from).map(|(key, c)| pocket(key, BlockPos::new(c.x, LIMIT - 1, c.z)));
    stow(chests, top.unwrap_or(from), items);
}

/// 把暂时没处放的东西留在口袋里。
pub(crate) fn keep(chests: &mut Chests, at: BlockPos, stacks: Vec<ItemStack>) {
    if stacks.is_empty() {
        return;
    }
    let mut chest = Chest::new(stacks.len(), chests.items.clone());
    chest.slots = stacks.into_iter().map(Some).collect();
    chests.attach(at, Arc::new(RwLock::new(chest)));
}

/// 全部有内容的口袋。
pub(crate) fn all(chests: &Chests, furnaces: &Furnaces) -> Vec<BlockPos> {
    let keys = chests.chests.keys().chain(furnaces.entries.keys());
    keys.copied().filter(|p| pocketed(*p).is_some()).collect()
}

//! 容器状态与提交。提交不可失败，修订按坐标递增。

use crate::{Burn, Chest, ContainersStage, Write};
use mw_items::{ItemData, ItemRegistry, ItemStack};
use mw_runtime::action::ResKey;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 当前世界的全部箱子与遗物箱，按坐标索引。
#[derive(Clone, Debug)]
pub struct Containers {
    /// 归属与锁，含没有物品格的罐。
    pub locks: crate::Locks,
    items: Arc<ItemRegistry>,
    /// 换算抽屉的物品对，不落盘，由宿主按配方表装上。
    pairs: crate::Pairs,
    pub(crate) chests: BTreeMap<[i32; 3], Chest>,
    revs: BTreeMap<[i32; 3], u64>,
    changes: crate::changes::Changes,
    /// 与普通箱子隔离的手动弃置记录。
    pub disposals: crate::disposal::Disposals,
}

impl Containers {
    /// 空集合，与背包共用物品登记表。
    pub fn new(items: Arc<ItemRegistry>) -> Self {
        Self {
            items,
            pairs: Default::default(),
            locks: Default::default(),
            chests: BTreeMap::new(),
            revs: BTreeMap::new(),
            changes: Default::default(),
            disposals: Default::default(),
        }
    }

    /// 装上换算抽屉的物品对。
    pub fn set_pairs(&mut self, pairs: crate::Pairs) {
        self.pairs = pairs;
    }

    /// 换算抽屉的物品对。
    pub fn pairs(&self) -> &crate::Pairs {
        &self.pairs
    }

    /// 物品登记表。
    pub fn items(&self) -> &Arc<ItemRegistry> {
        &self.items
    }

    /// 该坐标的容器。
    pub fn get(&self, pos: [i32; 3]) -> Option<&Chest> {
        self.chests.get(&pos)
    }

    /// 该坐标的修订号，从未提交过为 0。修订不落盘，重载后归零。
    pub fn revision(&self, pos: [i32; 3]) -> u64 {
        self.revs.get(&pos).copied().unwrap_or(0)
    }

    /// 自 `seen` 上次读取以来内容可能变过的坐标，含放置和拆除，按最后一次改动的先后。第一次读，
    /// 或 `seen` 记的不是这份集合（读档、克隆）时返回 `None`，应全部核对。
    /// 熔炉的烧炼推进不算在内，熔炉由读取方按内容核对。
    pub fn changed_since(&self, seen: &mut crate::Seen) -> Option<Vec<[i32; 3]>> {
        self.changes.since(seen)
    }

    /// 容器个数。
    pub fn len(&self) -> usize {
        self.chests.len()
    }

    /// 是否没有任何容器。
    pub fn is_empty(&self) -> bool {
        self.chests.is_empty()
    }

    /// 全部容器，按坐标升序。
    pub fn iter(&self) -> impl Iterator<Item = (&[i32; 3], &Chest)> {
        self.chests.iter()
    }

    /// 宿主装载或替换一个容器，不改修订。返回被替换的旧容器。
    pub fn insert(&mut self, pos: [i32; 3], chest: Chest) -> Option<Chest> {
        self.changes.mark(pos);
        self.chests.insert(pos, chest)
    }

    /// 宿主（工厂线）整体替换一个容器的槽位：沿用原有的燃烧状态，没有该容器就新建；该坐标修订加一。
    /// 不经暂存差量，所以不改容器域修订，也不进交接日志：工厂的搬运由崩溃重放重新算出。
    pub fn set_slots(&mut self, pos: [i32; 3], slots: Vec<Option<ItemStack>>) {
        self.changes.mark(pos);
        let burn = self.chests.get(&pos).and_then(|c| c.burn.clone());
        let word = self.chests.get(&pos).map_or(0, Chest::cap_word);
        let mut chest = Chest::from_slots(slots, self.items.clone()).with_cap_word(word);
        chest.burn = burn;
        self.chests.insert(pos, chest);
        let rev = self.revs.entry(pos).or_insert(0);
        *rev = rev.saturating_add(1);
    }

    pub(crate) fn restore(&mut self, pos: [i32; 3], chest: Chest) {
        self.changes.mark(pos);
        self.chests.insert(pos, chest);
    }

    pub(crate) fn contains(&self, pos: [i32; 3]) -> bool {
        self.chests.contains_key(&pos)
    }

    /// 稳定键还原为物品栈。物品或数据在本表找不到时返回 `None`。
    pub(crate) fn stack_of(&self, key: &ResKey, count: u32) -> Option<ItemStack> {
        let item = self.items.id(&key.item)?;
        let mut stack = ItemStack::new(item, count);
        let data: ItemData = key.data.iter().cloned().collect();
        stack.data = self.items.intern_data(data);
        Some(stack)
    }
}

/// 提交暂存差量，对已核对的修订不可失败。每个被写的坐标修订加一。
///
/// 差量中无法还原的格子（核对时已保证物品登记过，实际不会出现）保持原样，不丢物品。
pub fn commit(state: &mut Containers, stage: ContainersStage, _now_ms: u64) {
    if let Some((pos, next)) = stage.access {
        state.locks.set(pos, next);
        if !stage.writes.contains_key(&pos) {
            let rev = state.revs.entry(pos).or_insert(0);
            *rev = rev.saturating_add(1);
        }
    }
    for (pos, write) in stage.writes {
        state.changes.mark(pos);
        match write {
            Write::Disposal(site) => state.disposals.set(pos, Some(site)),
            Write::Remove => {
                state.disposals.set(pos, None);
                state.chests.remove(&pos);
            }
            Write::Furnace(slots) => {
                let empty = Chest::furnace(Vec::new(), Burn::default(), state.items.clone());
                let mut chest = Chest::new(slots.len(), state.items.clone());
                chest.burn = empty.burn;
                for (i, s) in slots.iter().enumerate() {
                    let Some((key, count)) = s else { continue };
                    chest.slots[i] = state.stack_of(key, *count);
                }
                state.chests.insert(pos, chest);
            }
            Write::Drawer(word, slots) => {
                let mut chest = Chest::new(slots.len(), state.items.clone()).with_cap_word(word);
                for (i, s) in slots.iter().enumerate() {
                    let Some((key, count)) = s else { continue };
                    chest.slots[i] = state.stack_of(key, *count);
                }
                state.chests.insert(pos, chest);
            }
            Write::Image(slots) => {
                let old = state.chests.remove(&pos);
                // 转移只改槽位，燃烧状态与每格容量（抽屉柜）沿用原有的。
                let word = old.as_ref().map_or(0, Chest::cap_word);
                let mut chest = Chest::new(slots.len(), state.items.clone()).with_cap_word(word);
                chest.burn = old.as_ref().and_then(|o| o.burn.clone());
                for (i, s) in slots.iter().enumerate() {
                    let Some((key, count)) = s else { continue };
                    let kept = state.stack_of(key, *count);
                    chest.slots[i] = kept.or_else(|| old.as_ref()?.slots.get(i).copied()?);
                }
                state.chests.insert(pos, chest);
            }
        }
        let rev = state.revs.entry(pos).or_insert(0);
        *rev = rev.saturating_add(1);
    }
    let lifted: Vec<_> = stage
        .moves
        .into_iter()
        .filter_map(|(from, to)| Some((from, to, state.chests.remove(&from)?)))
        .collect();
    for (from, to, chest) in lifted {
        state.chests.insert(to, chest);
        for pos in [from, to] {
            state.changes.mark(pos);
            let rev = state.revs.entry(pos).or_insert(0);
            *rev = rev.saturating_add(1);
        }
    }
}

//! 底座箱子存储：普通箱子不依赖物流玩法包，按世界坐标惰性创建并在拆毁时掉落。
//!
//! 箱子与背包共用物品表；启用工厂包时，管网通过共享句柄
//! 接入同一份 [`Chest`] 实例。

use crate::dropped::Dropped;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 普通箱子的格数。
pub const CHEST_SLOTS: usize = 27;

/// 箱子方块名与格数。`base:warehouse` 仅在工厂包登记了该方块时才会生效。
pub(crate) const CHEST_KINDS: [(&str, usize); 13] = [
    ("base:chest", CHEST_SLOTS),
    ("base:chest_copper", 36),
    ("base:chest_iron", 54),
    // 物流分片的三档箱：36、54、72 格（分片 logistics-misc-2）。
    ("base:chest_t1", 36),
    ("base:chest_t2", 54),
    ("base:chest_t3", 72),
    ("base:warehouse", 72),
    // 后期容器：展示箱 24 格、防爆柜 54 格（分片 logistics-misc-later）。
    ("base:chest_display", 24),
    ("base:chest_blast", 54),
    // 缓冲箱 t0 至 t3：格数是 64 件一组的组数，排出由工厂线的缓冲箱宿主负责。
    ("base:buffer_chest_t0", 1),
    ("base:buffer_chest_t1", 2),
    ("base:buffer_chest_t2", 4),
    ("base:buffer_chest_t3", 9),
];

/// 与背包共用同一种物品栈，附加数据只在本世界的表内比较。
pub type ChestStack = mw_items::ItemStack;

/// 固定格数的箱子，按物品表限制单格容量。
#[derive(Clone, Debug)]
pub struct Chest {
    pub(crate) slots: Vec<Option<ChestStack>>,
    items: Arc<mw_items::ItemRegistry>,
}

impl Chest {
    /// 创建空箱，和使用它的背包共享物品及数据登记表。
    pub fn new(slots: usize, items: Arc<mw_items::ItemRegistry>) -> Self {
        Self {
            slots: vec![None; slots],
            items,
        }
    }

    /// 箱内物品总件数。
    pub fn total(&self) -> u32 {
        self.slots
            .iter()
            .flatten()
            .fold(0u32, |n, s| n.saturating_add(s.count))
    }

    /// 指定物品编号在箱内的总件数。
    pub fn count_of(&self, item: u32) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item.0 == item)
            .fold(0u32, |n, s| n.saturating_add(s.count))
    }

    /// 只读查看全部槽位。
    pub fn slots(&self) -> &[Option<ChestStack>] {
        &self.slots
    }

    /// 覆盖第 `i` 格，超出单格上限或越界的部分原样返回给调用方。
    pub fn set_slot(&mut self, i: usize, stack: Option<ChestStack>) -> Option<ChestStack> {
        let Some(slot) = self.slots.get_mut(i) else {
            return stack;
        };
        let Some(s) = stack.filter(|s| s.count > 0) else {
            *slot = None;
            return None;
        };
        // 旧版允许超出单品上限，原地减少时不得把未取出的余量截断。
        let limit = match *slot {
            Some(old) if old.same_kind(&s) && s.count <= old.count => old.count,
            _ => self.items.max_stack(s.item),
        };
        let kept = s.count.min(limit);
        *slot = Some(s.with_count(kept));
        (s.count > kept).then(|| s.with_count(s.count - kept))
    }

    /// 整体换回先前取下的格子内容，不按单格上限截断。窗口撤销预测时用：
    /// 内容原样还给箱子，再由动作按规则重做。格数不符则不动并返回假。
    pub fn restore_slots(&mut self, slots: Vec<Option<ChestStack>>) -> bool {
        if slots.len() != self.slots.len() {
            return false;
        }
        self.slots = slots;
        true
    }

    /// 箱内还能继续放进多少件 `item`。
    pub fn space_for(&self, item: u32) -> u32 {
        self.slots
            .iter()
            .map(|s| match s {
                Some(s) if s.data.is_none() && s.item.0 == item => {
                    self.items.max_stack(s.item).saturating_sub(s.count)
                }
                None => self.items.max_stack(mw_items::ItemId(item)),
                _ => 0,
            })
            .sum()
    }

    /// 优先补齐同种未满格，再填空格；返回实际放入的件数。
    pub fn give(&mut self, stack: ChestStack) -> u32 {
        let mut left = stack.count;
        for s in self.slots.iter_mut().flatten() {
            if s.same_kind(&stack) && left > 0 {
                let n = left.min(self.items.max_stack(s.item).saturating_sub(s.count));
                s.count += n;
                left -= n;
            }
        }
        for slot in self.slots.iter_mut().filter(|s| s.is_none()) {
            if left == 0 {
                break;
            }
            let n = left.min(self.items.max_stack(stack.item));
            *slot = Some(stack.with_count(n));
            left -= n;
        }
        stack.count - left
    }

    /// 从第一个满足 `filter` 的无数据槽位取出至多 `max` 件。
    pub fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_some_and(|s| s.data.is_none() && filter(s.item.0)))?;
        let s = slot.as_mut()?;
        let n = max.min(s.count);
        let out = s.with_count(n);
        s.count -= n;
        if s.count == 0 {
            *slot = None;
        }
        (n > 0).then_some(out)
    }

    /// 查看第一个满足 `filter` 的无数据槽位内容，不改变箱子。
    pub fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        self.slots
            .iter()
            .flatten()
            .find(|s| s.data.is_none() && filter(s.item.0))
            .copied()
    }
}

/// 窗口与可选管网共用的箱子句柄。
pub type SharedChest = Arc<RwLock<Chest>>;

/// 当前世界已打开或从存档恢复的箱子集合。
pub struct Chests {
    pub(crate) guards: crate::container_edits::Guards,
    kinds: Vec<(BlockId, usize)>,
    buffers: Vec<(BlockId, u8)>,
    pub(crate) items: Arc<mw_items::ItemRegistry>,
    chests: BTreeMap<BlockPos, SharedChest>,
}

impl Chests {
    /// 从方块注册表收集本局已存在的箱子型号。
    pub fn new(registry: &dyn BlockRegistry, items: Arc<mw_items::ItemRegistry>) -> Self {
        Self {
            kinds: CHEST_KINDS
                .iter()
                .filter_map(|&(name, n)| registry.lookup(name).map(|b| (b, n)))
                .collect(),
            buffers: (0..4u8)
                .filter_map(|t| {
                    registry
                        .lookup(&format!("base:buffer_chest_t{t}"))
                        .map(|b| (b, t))
                })
                .collect(),
            items,
            chests: BTreeMap::new(),
            guards: Default::default(),
        }
    }

    /// 这个方块是缓冲箱时返回它的档位（0 到 3）。
    pub fn buffer_tier(&self, block: BlockId) -> Option<u8> {
        self.buffers.iter().find(|b| b.0 == block).map(|b| b.1)
    }

    /// 箱子与背包共用的物品表。
    pub fn items(&self) -> &Arc<mw_items::ItemRegistry> {
        &self.items
    }

    /// 这一格是不是箱子方块。
    pub fn is_chest(&self, world: &World, pos: BlockPos) -> bool {
        self.slots_of(world, pos).is_some()
    }

    fn slots_of(&self, world: &World, pos: BlockPos) -> Option<usize> {
        let block = world.block(pos)?;
        self.kinds.iter().find(|k| k.0 == block).map(|k| k.1)
    }

    /// 取得这一格的箱子存储；方块是箱子但尚未创建存储时惰性建一个空箱。
    pub fn chest_at(&mut self, world: &World, pos: BlockPos) -> Option<SharedChest> {
        if let Some(c) = self.chests.get(&pos) {
            return (!world.is_loaded(pos.chunk()) || self.is_chest(world, pos)).then(|| c.clone());
        }
        let slots = self.slots_of(world, pos)?;
        let chest = Arc::new(RwLock::new(Chest::new(slots, self.items.clone())));
        self.guards.chest(pos, &chest);
        self.chests.insert(pos, chest.clone());
        Some(chest)
    }

    /// 当前已实例化的箱子数量。
    pub fn len(&self) -> usize {
        self.chests.len()
    }

    /// 当前是否没有任何已实例化的箱子。
    pub fn is_empty(&self) -> bool {
        self.chests.is_empty()
    }

    /// 查询已实例化箱子的当前身份编号，供可选管网校验源箱子是否被拆换。
    pub fn identity_at(&self, pos: BlockPos) -> Option<usize> {
        self.chests
            .get(&pos)
            .map(|c| Arc::as_ptr(c) as *const () as usize)
    }

    /// 方块变化时回收被拆毁或替换的箱子，把箱内物品作为通用掉落返回。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut drops = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, .. } = *event else {
                continue;
            };
            if !self.chests.contains_key(&pos) {
                continue;
            }
            let block = crate::container_edits::after_events(world, events, pos);
            if self.kinds.iter().any(|&(b, _)| Some(b) == block) {
                continue;
            }
            let Some(chest) = self.chests.remove(&pos) else {
                continue;
            };
            self.guards.remove_chest(pos, &chest);
            let items: Vec<(u32, u32)> = chest
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .slots()
                .iter()
                .flatten()
                .map(|s| (s.item.0, s.count))
                .collect();
            if !items.is_empty() {
                drops.push(Dropped {
                    pos,
                    items,
                    fluids: Vec::new(),
                });
            }
        }
        drops
    }

    pub(crate) fn entries(&self) -> &BTreeMap<BlockPos, SharedChest> {
        &self.chests
    }

    pub(crate) fn restore(&mut self, pos: BlockPos, chest: Chest) {
        let shared = Arc::new(RwLock::new(chest));
        self.guards.chest(pos, &shared);
        self.chests.insert(pos, shared);
    }
}

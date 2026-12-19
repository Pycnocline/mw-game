//! 底座箱子存储：普通箱子不依赖物流玩法包，按世界坐标惰性创建并在拆毁时掉落。
//!
//! 存档格式与原有的 `"chests"` 域（v1/v2）完全一致；启用工厂包时，管网通过共享句柄
//! 接入同一份 [`Chest`] 实例。

use crate::dropped::Dropped;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 普通箱子的格数。
pub const CHEST_SLOTS: usize = 27;

/// 箱子方块名与格数。`base:warehouse` 仅在工厂包登记了该方块时才会生效。
pub(crate) const CHEST_KINDS: [(&str, usize); 4] = [
    ("base:chest", CHEST_SLOTS),
    ("base:chest_copper", 36),
    ("base:chest_iron", 54),
    ("base:warehouse", 72),
];

/// 箱子格内保存的一堆物品。只记录数字编号和数量，与 `"chests"` 存档字节对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestStack {
    /// 物品注册表编号。
    pub item: u32,
    /// 数量（应大于 0）。
    pub count: u32,
}

/// 固定格数的箱子存储，每格最多保存 `stack_limit` 件同种物品。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chest {
    slots: Vec<Option<ChestStack>>,
    stack_limit: u32,
}

impl Chest {
    /// 创建一个带 `slots` 格、单格上限 `stack_limit` 的空箱子。
    pub fn new(slots: usize, stack_limit: u32) -> Self {
        Self {
            slots: vec![None; slots],
            stack_limit: stack_limit.max(1),
        }
    }

    /// 箱内物品总件数。
    pub fn total(&self) -> u32 {
        self.slots.iter().flatten().map(|s| s.count).sum()
    }

    /// 指定物品编号在箱内的总件数。
    pub fn count_of(&self, item: u32) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    /// 只读查看全部槽位。
    pub fn slots(&self) -> &[Option<ChestStack>] {
        &self.slots
    }

    /// 覆盖第 `i` 格，超出单格上限或越界的部分原样返回给调用方。
    pub fn set_slot(&mut self, i: usize, stack: Option<ChestStack>) -> Option<ChestStack> {
        let limit = self.stack_limit;
        let Some(slot) = self.slots.get_mut(i) else {
            return stack;
        };
        let Some(s) = stack.filter(|s| s.count > 0) else {
            *slot = None;
            return None;
        };
        let kept = s.count.min(limit);
        *slot = Some(ChestStack {
            item: s.item,
            count: kept,
        });
        (s.count > kept).then_some(ChestStack {
            item: s.item,
            count: s.count - kept,
        })
    }

    /// 箱内还能继续放进多少件 `item`。
    pub fn space_for(&self, item: u32) -> u32 {
        self.slots
            .iter()
            .map(|s| match s {
                Some(s) if s.item == item => self.stack_limit.saturating_sub(s.count),
                None => self.stack_limit,
                _ => 0,
            })
            .sum()
    }

    /// 优先补齐同种未满格，再填空格；返回实际放入的件数。
    pub fn give(&mut self, stack: ChestStack) -> u32 {
        let mut left = stack.count;
        for s in self.slots.iter_mut().flatten() {
            if s.item == stack.item && left > 0 {
                let n = left.min(self.stack_limit.saturating_sub(s.count));
                s.count += n;
                left -= n;
            }
        }
        for slot in self.slots.iter_mut().filter(|s| s.is_none()) {
            if left == 0 {
                break;
            }
            let n = left.min(self.stack_limit);
            *slot = Some(ChestStack {
                item: stack.item,
                count: n,
            });
            left -= n;
        }
        stack.count - left
    }

    /// 从第一个满足 `filter` 的槽位取出至多 `max` 件。
    pub fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_some_and(|s| filter(s.item)))?;
        let s = slot.as_mut()?;
        let n = max.min(s.count);
        let out = ChestStack {
            item: s.item,
            count: n,
        };
        s.count -= n;
        if s.count == 0 {
            *slot = None;
        }
        (n > 0).then_some(out)
    }

    /// 查看第一个满足 `filter` 的槽位内容，不改变箱子。
    pub fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        self.slots
            .iter()
            .flatten()
            .find(|s| filter(s.item))
            .copied()
    }
}

/// 窗口与可选管网共用的箱子句柄。
pub type SharedChest = Arc<RwLock<Chest>>;

/// 当前世界已打开或从存档恢复的箱子集合。
pub struct Chests {
    kinds: Vec<(BlockId, usize)>,
    limit: u32,
    chests: BTreeMap<BlockPos, SharedChest>,
}

impl Chests {
    /// 从方块注册表收集本局已存在的箱子型号。
    pub fn new(registry: &dyn BlockRegistry, stack_limit: u32) -> Self {
        Self {
            kinds: CHEST_KINDS
                .iter()
                .filter_map(|&(name, n)| registry.lookup(name).map(|b| (b, n)))
                .collect(),
            limit: stack_limit.max(1),
            chests: BTreeMap::new(),
        }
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
            return Some(c.clone());
        }
        let slots = self.slots_of(world, pos)?;
        let chest = Arc::new(RwLock::new(Chest::new(slots, self.limit)));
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
            if self.is_chest(world, pos) || !self.chests.contains_key(&pos) {
                continue;
            }
            let Some(chest) = self.chests.remove(&pos) else {
                continue;
            };
            let items: Vec<(u32, u32)> = chest
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .slots()
                .iter()
                .flatten()
                .map(|s| (s.item, s.count))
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
        self.chests.insert(pos, Arc::new(RwLock::new(chest)));
    }

    pub(crate) fn limit(&self) -> u32 {
        self.limit
    }
}

//! 服务端箱子与工厂物品管之间的同步。
//!
//! 服务端的箱子是容器域里的数据（可含带附加数据的物品、按坐标计修订），物品管要的是
//! 共享句柄形式的 `Chest`。工厂线按下面的节奏借用服务端箱子：
//!
//! 1. 推进前，用服务端的当前内容刷新物品管用到的箱子（玩家在两刻之间改过的内容因此生效）；
//! 2. 推进；
//! 3. 推进后，只把相对刷新时有变化的格子写回服务端。
//!
//! 两边都没变过的箱子不看，静止时的开销与箱子数无关。
//!
//! 带附加数据的物品物品管取不了：它在句柄里以占位物品出现，写回时原样保留。工厂的搬运不经交接日志，
//! 崩溃重放时由 [重算](../../../docs/design/foundation/tick-input-log.md) 再次发生，所以写回不改容器域修订。

use mw_logistics::client::Shared;
use mw_logistics::store::Chest;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::RwLockReadGuard;

/// 占位物品编号：服务端箱子里物品管取不了的格子（带附加数据的物品）。
const FOREIGN: u32 = mw_logistics::store::SEALED;

/// 服务端箱子一格的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceSlot {
    /// 普通物品：物品编号与件数。
    Plain(u32, u32),
    /// 带附加数据的物品，物品管不碰。
    Foreign,
}

/// 服务端箱子的存取接口，由宿主（服务端）实现。
pub trait ChestSource {
    /// 该坐标箱子的全部格子；没有这个箱子为 `None`。
    fn slots(&self, pos: [i32; 3]) -> Option<Vec<Option<SourceSlot>>>;

    /// 该坐标容器的每格容量覆盖值（抽屉柜）；普通箱子为 `None`，按物品堆叠上限。
    /// 宿主在 [`ChestSource::write`] 里也应按它判断放不下的部分。
    fn slot_cap(&self, _pos: [i32; 3]) -> Option<u32> {
        None
    }

    /// 换算抽屉的大件到小件对照；其他容器为 `None`。
    fn conversion(&self, _pos: [i32; 3]) -> Option<Arc<BTreeMap<u32, u32>>> {
        None
    }

    /// 写回变化的格子：`(格号, 新内容)`，`None` 为清空；箱子不存在则按 `len` 格新建。
    /// 放不下的部分（超过物品单格上限或越界）作为 `(物品编号, 件数)` 返回。
    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)>;
}

/// 一次写回的结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct WriteBack {
    /// 是否改过服务端箱子（宿主据此标记容器域待存档）。
    pub touched: bool,
    /// 放不下的货物：位置、物品编号、件数，宿主应落成掉落物。
    pub overflow: Vec<(BlockPos, u32, u32)>,
}

/// 记着刷新时每个箱子的内容，写回时据此找出变化。
///
/// 两边都没变过的箱子不看。物品管一侧由 [`Containers::take_changed`] 报告，所以一份
/// `Containers` 只能配一个 `ChestSync`；服务端一侧由宿主每轮用 [`ChestSync::note_source`] 报告，
/// 不报告就逐个核对全部箱子，结果相同。
#[derive(Debug, Default)]
pub struct ChestSync {
    loaded: BTreeMap<BlockPos, Vec<Option<Stack>>>,
    /// 至少完整核对过一轮。
    started: bool,
    /// 本轮只看 `pending`，宿主已报告服务端的变化。
    narrow: bool,
    /// 上次刷新以后有过一次不知道哪些变了，刷新之前都要逐个核对。
    unsure: bool,
    /// 还要核对的箱子，可能重复。
    pending: Vec<BlockPos>,
}

fn arr(pos: BlockPos) -> [i32; 3] {
    [pos.x, pos.y, pos.z]
}

fn stacks(chest: &Chest) -> Vec<Option<Stack>> {
    chest.slots().to_vec()
}

fn read(handle: &Shared<Chest>) -> RwLockReadGuard<'_, Chest> {
    handle.read().unwrap_or_else(|e| e.into_inner())
}

fn replace(handle: &Shared<Chest>, chest: Chest) {
    let mut held = handle.write().unwrap_or_else(|e| e.into_inner());
    held.replace(chest);
}

impl ChestSync {
    /// 每轮最先调用，刷新之前可以多次：服务端自上次调用以来变过的箱子。`None` 表示不知道，本轮逐个核对。
    pub fn note_source(&mut self, changed: Option<Vec<[i32; 3]>>) {
        self.unsure |= changed.is_none();
        self.narrow = self.started && !self.unsure;
        let changed = changed.unwrap_or_default().into_iter();
        self.pending
            .extend(changed.map(|[x, y, z]| BlockPos::new(x, y, z)));
    }

    /// 本步要核对的箱子，按坐标升序。变了大半时直接全看，比逐个查找便宜，结果相同。
    fn due(&mut self, cache: &Containers) -> Vec<(BlockPos, Shared<Chest>)> {
        self.pending.extend(cache.take_changed());
        if !self.narrow || self.pending.len() > cache.cached_count() / 2 {
            return cache.cached_chests();
        }
        self.pending.sort_unstable();
        self.pending.dedup();
        let due = self.pending.iter();
        due.filter_map(|&p| Some((p, cache.cached_chest(p)?.clone())))
            .collect()
    }

    /// 推进前、处理方块事件之前：服务端已经没有的箱子（被拆掉）把句柄清空，
    /// 免得物品管一侧的拆箱再掉一遍，服务端那边拆箱时已经掉过了。
    pub fn clear_removed(&mut self, cache: &Containers, source: &dyn ChestSource) {
        for (pos, handle) in self.due(cache) {
            if source.slots(arr(pos)).is_none() && self.loaded.remove(&pos).is_some() {
                let empty = {
                    let c = read(&handle);
                    Chest::new(c.slots().len(), c.stack_limit())
                        .with_unique_kind(c.is_unique_kind())
                };
                replace(&handle, empty);
            }
        }
    }

    /// 推进前：用服务端的当前内容刷新变过的箱子。
    pub fn refresh(&mut self, cache: &Containers, source: &dyn ChestSource) {
        let due = self.due(cache);
        // 刷新过的两边已经一致。服务端没有的箱子留着，写回时还要看。
        self.pending.clear();
        for (pos, handle) in due {
            let Some(slots) = source.slots(arr(pos)) else {
                self.pending.push(pos);
                continue;
            };
            // 抽屉柜每格容量与普通箱不同，沿用句柄原有的格容量。
            let cap = source.slot_cap(arr(pos));
            let (limit, drawer) = {
                let c = read(&handle);
                (
                    cap.unwrap_or(c.stack_limit()),
                    cap.is_some() || c.is_unique_kind(),
                )
            };
            let mut chest = Chest::new(slots.len(), limit)
                .with_unique_kind(drawer)
                .with_conversion(source.conversion(arr(pos)));
            for (i, slot) in slots.iter().enumerate() {
                let stack = match slot {
                    None => continue,
                    Some(SourceSlot::Plain(item, count)) => Stack {
                        item: *item,
                        count: *count,
                    },
                    Some(SourceSlot::Foreign) => Stack {
                        item: FOREIGN,
                        count: 1,
                    },
                };
                chest.set_slot(i, Some(stack));
            }
            self.loaded.insert(pos, stacks(&chest));
            replace(&handle, chest);
        }
        self.started = true;
        self.unsure = false;
    }

    /// 推进后：把相对刷新时有变化的格子写回服务端。占位格子不可改，改了也原样保留。
    pub fn write_back(&mut self, cache: &Containers, source: &mut dyn ChestSource) -> WriteBack {
        let mut out = WriteBack::default();
        let touched = cache.take_changed();
        self.pending.extend(&touched);
        let due = self.due(cache);
        // 工厂碰过的箱子下一轮还要刷新：占位格子要还原，服务端也可能没有照单全收。
        self.pending = touched;
        for (pos, handle) in due {
            let now = stacks(&read(&handle));
            let base = self.loaded.get(&pos);
            let mut changes = Vec::new();
            for (i, slot) in now.iter().enumerate() {
                let before = base.and_then(|b| b.get(i)).copied().flatten();
                if *slot == before || before.is_some_and(|s| s.item == FOREIGN) {
                    continue;
                }
                changes.push((i, slot.map(|s| (s.item, s.count))));
            }
            if changes.is_empty() {
                continue;
            }
            for (item, count) in source.write(arr(pos), now.len(), &changes) {
                out.overflow.push((pos, item, count));
            }
            out.touched = true;
            self.loaded.insert(pos, now);
        }
        out
    }
}

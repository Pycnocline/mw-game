//! 服务端容器域作为物品管的箱子来源：普通物品交给物品管，带附加数据的物品物品管不碰。
//! 写回不经暂存差量与交接日志：工厂的搬运由崩溃重放按游戏时间重新算出（见设计文档
//! `docs/design/foundation/tick-input-log.md` 第 3 节）。

use mw_factory_host::{ChestSource, SourceSlot};
use mw_items::{ItemId, ItemStack};
use mw_mod_containers::{Chest, Containers, RATIO};
use std::collections::BTreeMap;
use std::sync::Arc;

impl super::FactoryHost {
    /// 重建前把箱罐接到当前维度的权限表。只共享索引，运行中的管线持有单格的权限。
    pub(in crate::authority) fn bind_locks(&mut self, locks: &mw_mod_containers::Locks) {
        self.containers.tanks().ports = locks.ports().for_mirror();
        self.state.tanks.ports = locks.ports().for_mirror();
    }
}

/// 借用服务端容器域的箱子来源。
pub(in crate::authority) struct ServerChests<'a>(pub(in crate::authority) &'a mut Containers);

impl ChestSource for ServerChests<'_> {
    fn slots(&self, pos: [i32; 3]) -> Option<Vec<Option<SourceSlot>>> {
        let chest = self.0.get(pos)?;
        // 熔炉不是箱子，物品管不接。
        if chest.is_furnace() {
            return None;
        }
        Some(
            chest
                .slots()
                .iter()
                .map(|s| {
                    s.map(|s| match s.data {
                        None => SourceSlot::Plain(s.item.0, s.count),
                        Some(_) => SourceSlot::Foreign,
                    })
                })
                .collect(),
        )
    }

    fn slot_cap(&self, pos: [i32; 3]) -> Option<u32> {
        self.0.get(pos)?.slot_cap()
    }

    fn conversion(&self, pos: [i32; 3]) -> Option<Arc<BTreeMap<u32, u32>>> {
        self.0.get(pos).filter(|c| c.converting())?;
        let ids = self.0.pairs().iter().map(|(l, s)| (l.0, s.0));
        Some(Arc::new(ids.collect()))
    }

    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        let mut slots: Vec<Option<ItemStack>> = match self.0.get(pos) {
            Some(c) => c.slots().to_vec(),
            None => vec![None; len],
        };
        let cap_of = self.0.get(pos).and_then(Chest::slot_cap);
        let converting = self.0.get(pos).is_some_and(Chest::converting);
        let mut overflow = Vec::new();
        for &(i, new) in changes {
            let Some(slot) = slots.get_mut(i) else {
                if let Some((item, count)) = new {
                    overflow.push((item, count));
                }
                continue;
            };
            match new {
                None => *slot = None,
                Some((mut item, mut count)) => {
                    // 换算抽屉里只存小件。
                    let small = self.0.pairs().get(&ItemId(item)).filter(|_| converting);
                    if let Some(small) = small {
                        (item, count) = (small.0, count.saturating_mul(RATIO));
                    }
                    let cap = cap_of
                        .unwrap_or_else(|| self.0.items().max_stack(ItemId(item)))
                        .max(1);
                    let kept = count.min(cap);
                    *slot = Some(ItemStack::new(ItemId(item), kept));
                    if count > kept {
                        overflow.push((item, count - kept));
                    }
                }
            }
        }
        self.0.set_slots(pos, slots);
        overflow
    }
}

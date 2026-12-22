//! 机柜插槽的联机点击。装还是拆只看库网当前状态和记下的手持物品，重放结果一致。

use super::{BagMove, Carried};
use crate::VaultNet;
use mw_items::ItemRegistry;
use mw_world::BlockPos;

impl VaultNet {
    /// 点击的背包变化：装得进交出一件部件，否则收回插槽里的全部部件。空插槽且装不进为 `None`。
    pub(super) fn cabinet_bag(
        &self,
        pos: BlockPos,
        socket: usize,
        slot: Option<u16>,
        part: &Carried,
        items: &ItemRegistry,
    ) -> Option<BagMove> {
        let mut out = BagMove::default();
        match slot {
            Some(slot) if self.cabinet_fits(pos, socket, &part.item) => {
                out.take = Some((slot, part.clone()));
            }
            _ => {
                let view = self.cabinet(pos)?;
                out.give = crate::slot_items(view.slots.get(socket)?)
                    .into_iter()
                    .flatten()
                    .filter(|n| items.id(n).is_some())
                    .map(|n| Carried::plain(&n))
                    .collect();
                if out.give.is_empty() {
                    return None;
                }
            }
        }
        Some(out)
    }

    /// 改机柜一侧。返回 `false` 时没有变化。
    pub(super) fn cabinet_click(
        &mut self,
        pos: BlockPos,
        socket: usize,
        part: &Carried,
        items: &ItemRegistry,
    ) -> bool {
        if self.cabinet_fits(pos, socket, &part.item) {
            return self.cabinet_insert(pos, socket, &part.item);
        }
        !self.cabinet_take(pos, socket, items).is_empty()
    }
}

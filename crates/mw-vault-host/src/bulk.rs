//! 巨库控制器的查看与指定物品。

use crate::VaultNet;
use mw_vault::bulk;
use mw_vault::media::Medium;
use mw_vault::Key;
use mw_world::BlockPos;

/// 一座巨库此刻的样子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BulkView {
    /// 装物品还是流体。
    pub medium: Medium,
    /// 叠满的储量层数。
    pub layers: u32,
    /// 物品巨库指定的物品。
    pub locked: Option<Key>,
    /// 现存数量，件或毫升。
    pub used: u64,
    /// 容量。
    pub capacity: u64,
    /// 超量销毁是否开着。
    pub void_overflow: bool,
}

impl VaultNet {
    /// `pos` 处的巨库控制器；不是控制器时为 `None`。
    pub fn bulk_view(&mut self, pos: BlockPos) -> Option<BulkView> {
        let medium = self.site().bulk_medium(pos)?;
        let layers = self.site().bulk_layers(pos);
        let store = self.stored().disk(pos, 0)?;
        let held = store.contents().next().map(|(k, _)| k);
        Some(BulkView {
            medium,
            layers,
            locked: bulk::locked(store).or(held),
            used: store.used(),
            capacity: store.limits.total,
            void_overflow: store.void_overflow,
        })
    }

    pub(crate) fn is_item_bulk(&mut self, pos: BlockPos) -> bool {
        self.site().bulk_medium(pos) == Some(Medium::Item)
    }

    /// 切换物品巨库的超量销毁。还没指定物品时开不了，返回 `false`。
    pub fn bulk_toggle_void(&mut self, pos: BlockPos) -> bool {
        if self.site().bulk_medium(pos).is_none() {
            return false;
        }
        let Some(mut store) = self.racks().eject(pos, 0) else {
            return false;
        };
        let on = !store.void_overflow;
        let done = bulk::set_void(&mut store, on);
        // 刚取出的位置一定空着。取出再放回让网络索引看到新状态。
        let _ = self.racks().insert(pos, 0, store);
        done
    }

    /// 指定物品巨库收哪一种。里面还有别的东西时换不了。
    pub fn bulk_lock(&mut self, pos: BlockPos, key: Option<Key>) -> bool {
        if self.site().bulk_medium(pos).is_none() {
            return false;
        }
        let Some(mut store) = self.racks().eject(pos, 0) else {
            return false;
        };
        let done = bulk::lock(&mut store, key);
        // 刚取出的位置一定空着。取出再放回让网络索引看到新名单。
        let _ = self.racks().insert(pos, 0, store);
        done
    }
}

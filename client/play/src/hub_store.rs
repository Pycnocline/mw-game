//! 联柜器的管线端点：放货时实时查名册，只往范围内已装同种物品的抽屉柜放。

use crate::chests::ChestStack;
use crate::chests_drawer::{Roster, HUB_MAX_CABINETS};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_world::BlockPos;
use std::sync::TryLockError;

/// 只收不出；按坐标顺序，最多连接 [`HUB_MAX_CABINETS`] 个抽屉柜。
pub(crate) struct HubStore {
    roster: Roster,
    hub: BlockPos,
    reach: i32,
}

impl HubStore {
    pub(crate) fn new(roster: Roster, hub: BlockPos, reach: i32) -> Self {
        Self { roster, hub, reach }
    }
}

impl ItemStore for HubStore {
    fn give(&mut self, stack: Stack) -> u32 {
        let roster = self.roster.read().unwrap_or_else(|e| e.into_inner());
        let hub = self.hub;
        let members = roster
            .iter()
            .filter(|(p, c)| {
                let far = (p.x - hub.x)
                    .abs()
                    .max((p.y - hub.y).abs())
                    .max((p.z - hub.z).abs());
                // 推送方占着的源柜读不了，直接跳过，不能等这把锁（#2146）。
                far <= self.reach
                    && match c.try_read() {
                        Ok(c) => c.cap.is_some(),
                        Err(TryLockError::Poisoned(e)) => e.into_inner().cap.is_some(),
                        Err(TryLockError::WouldBlock) => false,
                    }
            })
            .take(HUB_MAX_CABINETS);
        let mut left = stack.count;
        for (_, m) in members {
            if left == 0 {
                break;
            }
            let mut c = match m.try_write() {
                Ok(c) => c,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                Err(TryLockError::WouldBlock) => continue,
            };
            if c.count_of(stack.item) > 0 {
                left -= c.give(ChestStack::new(mw_items::ItemId(stack.item), left));
            }
        }
        stack.count - left
    }

    fn take(&mut self, _max: u32, _filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        None
    }

    fn peek(&self, _filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chests::Chest;
    use std::sync::{Arc, RwLock};

    /// 源柜正被推送方写锁住时，联柜器把货给另一个装着同种物品的柜（#2146）。
    #[test]
    fn the_pushing_cabinet_is_skipped_instead_of_locked_again() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (items, _) = crate::default_items().unwrap();
            let items = Arc::new(items);
            let id = items.id("cobble").unwrap();
            let cabinet = |n| {
                let mut c = Chest::new(1, items.clone());
                c.cap = Some(2048);
                c.give(ChestStack::new(id, n));
                Arc::new(RwLock::new(c))
            };
            let (source, other) = (cabinet(5), cabinet(8));
            let roster = Roster::default();
            let mut entries = roster.write().unwrap();
            entries.insert(BlockPos::new(1, 0, 0), source.clone());
            entries.insert(BlockPos::new(2, 0, 0), other.clone());
            drop(entries);
            let mut hub = HubStore::new(roster, BlockPos::new(0, 0, 0), 12);
            let held = source.write().unwrap();
            let taken = hub.give(Stack {
                item: id.0,
                count: 3,
            });
            let kept = held.count_of(id.0);
            done.send((taken, kept, other.read().unwrap().count_of(id.0)))
                .unwrap();
        });
        let got = finished.recv_timeout(std::time::Duration::from_secs(20));
        assert_eq!(got, Ok((3, 5, 11)));
    }
}

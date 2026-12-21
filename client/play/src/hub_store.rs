//! 联柜器的管线端点：放货时实时查名册，只往范围内已装同种物品的抽屉柜放。

use crate::chests::ChestStack;
use crate::chests_drawer::{Roster, HUB_MAX_CABINETS};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_world::BlockPos;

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
                far <= self.reach && c.read().unwrap_or_else(|e| e.into_inner()).cap.is_some()
            })
            .take(HUB_MAX_CABINETS);
        let mut left = stack.count;
        for (_, m) in members {
            if left == 0 {
                break;
            }
            let mut c = m.write().unwrap_or_else(|e| e.into_inner());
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

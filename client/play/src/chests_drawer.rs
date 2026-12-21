//! 抽屉柜与联柜器在箱子表上的操作：容量覆盖值、加深件、联柜器的连接范围。

use crate::chests::{Chests, SharedChest};
use mw_world::{BlockAccess, BlockPos, World};

/// 一个抽屉柜最多装几个加深件。
pub(crate) const MAX_DEPTH_KITS: u32 = 3;
/// 一个联柜器最多连接的抽屉柜数。
#[cfg(feature = "factory")]
pub(crate) const HUB_MAX_CABINETS: usize = 32;

/// 箱子名册：联柜器端点在放货时实时读取，后放的柜子也能收货。
pub(crate) type Roster =
    std::sync::Arc<std::sync::RwLock<std::collections::BTreeMap<BlockPos, SharedChest>>>;

impl Chests {
    /// 登记一个箱子，名册同步。
    pub(crate) fn insert_entry(&mut self, pos: BlockPos, chest: SharedChest) {
        let mut roster = self.roster.write().unwrap_or_else(|e| e.into_inner());
        roster.insert(pos, chest.clone());
        drop(roster);
        self.chests.insert(pos, chest);
    }

    /// 移除一个箱子，名册同步。
    pub(crate) fn remove_entry(&mut self, pos: BlockPos) -> Option<SharedChest> {
        let mut roster = self.roster.write().unwrap_or_else(|e| e.into_inner());
        roster.remove(&pos);
        drop(roster);
        self.chests.remove(&pos)
    }

    /// 这一格是不是联柜器。
    pub fn is_hub(&self, world: &World, pos: BlockPos) -> bool {
        self.hub.is_some() && world.block(pos) == self.hub
    }

    /// 联柜器当前的连接范围：12 格加延伸件（每个 6 格）。
    #[cfg(feature = "factory")]
    pub(crate) fn hub_reach(&self, world: &World, hub: BlockPos) -> i32 {
        mw_logistics::logistics_drawers_later::relay_reach([hub.x, hub.y, hub.z], |c| {
            self.relay.is_some() && world.block(BlockPos::new(c[0], c[1], c[2])) == self.relay
        })
    }

    /// 把方块型号的基础容量写进已实例化的箱子：抽屉柜容量不低于基础值（装过加深件的保持更大值，
    /// 读档后也一样），普通箱子没有覆盖值。
    pub(crate) fn apply_cap(&self, world: &World, pos: BlockPos, shared: &SharedChest) {
        let Some((_, base)) = self.slots_of(world, pos) else {
            return;
        };
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        let converting = self.convert_block.is_some() && world.block(pos) == self.convert_block;
        chest.convert = converting.then(|| self.pairs.clone());
        let want = match (base, chest.cap) {
            (Some(b), Some(c)) if c >= b => Some(c),
            (b, _) => b,
        };
        if chest.cap != want {
            chest.cap = want;
        }
        chest.settle_large();
    }

    /// 给抽屉柜装一个加深件：每格容量多一份基础容量，最多 [`MAX_DEPTH_KITS`] 个。
    /// 不是抽屉柜或已装满时返回假。
    pub(crate) fn install_depth_kit(
        &self,
        world: &World,
        pos: BlockPos,
        shared: &SharedChest,
    ) -> bool {
        let Some((_, Some(base))) = self.slots_of(world, pos) else {
            return false;
        };
        self.apply_cap(world, pos, shared);
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        let cur = chest.cap.unwrap_or(base);
        if cur >= base * (1 + MAX_DEPTH_KITS) {
            return false;
        }
        chest.cap = Some(cur + base);
        true
    }
}

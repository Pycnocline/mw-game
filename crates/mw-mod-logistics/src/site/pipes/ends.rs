//! 管线两端的端点判定：机器和箱子。

use super::*;

/// 机器和箱子都是端点，箱子是容器：从箱子流向机器。
pub(super) struct WorldEnds<'a, C> {
    pub(super) factory: &'a Factory,
    pub(super) chests: &'a C,
    pub(super) world: &'a World,
}

impl<C: ChestAccess> Ends for WorldEnds<'_, C> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.is_container(p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.chests.is_chest_block(self.world, p)
    }
}

impl Pipes {
    /// 一端的身份和存储句柄。`source` 为真时机器取货按物品表，否则只收货。
    pub(super) fn open_end<C: ChestAccess>(
        &self,
        factory: &Factory,
        chests: &mut C,
        world: &World,
        pos: BlockPos,
        source: bool,
    ) -> Option<(End, Shared<dyn ItemStore>)> {
        if let Some(id) = factory.machines.machine_at(pos) {
            let end = if source { self.item_count } else { 0 };
            return Some((End::Machine(id), factory.machine_face_range(id, end)?));
        }
        let (identity, store) = chests.chest_endpoint(world, pos)?;
        Some((End::Chest(pos, identity), store))
    }
}

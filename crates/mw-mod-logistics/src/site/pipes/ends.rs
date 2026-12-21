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

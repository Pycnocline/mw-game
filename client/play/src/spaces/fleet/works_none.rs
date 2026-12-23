//! 没有工厂玩法时的空实现，接口与 `works` 相同。
use crate::game::VoxelGame;
use crate::host::Host;
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry};

#[derive(Default)]
pub(in crate::spaces) struct Works;

impl Works {
    pub fn restored(_: impl Iterator<Item = SpaceKey>) -> Self {
        Self
    }

    pub fn touch(&mut self, _: SpaceKey) {}

    pub fn touch_cell(&mut self, _: SpaceKey, _: BlockPos) {}
}

pub(super) struct Boarding;

impl Boarding {
    pub fn takes(&self, _: BlockPos, _: BlockId) -> bool {
        false
    }
}

pub(super) fn boarding(_: &Host, _: &dyn BlockRegistry) -> Boarding {
    Boarding
}

impl VoxelGame {
    pub(super) fn settle_works(&mut self) {}

    pub(super) fn haul_works(&mut self, _: &[(BlockPos, BlockPos)], _: u8) {}

    pub(in crate::spaces) fn touch_works(&mut self, _: SpaceKey) {}

    pub(in crate::spaces) fn works_on_ring(&self, _: BlockId) -> bool {
        false
    }

    pub(in crate::spaces) fn sync_works(&mut self) {}

    pub(super) fn join_docks(&mut self) {}

    pub(super) fn take_spilled(&mut self, _: BlockPos) -> Vec<ItemStack> {
        Vec::new()
    }

    pub(super) fn works_pockets(&self) -> Vec<BlockPos> {
        Vec::new()
    }

    pub(super) fn drop_stowed(&mut self) {}

    pub(super) fn loses_aboard(&self, _: BlockId) -> bool {
        false
    }

    pub(in crate::spaces) fn drop_spilled(&mut self) {}

    pub(super) fn works_at(&self, _: BlockPos) -> bool {
        false
    }
}

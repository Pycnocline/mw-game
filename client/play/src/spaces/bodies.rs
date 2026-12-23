//! 在大环上放占好几格的整机：先看各格空不空，再连占位格一起放下。
use super::ring::check_ring_place;
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::IVec3;
use mw_space_store::SpaceKey;
use mw_world::body::fill_block;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, AIR};

impl SpaceHost {
    /// 放一格并记下来给工厂看，不重算重量，只给大环用。
    pub(super) fn put_cell(&mut self, key: SpaceKey, at: BlockPos, block: BlockId) {
        if let Some(space) = self.spaces.get_mut(key) {
            space.set(at, block);
        }
        self.note_cell(key, at);
    }

    /// 大环上这一格变了。
    pub(super) fn note_cell(&mut self, key: SpaceKey, at: BlockPos) {
        if let Some(space) = self.spaces.get(key) {
            self.works.touch_cell(key, space.normalize(at));
        }
    }
}

impl VoxelGame {
    /// 整机主格以外要放的占位格；单格方块为空。有一格被占、碰到玩家或伸到边缘上就放不下。
    pub(super) fn body_room(
        &self,
        key: SpaceKey,
        at: BlockPos,
        block: BlockId,
    ) -> Option<Vec<(BlockPos, BlockId)>> {
        let cells = match self.registry.body(block) {
            Some(Body::Home(cells)) => cells,
            Some(Body::Fill(_)) => return None,
            None => return Some(Vec::new()),
        };
        let space = self.dim.spaces.spaces.get(key)?;
        let me = self.player.body.aabb(&self.player.cfg);
        let room = |p: BlockPos| {
            check_ring_place(space, p).is_ok()
                && !me.overlaps_cell(IVec3::new(p.x, p.y, p.z))
                && space.get(p) == AIR
        };
        let put = |cell: &mw_world::body::Cell| {
            let p = at.offset(cell.at);
            room(p).then_some(())?;
            Some((p, fill_block(&*self.registry, cell.link)?))
        };
        cells.iter().map(put).collect()
    }
}

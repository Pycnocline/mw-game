//! 占好几格的整机对玩家来说是一台机器：点哪一格都算点主格，描边描整台，缺了一角就整台倒下。

use crate::game::VoxelGame;
use mw_player::{FrameOutput, UseAction};
use mw_world::body::{cells_of, home_of};
use mw_world::{BlockId, BlockPos, BlockRegistry, Body};

/// 格内的一个盒子，两角按 0..=1。
pub(crate) type CellBox = ([f32; 3], [f32; 3]);

impl VoxelGame {
    /// 右键点在整机的占位格上时，当作点了主格。
    pub(crate) fn aim_at_home(&self, out: &mut FrameOutput) {
        if let Some(UseAction::Use(cell)) = &mut out.action {
            let home = self.machine_home(BlockPos::new(cell.x, cell.y, cell.z));
            *cell = glam::IVec3::new(home.x, home.y, home.z);
        }
    }

    /// `at` 所属整机的主格；不是整机就原样返回。
    pub fn machine_home(&self, at: BlockPos) -> BlockPos {
        home_of(self.dim.streamer.world(), &*self.registry, at).map_or(at, |(home, _)| home)
    }

    /// 是不是整机的占位格。
    pub(crate) fn is_fill(&self, block: BlockId) -> bool {
        matches!(self.registry.body(block), Some(Body::Fill(_)))
    }

    /// 整机各格的线框，坐标相对 `at` 那一格；单格方块返回 `None`。
    pub(crate) fn whole_outline(&self, at: BlockPos) -> Option<Vec<Vec<CellBox>>> {
        let (home, block) = home_of(self.dim.streamer.world(), &*self.registry, at)?;
        let cells: Vec<BlockPos> = cells_of(&*self.registry, home, block).collect();
        if cells.is_empty() {
            return None;
        }
        let from = |p: BlockPos| [p.x - at.x, p.y - at.y, p.z - at.z].map(|v| v as f32);
        let boxes = std::iter::once(home).chain(cells).map(from);
        Some(vec![boxes.map(|lo| (lo, lo.map(|v| v + 1.))).collect()])
    }

    /// 在 `at` 放下 `block` 时，它要占的格子里有没有哪格碰到玩家。
    pub(crate) fn body_hits(
        &self,
        at: BlockPos,
        block: BlockId,
        overlap: impl Fn(BlockPos) -> bool,
    ) -> bool {
        cells_of(&*self.registry, at, block).any(overlap)
    }
}

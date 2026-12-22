//! 未成形多方块控制器的查询与开窗目标。单机读本地工厂；联机局没有这份索引。

use crate::VoxelGame;
pub use mw_mod_structure::PlanCell;
use mw_world::BlockPos;

impl VoxelGame {
    /// 控制器处还差哪些方块；已成形或那里不是控制器返回 `None`。
    pub fn structure_plan(&self, pos: BlockPos) -> Option<Vec<PlanCell>> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        factory.structures.plan(pos)
    }

    /// 本帧晚些时候才定的开窗目标：手持入口优先；空手点没搭完的控制器开缺料清单。
    pub(crate) fn late_window(
        &self,
        pouch: bool,
        bare_click: bool,
        aimed: Option<BlockPos>,
        opened: Option<BlockPos>,
    ) -> Option<BlockPos> {
        if pouch {
            return Some(crate::POUCH);
        }
        opened.or_else(|| aimed.filter(|&p| bare_click && self.structure_plan(p).is_some()))
    }
}

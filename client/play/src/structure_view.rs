//! 未成形多方块控制器的查询与开窗目标。单机读本地工厂；联机向服务端查询。

use crate::VoxelGame;
pub use mw_factory_host::{CellState, PlanSheet};
pub use mw_mod_structure::PlanCell;
use mw_mod_structure::StructureSite;
use mw_world::BlockPos;

impl VoxelGame {
    /// 控制器处还差哪些方块；已成形或那里不是控制器返回 `None`。
    pub fn structure_plan(&self, pos: BlockPos) -> Option<Vec<PlanCell>> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        factory.structures.plan(pos)
    }

    /// 这里的控制器外面有没有配套厂房可以一起搭。单机和联机都能问。
    pub fn has_hall(&self, pos: BlockPos) -> bool {
        let Some(id) = self.block(pos) else {
            return false;
        };
        if let Some(life) = &self.remote_life {
            let site = life.controllers.as_ref().and_then(Option::as_ref);
            return site.is_some_and(|s| s.has_hall(id));
        }
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.is_some_and(|f| f.structures.has_hall(id))
    }

    /// 联机：这一格是不是某种多方块的控制器，是就向服务端要清单。
    pub(crate) fn controller_here(&mut self, pos: BlockPos) -> bool {
        let Some(id) = self.block(pos) else {
            return false;
        };
        let registry = &*self.registry;
        let Some(life) = &mut self.remote_life else {
            return false;
        };
        let site = life.controllers.get_or_insert_with(|| {
            let list = mw_factory_host::structure_blueprints(registry);
            let list: Vec<&str> = list.iter().map(String::as_str).collect();
            let mut site = StructureSite::new(registry, &list).ok()?;
            site.add_star_forge(registry);
            Some(site)
        });
        site.as_ref().is_some_and(|s| s.is_controller(id))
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

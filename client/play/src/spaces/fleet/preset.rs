//! 用命令搭现成的载具，给玩家照着学，也给截图和演示用。图纸在 `mw-vehicle-plan`。
use crate::game::VoxelGame;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, AIR};

/// 有哪几种。
pub use mw_vehicle_plan::PLANS as PRESETS;

impl VoxelGame {
    /// 在 `at` 上方搭一辆现成的载具，返回核心的位置。地方不够或没有这一种时返回原因。
    pub fn build_vehicle(&mut self, what: &str, at: BlockPos) -> Result<BlockPos, String> {
        let plan =
            mw_vehicle_plan::plan(what).ok_or_else(|| crate::i18n::tr("play.vehicle.unknown"))?;
        if self.remote_life.is_some() {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        }
        let place = |c| at.offset(c);
        let world = self.dim.streamer.world();
        let clear = |b: BlockId| super::free(&*self.registry, b);
        if !plan
            .cells()
            .all(|(c, _)| world.block(place(c)).is_some_and(clear))
        {
            return Err(crate::i18n::tr("play.vehicle.no_room"));
        }
        for (c, name) in plan.cells() {
            let id = self.registry.lookup(name);
            // 正面朝南，人从后面看着车头。
            let id = id.map(|id| self.registry.variant(id, 2).unwrap_or(id));
            self.set_block(place(c), id.unwrap_or(AIR));
        }
        Ok(place(plan.core()))
    }
}

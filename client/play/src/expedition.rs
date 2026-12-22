//! 废城探险固定地图在单机宿主里的接线：生成阶段、站点出货与改世界的请求。

use crate::game::VoxelGame;
use mw_factory_host::{SiteHost, WorldAccess};
use mw_packs::expedition as site;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, AIR};
use mw_worldgen::WorldGen;

/// 固定地图的预设名。
pub use mw_packs::expedition::EXPEDITION_PRESET;

/// 按预设给生成器接上固定地图；其他预设原样返回。
pub(crate) fn dress(mut gen: WorldGen, preset: &str, reg: &Registry) -> Result<WorldGen, String> {
    if preset == EXPEDITION_PRESET {
        gen.stages.push(site::district_stage(reg)?);
    }
    Ok(gen)
}

/// 让站点宿主收这张地图的出货与改世界请求。
pub(crate) fn watch(sites: &mut SiteHost) {
    sites.watch_stock::<site::DepotView>(site::DEPOT_ID);
    sites.watch_stock::<site::PumpView>(site::PUMP_ID);
    sites.watch_stock::<site::LockerView>(site::LOCKER_ID);
    sites.watch_writes::<site::DepotView>(site::DEPOT_ID);
    sites.watch_writes::<site::PumpView>(site::PUMP_ID);
}

/// 站点请求里空气的名字（站点只接受带命名空间的标识）。
const AIR_NAME: &str = "base:air";

struct Access<'a> {
    world: &'a mut mw_world::World,
    reg: &'a Registry,
}

impl WorldAccess for Access<'_> {
    fn block_name(&self, pos: BlockPos) -> Option<String> {
        let id = self.world.block(pos)?;
        if id == AIR {
            return Some(AIR_NAME.into());
        }
        self.reg.def(id).map(|d| d.name.clone())
    }

    fn set_block(&mut self, pos: BlockPos, name: &str) -> bool {
        let id = if name == AIR_NAME {
            Some(AIR)
        } else {
            self.reg.lookup(name)
        };
        id.is_some_and(|id| self.world.set_block_with(pos, id, self.reg).is_some())
    }
}

impl VoxelGame {
    /// 工厂推进之后执行站点排下的读写：点灯、开闸。
    pub(crate) fn pump_site_writes(&mut self) {
        let Some(sites) = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|s| s.factory.as_mut())
            .and_then(|f| f.sites.as_mut())
        else {
            return;
        };
        let mut access = Access {
            world: self.dim.streamer.world_mut(),
            reg: &self.registry,
        };
        sites.pump_writers(&mut access);
    }
}

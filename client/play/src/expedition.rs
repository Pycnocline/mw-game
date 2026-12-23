//! 废城探险固定地图在单机宿主里的接线：生成阶段与站点出货。改世界的请求走通用的世界泵。

use mw_factory_host::SiteHost;
use mw_packs::expedition as site;
use mw_world::Registry;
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

/// 让站点宿主给这张地图的三种站点开出货盘与交料口。
pub(crate) fn watch(sites: &mut SiteHost) {
    sites.watch_stock::<site::DepotView>(site::DEPOT_ID);
    sites.watch_stock::<site::PumpView>(site::PUMP_ID);
    sites.watch_stock::<site::LockerView>(site::LOCKER_ID);
}

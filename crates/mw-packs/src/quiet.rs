//! 不刷敌怪的区域：单机与服务端都从站点视图里取，再交给战斗宿主。

use mw_mod_magic::AltarView;
use mw_runtime::sites::SiteViews;
use mw_runtime::World;

/// 现在生效的区域：中心格与半径，按站点位置升序。
pub fn quiet_zones(sim: &World) -> Vec<([i32; 3], u32)> {
    let Some((_, views)) = sim.snapshot::<SiteViews<AltarView>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter(|(_, v)| v.calm_left_ms > 0)
        .map(|(p, v)| ([p.x, p.y, p.z], v.calm_radius))
        .collect()
}

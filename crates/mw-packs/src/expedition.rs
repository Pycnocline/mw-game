//! 废城探险固定地图的内容声明：方块与三种站点。方块只出现在固定地图里，拆不掉也造不出。

use map::{DEPOT, LAMP_OFF, LAMP_ON, LOCKER, PUMP, SLUICE};
pub use mw_expedition::{map, rules, EXPEDITION_PRESET, STAGE_BLOCKS};
pub use mw_mod_expedition::{DepotView, LockerView, PumpView, DEPOT_ID, LOCKER_ID, PUMP_ID};
use mw_runtime::sites::world_link::{collect, CollectRequests};
use mw_runtime::ModuleSet;
use mw_world::{BlockRegistry, Registry, TextureLayout, UNBREAKABLE};

/// 亮灯的发光等级。
const LAMP_LIGHT: u8 = 14;

/// 地图方块，按登记顺序。
pub(crate) const BLOCKS: [&str; 6] = [DEPOT, PUMP, LOCKER, LAMP_OFF, LAMP_ON, SLUICE];

/// 把地图方块追加到方块表末尾。已有同名方块时跳过。
pub fn register_blocks(registry: &mut Registry) -> Result<(), String> {
    for name in BLOCKS {
        if registry.lookup(name).is_some() {
            continue;
        }
        let mut def = registry.texture_slots().solid(name, TextureLayout::Cube)?;
        def.break_ms = UNBREAKABLE;
        def.usable = [DEPOT, PUMP, LOCKER].contains(&name);
        if name == LAMP_ON {
            def.emission = LAMP_LIGHT;
        }
        if name == SLUICE {
            def.opaque = false;
        }
        registry.register(def)?;
    }
    Ok(())
}

/// 装入三种站点模块，返回各自的（目标名、绑定方块名）。
pub(crate) fn modules(set: &mut ModuleSet) -> [(&'static str, &'static str); 3] {
    set.add(mw_mod_expedition::DepotModule);
    set.add(mw_mod_expedition::PumpModule);
    set.add(mw_mod_expedition::LockerModule);
    [
        (mw_mod_expedition::DEPOT_ID, DEPOT),
        (mw_mod_expedition::PUMP_ID, PUMP),
        (mw_mod_expedition::LOCKER_ID, LOCKER),
    ]
}

/// 要读写世界的站点（登记台点灯、泵站开闸），宿主按这个顺序泵它们。
pub(crate) fn world_sites() -> [(&'static str, CollectRequests); 2] {
    [
        (DEPOT_ID, collect::<DepotView>),
        (PUMP_ID, collect::<PumpView>),
    ]
}

/// 铺固定地图的生成阶段；方块表缺件时报错。
pub fn district_stage(registry: &Registry) -> Result<Box<dyn mw_expedition::Stage>, String> {
    let blocks = mw_expedition::DistrictBlocks::resolve(registry)?;
    Ok(Box::new(mw_expedition::DistrictStage(blocks)))
}

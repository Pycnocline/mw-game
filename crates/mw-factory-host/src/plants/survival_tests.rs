//! 厂房里的每一样方块，生存模式都要造得出来：设备、终端、配套柜子和图纸上的每一格。
//!
//! 加了设备或图纸而没给配方、或者配料从原料走不通，这里会点名。

use std::collections::BTreeSet;

use super::{shared, PLANTS};
use crate::hall_print::HALL_PRINTS;

/// 图纸上的方块名对应哪种物品：去掉朝向；点亮的灯放的是灯本身。
fn item_key(name: &str) -> &str {
    let base = name.split_once(':').map_or(name, |(base, _)| base);
    mw_world::glow::base_name(base)
}

/// 全部厂房用得到的方块名，不带 `base:` 和朝向。
fn plant_blocks() -> BTreeSet<&'static str> {
    let mut out: BTreeSet<_> = shared::MODULES.iter().map(|m| m.0).collect();
    for plant in PLANTS {
        out.insert(plant.terminal);
        out.extend(plant.steps.iter().map(|s| s.block));
    }
    for print in HALL_PRINTS {
        let names = print.layout().into_values();
        out.extend(names.map(item_key));
    }
    out
}

#[test]
fn every_plant_block_can_be_built_in_survival() {
    let extra = super::car::tests::vehicle_items();
    let (items, recipes) = mw_content::plant_items_with(&extra).unwrap();
    let have = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    let lost: Vec<_> = plant_blocks()
        .into_iter()
        .filter(|b| !have.contains(*b))
        .collect();
    assert!(lost.is_empty(), "生存里造不出来：{lost:?}");
}

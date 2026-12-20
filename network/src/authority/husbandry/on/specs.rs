//! 畜牧方块在宿主规则表里的破坏规格与实心属性，以及存档方块表的补登记。

use crate::authority::block_table::BlockTable;
use mw_mod_husbandry::host::{
    BREAK_MS, PEN_FENCE_BLOCK, PEN_FENCE_ITEM, TROUGH_BLOCK, TROUGH_ITEM,
};
use mw_mod_terrain::BreakSpec;

/// 清单里的畜牧包标识，对应 `mw_pack_host::HUSBANDRY_MANIFEST`。
pub(in crate::authority) const HUSBANDRY_PACK: &str = mw_pack_host::HUSBANDRY_MANIFEST.id;

fn spec(name: &str, item: &str) -> BreakSpec {
    BreakSpec {
        name: name.to_owned(),
        hardness_ms: BREAK_MS,
        tool: None,
        min_tier: 0,
        drops: vec![(item.to_owned(), 1)],
        container: None,
    }
}

/// 与单机的拆除掉落一致：饲槽与围栏各掉自己一件。两者都按实心处理，才能被瞄准。
/// 饲槽里遗留的暂存产出不在规格里，随拆除丢弃（见模块说明）。
pub(in crate::authority) fn apply_specs(table: &mut BlockTable) {
    table.override_block(TROUGH_BLOCK, spec(TROUGH_BLOCK, TROUGH_ITEM), true);
    table.override_block(PEN_FENCE_BLOCK, spec(PEN_FENCE_BLOCK, PEN_FENCE_ITEM), true);
}

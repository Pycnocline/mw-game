//! 农耕方块在宿主规则表里的破坏规格与实心属性，以及存档方块表的补登记。

use crate::authority::block_table::BlockTable;
use mw_mod_farm::host::{
    sapling_blocks, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT,
};
use mw_mod_terrain::BreakSpec;

/// 清单里的农耕包标识，对应 `mw_mod_farm::MANIFEST`。
pub(in crate::authority) const FARM_PACK: &str = mw_mod_farm::MANIFEST.id;

fn spec(name: &str, hardness_ms: u32, drops: &[(&str, u32)]) -> BreakSpec {
    BreakSpec {
        name: name.to_owned(),
        hardness_ms,
        tool: None,
        min_tier: 0,
        drops: drops.iter().map(|&(k, n)| (k.to_owned(), n)).collect(),
        container: None,
    }
}

/// 与单机的拆除掉落一致：耕地掉泥土，成熟（阶段 4）作物掉小麦 2 与种子 2，其余掉种子 1。
/// 作物与耕地都按实心处理：基础规则只允许对实心方块瞄准，否则作物既拆不掉也收不了。
pub(in crate::authority) fn apply_specs(table: &mut BlockTable) {
    table.override_block(
        FARMLAND_BLOCK,
        spec(FARMLAND_BLOCK, 600, &[("dirt", 1)]),
        true,
    );
    for (i, name) in CROP_STAGE_BLOCKS.iter().enumerate() {
        let drops: &[(&str, u32)] = if i == 3 {
            &[(PRODUCE_WHEAT, 2), (SEED_WHEAT, 2)]
        } else {
            &[(SEED_WHEAT, 1)]
        };
        table.override_block(name, spec(name, 0, drops), true);
    }
    for name in sapling_blocks() {
        let item = name.strip_prefix("base:").unwrap_or(name);
        table.override_block(name, spec(name, 0, &[(item, 1)]), true);
    }
}

//! 农耕方块在宿主规则表里的破坏规格与实心属性，以及存档方块表的补登记。

use crate::authority::block_table::BlockTable;
use mw_mod_farm::host::{
    sapling_blocks, BERRIES_PER_PICK, BERRY_BUSH, BERRY_BUSH_PICKED, CROP_STICK, CROP_STICK_BLOCK,
    FARMLAND_BLOCK, FIELD_CROPS,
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

/// 与单机的拆除掉落一致：耕地掉泥土，成熟（阶段 4）作物掉收获物 2 与种子 2，其余掉种子 1。
/// 作物与耕地都按实心处理：基础规则只允许对实心方块瞄准，否则作物既拆不掉也收不了。
pub(in crate::authority) fn apply_specs(table: &mut BlockTable) {
    table.override_block(
        FARMLAND_BLOCK,
        spec(FARMLAND_BLOCK, 600, &[("dirt", 1)]),
        true,
    );
    table.override_block(
        CROP_STICK_BLOCK,
        spec(CROP_STICK_BLOCK, 0, &[(CROP_STICK, 1)]),
        true,
    );
    // 挖起浆果丛即移栽：得一粒种子，结着果的另掉浆果。
    let bush: [(&str, &[(&str, u32)]); 2] = [
        (
            BERRY_BUSH,
            &[("berry", BERRIES_PER_PICK), ("seed_berry", 1)],
        ),
        (BERRY_BUSH_PICKED, &[("seed_berry", 1)]),
    ];
    for (name, drops) in bush {
        table.override_block(name, spec(name, 0, drops), true);
    }
    for crop in &FIELD_CROPS {
        for (i, name) in crop.blocks.iter().enumerate() {
            let drops: &[(&str, u32)] = if i == 3 {
                &[(crop.produce, 2), (crop.seed, 2)]
            } else {
                &[(crop.seed, 1)]
            };
            table.override_block(name, spec(name, 0, drops), true);
        }
    }
    for name in sapling_blocks() {
        let item = name.strip_prefix("base:").unwrap_or(name);
        table.override_block(name, spec(name, 0, &[(item, 1)]), true);
    }
}

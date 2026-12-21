//! 世界后期地形阶段的方块名单与编号查询。

use mw_world::{BlockRegistry, Registry};
use mw_worldgen::LateBlocks;

/// 世界后期地形阶段用到的方块（地貌带、地形生成分片），排在旧的额外方块之后追加，已有编号不变。
pub(crate) const LATE: &[&str] = &[
    "hardpan",
    "mud",
    "crag_rock",
    "stone_banded",
    "flora_cattail",
    "flora_kelp",
    "flora_leaf_pile",
    "flora_water_lily",
    "flora_water_weed",
    "stalagmite",
    "stalactite",
    "cave_moss",
    "glow_mushroom",
    "cave_crystal",
    "landmark_boulder",
    "landmark_spire",
    "landmark_arch",
];

/// 按名称查出后期地形阶段的方块编号。
pub(crate) fn late_blocks(blocks: &Registry) -> Result<LateBlocks, String> {
    let id = |name: &str| {
        blocks
            .lookup(&format!("base:{name}"))
            .ok_or_else(|| format!("区域缺失方块 {name}"))
    };
    Ok(LateBlocks {
        mud: id("mud")?,
        hardpan: id("hardpan")?,
        crag: id("crag_rock")?,
        banded: id("stone_banded")?,
        cattail: id("flora_cattail")?,
        kelp: id("flora_kelp")?,
        leaf_pile: id("flora_leaf_pile")?,
        water_lily: id("flora_water_lily")?,
        water_weed: id("flora_water_weed")?,
        stalagmite: id("stalagmite")?,
        stalactite: id("stalactite")?,
        cave_moss: id("cave_moss")?,
        glow_mushroom: id("glow_mushroom")?,
        cave_crystal: id("cave_crystal")?,
        boulder: id("landmark_boulder")?,
        spire: id("landmark_spire")?,
        arch: id("landmark_arch")?,
    })
}

//! 铭刻附魔的三台功能设施与典籍书架方块定义。规则见 `mw-enchant`。

use mw_world::{BlockDef, BlockId, Registry, TextureLayout};

/// 铭刻台。
pub const INSCRIPTION_TABLE: &str = "base:inscription_table";
/// 重铸融合台。
pub const FUSION_FORGE: &str = "base:fusion_forge";
/// 祛魔解刻台。
pub const DISENCHANT_BASIN: &str = "base:disenchant_basin";
/// 典籍书架（典籍谱系基础触媒方块）。
pub const ARCHIVE_SHELF: &str = "base:archive_shelf";

/// 登记铭刻附魔相关的四个基础方块，返回它们的编号。
pub fn register_enchant_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    [
        (INSCRIPTION_TABLE, true, 900),
        (FUSION_FORGE, true, 1200),
        (DISENCHANT_BASIN, true, 900),
        (ARCHIVE_SHELF, false, 700),
    ]
    .into_iter()
    .map(|(name, usable, break_ms)| {
        let layout = if usable {
            TextureLayout::Capped
        } else {
            TextureLayout::Cube
        };
        let textures = slots.solid(name, layout)?.textures;
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.usable = usable;
        def.break_ms = break_ms;
        reg.register(def)
    })
    .collect()
}

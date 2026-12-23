//! 终局包的内容声明：分片里的物品与占位方块，接在全部旧方块与物品之后。

use crate::registry::{BlockStage, PackContent};
use mw_content::copperworks_items::append_copperworks;
use mw_content::endgame_recipes::append_endgame_recipes;
use mw_content::press_line_items::append_press_line;
use mw_content::rig_stage_items::append_rig_stages;
use mw_content::shard_extra::{append_extra_items, register_extra_blocks};
use mw_content::shard_items::ENDGAME_GROUPS;
use mw_content::steelworks_items::append_steelworks;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::Registry;

/// 终局包。
pub(crate) struct Endgame;

impl PackContent for Endgame {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Tail => register_extra_blocks(registry, ENDGAME_GROUPS).map(drop),
            _ => Ok(()),
        }
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        append_extra_items(catalog, known, ENDGAME_GROUPS)?;
        // 终局机器配方引用上面刚追加的物品。
        append_endgame_recipes(catalog)?;
        append_press_line(catalog)?;
        append_steelworks(catalog)?;
        append_copperworks(catalog)?;
        append_rig_stages(catalog)
    }
}

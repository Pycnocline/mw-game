//! 魔法包的内容声明：分片里的物品与占位方块，接在全部旧方块与物品之后。

use crate::registry::{BlockStage, PackContent};
use mw_content::shard_extra::{append_extra_items, register_extra_blocks};
use mw_content::shard_items::MAGIC_GROUPS;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::Registry;

/// 魔法包。
pub(crate) struct Magic;

impl PackContent for Magic {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Tail => register_extra_blocks(registry, MAGIC_GROUPS).map(drop),
            _ => Ok(()),
        }
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        append_extra_items(catalog, known, MAGIC_GROUPS)?;
        // 生存配方（原料按时代归位，待平衡）；物品已由分片登记。
        catalog.append(
            r#"{"items":[]}"#,
            include_str!("../data/magic_recipes.json"),
        )
    }
}

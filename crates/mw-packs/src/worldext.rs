//! 世界扩展包的内容声明：会进世界生成的后期方块（地形、地貌带、勘测露头、深层遗迹）与同名放置物品，
//! 接在全部旧方块与物品之后，旧编号不变。

use crate::registry::{BlockStage, PackContent};
use mw_content::shard_extra::{append_extra_items, register_extra_blocks};
use mw_content::shard_items::WORLDEXT_GROUPS;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::Registry;

/// 世界扩展包。
pub(crate) struct Worldext;

impl PackContent for Worldext {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Tail => register_extra_blocks(registry, WORLDEXT_GROUPS).map(drop),
            _ => Ok(()),
        }
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        append_extra_items(catalog, known, WORLDEXT_GROUPS).map(drop)
    }
}

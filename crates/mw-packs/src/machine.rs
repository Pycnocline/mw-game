//! 机器包的内容声明：机器方块与物品，以及全部旧方块之后的分片物品与电力机器壳。

use crate::registry::{BlockStage, PackContent};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::Registry;

/// 机器包。
pub(crate) struct Machine;

impl PackContent for Machine {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Foundation => mw_machine::register_machine_blocks(registry).map(drop),
            BlockStage::Tail => {
                mw_content::shard_blocks::register_shell_blocks(registry)?;
                mw_content::shard_blocks::register_glow_twins(registry).map(drop)
            }
            _ => Ok(()),
        }
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        mw_content::append_region_items(catalog)?;
        mw_machine::append_items(catalog)
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        mw_content::shard_items::append_shard_items(
            catalog,
            known,
            mw_content::shard_items::INDUSTRY_GROUPS,
        )
        .map(drop)
    }
}

/// 有立体造型的机器方块和整机的占位方块（服务端据此有挖掘与放置规则）。
pub fn register_machine_bodies(registry: &mut Registry) -> Result<(), String> {
    mw_machine::machine_bodies::register_hulls(registry)
}

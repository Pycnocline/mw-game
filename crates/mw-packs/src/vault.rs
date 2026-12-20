//! 库网包的内容声明：方块与物品来自 `mw-vault`。

use crate::registry::{BlockStage, PackContent};
use mw_items::{Catalog, DataError};
use mw_world::Registry;

/// 库网包。
pub(crate) struct Vault;

impl PackContent for Vault {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Foundation => mw_vault::register_vault_blocks(registry).map(drop),
            _ => Ok(()),
        }
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        mw_vault::append_items(catalog)
    }
}

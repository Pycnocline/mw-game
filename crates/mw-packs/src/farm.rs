//! 农耕包的内容声明：全部来自 `mw-mod-farm::host`，单机与服务端同一份。

use crate::registry::PackContent;
use mw_items::{Catalog, DataError};
use mw_mod_farm::host;
use mw_world::Registry;

/// 农耕包。
pub(crate) struct Farm;

impl PackContent for Farm {
    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        host::register_blocks(registry)
    }

    fn ensure_blocks(&self, registry: &mut Registry) -> Result<usize, String> {
        host::ensure_blocks(registry)
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(host::FARM_ITEMS_JSON, host::FARM_RECIPES_JSON)
    }
}

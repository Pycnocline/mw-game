//! 畜牧包的内容声明：全部来自 `mw-mod-husbandry::host`，单机与服务端同一份。

use crate::registry::{ActorKind, PackContent};
use mw_items::{Catalog, DataError};
use mw_mod_husbandry::host;
use mw_world::Registry;

/// 畜牧包。
pub(crate) struct Husbandry;

impl PackContent for Husbandry {
    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        host::register_blocks(registry)
    }

    fn ensure_blocks(&self, registry: &mut Registry) -> Result<usize, String> {
        host::ensure_blocks(registry)
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(host::ITEMS_JSON, host::RECIPES_JSON)?;
        if !catalog.has_item(host::FLEECE_ITEM) {
            catalog.append(host::FLEECE_ITEM_JSON, r#"{"recipes":[]}"#)?;
        }
        if catalog.has_item(host::FLEECE_ITEM) && catalog.has_item("fiber") {
            catalog.append(r#"{"items":[]}"#, host::FLEECE_RECIPES_JSON)?;
        }
        Ok(())
    }

    fn actor_kinds(&self) -> Vec<ActorKind> {
        host::actor_specs()
            .into_iter()
            .map(|(kind, spec)| ActorKind { kind, spec })
            .collect()
    }
}

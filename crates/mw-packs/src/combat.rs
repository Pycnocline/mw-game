//! 战斗包的内容声明：全部来自 `mw-mod-combat::host`，单机与服务端同一份。战斗包不带方块。

use crate::registry::{ActorKind, PackContent};
use mw_items::{Catalog, DataError};
use mw_mod_combat::host;

/// 战斗包。
pub(crate) struct Combat;

impl PackContent for Combat {
    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(host::COMBAT_ITEMS_JSON, host::COMBAT_RECIPES_JSON)
    }

    fn actor_kinds(&self) -> Vec<ActorKind> {
        host::ACTOR_KINDS
            .iter()
            .map(|&kind| ActorKind {
                kind,
                spec: if kind == mw_mod_combat::later::HOUND_KIND {
                    host::HOUND_SPEC
                } else {
                    host::MOB_SPEC
                },
            })
            .collect()
    }
}

//! 农耕包的内容声明：全部来自 `mw-mod-farm::host`，单机与服务端同一份。

use crate::registry::{PackContent, PackPhysics};
use mw_items::{Catalog, DataError};
use mw_mod_farm::host;
use mw_physics::{MaterialDef, MaterialId};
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

    fn physics(&self) -> PackPhysics {
        // 只给实心耕地绑定地面材质；作物是非实心方块，不登记支撑材质以免产生假支撑。
        let farmland_id = MaterialId("base:farmland".to_owned());
        PackPhysics {
            materials: vec![(
                farmland_id.clone(),
                MaterialDef {
                    static_friction: 0.95,
                    kinetic_friction: 0.85,
                    restitution: 0.0,
                },
            )],
            block_materials: vec![(host::FARMLAND_BLOCK.to_owned(), farmland_id)],
            pair_overrides: Vec::new(),
        }
    }
}

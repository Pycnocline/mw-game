//! 物流包的内容声明：接在机器壳之后的物流方块。

use crate::registry::{BlockStage, PackContent};
use mw_world::Registry;

/// 物流包。
pub(crate) struct Logistics;

impl PackContent for Logistics {
    fn ensure_blocks(&self, registry: &mut Registry) -> Result<usize, String> {
        register_frequency_chest(registry)
    }

    fn finish_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        register_frequency_chest(registry).map(drop)
    }

    fn finish_items(&self, catalog: &mut mw_items::Catalog) -> Result<(), mw_items::DataError> {
        catalog.append(
            r#"{"items":[{"key":"freq_chest","name":"同频箱","category":"device","color":3238053}]}"#,
            r#"{"recipes":[]}"#,
        )
    }

    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Tail => {
                mw_content::logistics_blocks::register_logistics_blocks(registry).map(drop)
            }
            _ => Ok(()),
        }
    }
}

/// 抽屉柜方块（服务端据此有挖掘与放置规则）。
pub fn register_drawer_blocks(registry: &mut Registry) -> Result<usize, String> {
    mw_content::logistics_blocks::register_where(registry, |key| key.starts_with("drawer_"))
        .map(|ids| ids.len())
}

/// 补在已有全部方块之后，不挪动魔法、终局及状态方块编号。旧存档同样按名追加。
pub fn register_frequency_chest(registry: &mut Registry) -> Result<usize, String> {
    use mw_world::{BlockRegistry, TextureLayout};
    if registry.lookup("base:freq_chest").is_some() {
        return Ok(0);
    }
    let mut def = registry
        .texture_slots()
        .solid("base:freq_chest", TextureLayout::Faced)?;
    def.usable = true;
    registry.register(def)?;
    Ok(1)
}

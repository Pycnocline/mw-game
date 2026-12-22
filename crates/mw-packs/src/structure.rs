//! 结构包的内容声明：窑炉结构方块，在底座门、床之后登记。

use crate::registry::{BlockStage, PackContent};
use mw_world::{Registry, TextureLayout};

/// 结构包。
pub(crate) struct Structure;

impl PackContent for Structure {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        if stage == BlockStage::Structures {
            // 各占自己的贴图槽，否则三种方块都显示成同一张贴图。
            let mut slots = registry.texture_slots();
            for name in mw_mod_structure::KILN_BLOCKS {
                registry.register(slots.solid(name, TextureLayout::Faced)?)?;
            }
        }
        Ok(())
    }
}

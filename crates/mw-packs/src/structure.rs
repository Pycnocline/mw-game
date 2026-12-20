//! 结构包的内容声明：窑炉结构方块，在底座门、床之后登记。

use crate::registry::{BlockStage, PackContent};
use mw_world::Registry;

/// 结构包。
pub(crate) struct Structure;

impl PackContent for Structure {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        if stage == BlockStage::Structures {
            for name in mw_mod_structure::KILN_BLOCKS {
                registry.register(mw_world::BlockDef::solid(name, 0))?;
            }
        }
        Ok(())
    }
}

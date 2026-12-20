//! 物流包的内容声明：接在机器壳之后的物流方块。

use crate::registry::{BlockStage, PackContent};
use mw_world::Registry;

/// 物流包。
pub(crate) struct Logistics;

impl PackContent for Logistics {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Tail => {
                mw_content::logistics_blocks::register_logistics_blocks(registry).map(drop)
            }
            _ => Ok(()),
        }
    }
}

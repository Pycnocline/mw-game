//! 开库网时抄一份方块定义，查询供料终端时认方块名用。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};

pub(super) struct Defs(Vec<BlockDef>);

impl Defs {
    pub(super) fn copy(registry: &Registry) -> Self {
        let defs = (0..registry.len()).map_while(|i| registry.def(BlockId(i as u32)).cloned());
        Self(defs.collect())
    }
}

impl BlockRegistry for Defs {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.0.get(id.0 as usize)
    }

    fn lookup(&self, name: &str) -> Option<BlockId> {
        let at = self.0.iter().position(|d| d.name == name)?;
        Some(BlockId(at as u32))
    }

    fn len(&self) -> usize {
        self.0.len()
    }
}

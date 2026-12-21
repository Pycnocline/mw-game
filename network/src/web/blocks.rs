//! 把权威世界已加载的区块包成地图用的只读方块来源。

use mw_map_world::BlockSource;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 按存档方块编号排列的定义表，只用来判断实心、液体和颜色名。
pub struct NamedRegistry {
    defs: Vec<BlockDef>,
}

impl NamedRegistry {
    /// `names` 是存档方块表（下标即编号）。参考注册表里没有的名称按实心处理。
    pub fn new(names: &[String], reference: Option<&dyn BlockRegistry>) -> Self {
        let defs = names
            .iter()
            .map(|n| {
                reference
                    .and_then(|r| r.lookup(n).and_then(|id| r.def(id)))
                    .cloned()
                    .map(|mut d| {
                        d.name = n.clone();
                        d
                    })
                    .unwrap_or_else(|| BlockDef::solid(n, 0))
            })
            .collect();
        Self { defs }
    }
}

impl BlockRegistry for NamedRegistry {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(id.0 as usize)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.defs
            .iter()
            .position(|d| d.name == name)
            .map(|i| BlockId(i as u32))
    }
    fn len(&self) -> usize {
        self.defs.len()
    }
}

/// 已加载区块上的方块读取；没加载的区块返回 `None`，不会触发生成。
pub struct Loaded<'a> {
    /// 权威地形快照里的区块。
    pub chunks: &'a BTreeMap<ChunkPos, Chunk>,
    /// 方块定义。
    pub registry: &'a NamedRegistry,
}

impl BlockSource for Loaded<'_> {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        let chunk = self.chunks.get(&ChunkPos::new(
            p.x.div_euclid(CHUNK_SIZE),
            p.y.div_euclid(CHUNK_SIZE),
            p.z.div_euclid(CHUNK_SIZE),
        ))?;
        Some(chunk.get(LocalPos::new(
            p.x.rem_euclid(CHUNK_SIZE) as u8,
            p.y.rem_euclid(CHUNK_SIZE) as u8,
            p.z.rem_euclid(CHUNK_SIZE) as u8,
        )))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.registry
    }
}

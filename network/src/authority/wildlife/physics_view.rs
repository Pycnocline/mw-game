//! 物理读到的世界：按存档方块编号对齐参考注册表的定义，格子取自地形快照。

use crate::authority::block_table::reference;
use crate::authority::terrain::TerrainSnapshot;
use anyhow::Result;
use mw_mod_physics::{PhysicsRead, Pos};
use mw_world::fluid_def::FluidKindDef;
use mw_world::{BlockDef, BlockId, BlockRegistry, ChunkPos, LocalPos, Registry, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 存档方块表上的方块规则。
///
/// 存档只记名称与编号，下落、流体与需支撑等属性按名称取自参考注册表；
/// 参考表里没有的名称（其他玩法包的方块）按实心处理。流体换算出的方块编号
/// 再按名称换回存档编号，存档里没有对应方块的液位视为不可流入。
pub(in crate::authority) struct PhysicsBlocks {
    reference: &'static Registry,
    defs: Vec<BlockDef>,
    ids: BTreeMap<String, BlockId>,
    /// 参考编号到存档编号。
    back: BTreeMap<BlockId, BlockId>,
}

impl PhysicsBlocks {
    pub(in crate::authority) fn build(names: &[String]) -> Result<Self> {
        Self::build_with(names, None)
    }

    /// 同上，参考表里没有的名称改从 `packs` 查，载具上的机器要知道自己的真实定义。
    pub(in crate::authority) fn build_with(
        names: &[String],
        packs: Option<&Registry>,
    ) -> Result<Self> {
        let reference = reference()?;
        let other = |name: &str| packs?.def(packs?.lookup(name)?).cloned();
        let mut out = Self {
            reference,
            defs: Vec::with_capacity(names.len()),
            ids: BTreeMap::new(),
            back: BTreeMap::new(),
        };
        for (i, name) in names.iter().enumerate() {
            let id = BlockId(i as u32);
            out.ids.entry(name.clone()).or_insert(id);
            let known = reference.lookup(name);
            if let Some(r) = known {
                out.back.entry(r).or_insert(id);
            }
            out.defs.push(
                known
                    .and_then(|r| reference.def(r).cloned())
                    .or_else(|| other(name))
                    .unwrap_or_else(|| BlockDef::solid(name, 1)),
            );
        }
        Ok(out)
    }
}

impl BlockRegistry for PhysicsBlocks {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(id.0 as usize)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.ids.get(name).copied()
    }
    fn len(&self) -> usize {
        self.defs.len()
    }
    fn fluid_kind(&self, kind: u8) -> Option<&FluidKindDef> {
        self.reference.fluid_kind(kind)
    }
    fn fluid_block(&self, kind: u8, level: u8) -> Option<BlockId> {
        self.back
            .get(&self.reference.fluid_block(kind, level)?)
            .copied()
    }
}

/// 一次推进用的只读世界：地形快照加方块规则。
pub(super) struct Cells<'a> {
    pub(super) terrain: &'a TerrainSnapshot,
    pub(super) blocks: &'a PhysicsBlocks,
}

impl mw_world::BlockAccess for Cells<'_> {
    fn block(&self, p: mw_world::BlockPos) -> Option<BlockId> {
        PhysicsRead::block(self, [p.x, p.y, p.z])
    }
}

impl PhysicsRead for Cells<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        let chunk = self.terrain.chunks.get(&ChunkPos::new(
            pos[0].div_euclid(CHUNK_SIZE),
            pos[1].div_euclid(CHUNK_SIZE),
            pos[2].div_euclid(CHUNK_SIZE),
        ))?;
        Some(chunk.get(LocalPos::new(
            pos[0].rem_euclid(CHUNK_SIZE) as u8,
            pos[1].rem_euclid(CHUNK_SIZE) as u8,
            pos[2].rem_euclid(CHUNK_SIZE) as u8,
        )))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.blocks
    }
    fn chunk_blocks(&self, [x, y, z]: Pos) -> Option<Vec<BlockId>> {
        let chunk = self.terrain.chunks.get(&ChunkPos::new(x, y, z))?;
        Some(chunk.present().collect())
    }
    fn each_block(&self, [x, y, z]: Pos, f: &mut dyn FnMut(usize, BlockId)) {
        let chunk = self.terrain.chunks.get(&ChunkPos::new(x, y, z));
        for (at, block) in chunk.into_iter().flat_map(|c| c.iter()) {
            f(at.index(), block);
        }
    }
}

//! 单次操作用的地形只读视图：只拷贝目标附近的几个区块。

use super::block_table::BlockTable;
use super::terrain::TerrainSnapshot;
use mw_mod_terrain::{BlockPos, BreakSpec, TerrainRead};
use mw_space_store::Space;
use mw_world::state::Aabb;
use mw_world::{BlockId, Body, Chunk, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 目标附近区块的副本，区块修订取自宿主的每区块计数。
pub(super) struct LocalTerrain {
    table: Arc<BlockTable>,
    chunks: BTreeMap<ChunkPos, Chunk>,
    revs: BTreeMap<[i32; 3], u64>,
    /// 在大环或载具上，玩法包的方块也归基础规则挖放。
    apart: bool,
    /// 这次放置改接到哪一格、放哪个方块。
    pub(super) joined: Option<(BlockPos, BlockId)>,
}

impl LocalTerrain {
    /// 不读地形的动作只借用方块表。
    pub(super) fn empty(table: &Arc<BlockTable>) -> Self {
        Self {
            table: table.clone(),
            chunks: BTreeMap::new(),
            revs: BTreeMap::new(),
            apart: false,
            joined: None,
        }
    }

    /// 附着空间里 `lo..=hi`（含）覆盖的区块，坐标是空间自己的。没有方块的地方是空气，修订都是 0。
    pub(super) fn of_space(
        space: &Space,
        table: &Arc<BlockTable>,
        lo: [i32; 3],
        hi: [i32; 3],
    ) -> Self {
        let mut out = Self::empty(table);
        out.apart = true;
        let [xs, ys, zs] = [0, 1, 2].map(|i| lo[i]..=hi[i]);
        for x in xs {
            for y in ys.clone() {
                for z in zs.clone() {
                    let at = mw_world::BlockPos::new(x, y, z);
                    let pos = at.chunk();
                    out.revs.insert([pos.x, pos.y, pos.z], 0);
                    let chunk = out.chunks.entry(pos).or_default();
                    chunk.set(at.local(), space.get(at));
                }
            }
        }
        out
    }

    /// 拷贝覆盖 `lo..=hi`（含）方块坐标范围的已加载区块。范围由调用方限定在触达距离附近。
    pub(super) fn gather(
        snapshot: &TerrainSnapshot,
        table: &Arc<BlockTable>,
        revs: &BTreeMap<[i32; 3], u64>,
        lo: [i32; 3],
        hi: [i32; 3],
    ) -> Self {
        let (lo, hi) = (
            lo.map(|v| v.div_euclid(CHUNK_SIZE)),
            hi.map(|v| v.div_euclid(CHUNK_SIZE)),
        );
        let mut out = Self::empty(table);
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let pos = ChunkPos::new(x, y, z);
                    if let Some(chunk) = snapshot.chunks.get(&pos) {
                        out.chunks.insert(pos, chunk.clone());
                        out.revs
                            .insert([x, y, z], revs.get(&[x, y, z]).copied().unwrap_or(0));
                    }
                }
            }
        }
        out
    }
}

/// 借给整机外形查主格用。
struct Blocks<'a>(&'a LocalTerrain);

impl mw_world::BlockAccess for Blocks<'_> {
    fn block(&self, pos: mw_world::BlockPos) -> Option<BlockId> {
        self.0.block([pos.x, pos.y, pos.z])
    }
}

impl TerrainRead for LocalTerrain {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let chunk = self.chunks.get(&ChunkPos::new(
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

    fn chunk_rev(&self, chunk: [i32; 3]) -> Option<u64> {
        self.revs.get(&chunk).copied()
    }

    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        if self.apart {
            self.table.ring_spec(block)
        } else {
            self.table.spec(block)
        }
    }

    fn solid(&self, pos: BlockPos) -> bool {
        self.block(pos).is_some_and(|b| self.table.is_solid(b))
    }

    fn selectable(&self, pos: BlockPos) -> bool {
        self.block(pos).is_some_and(|b| self.table.is_selectable(b))
    }

    fn replaceable(&self, pos: BlockPos) -> bool {
        self.block(pos)
            .is_some_and(|b| self.table.is_replaceable(b))
    }

    fn liquid(&self, pos: BlockPos) -> bool {
        self.block(pos).is_some_and(|b| self.table.is_liquid(b))
    }

    fn sight_boxes(&self, pos: BlockPos) -> Vec<Aabb> {
        let [x, y, z] = pos;
        self.table
            .sight_at(&Blocks(self), mw_world::BlockPos::new(x, y, z))
    }

    fn submerged_in(&self, block: BlockId) -> Option<BlockId> {
        self.table.submerged_in(block)
    }

    fn body(&self, block: BlockId) -> Option<Body> {
        self.table.body(block)
    }

    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.table.id(name)
    }

    fn stacked(&self, pos: BlockPos, face: u8, block: BlockId) -> Option<BlockId> {
        self.table.stacked(self.block(pos)?, face, block)
    }

    fn joined(&self, _: BlockPos, _: BlockId) -> Option<(BlockPos, BlockId)> {
        self.joined
    }

    fn placed_variant(&self, block: BlockId, face: u8, look: u8) -> Option<BlockId> {
        self.table.placed(block, face, look)
    }
}

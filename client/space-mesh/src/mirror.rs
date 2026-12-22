//! 四周多抄一圈的平地：让只认识普通世界的光照和网格算法看得见接缝对面。
use mw_ring::{RingShape, SKIN_LAYERS};
use mw_space_store::Change;
use mw_world::{
    BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, FloodLight, LightEngine, World, AIR,
    CHUNK_SIZE,
};
use std::collections::BTreeSet;

/// 表皮所在的那层区块，也是最低的一层。
const FLOOR: i32 = -1;

/// 平地的副本。横向比一圈多出每边一个区块，光最多传 15 格，一个区块就够。
pub(crate) struct Mirror {
    pub world: World,
    /// 一圈有多少个区块：沿环、绕截面。
    size: [i32; 2],
    /// 表皮以下全部填成它。挖穿表皮时看到的就是这一层。
    hull: BlockId,
}

impl Mirror {
    pub fn new(
        shape: &RingShape,
        cells: &[(BlockPos, BlockId)],
        hull: BlockId,
        registry: &dyn BlockRegistry,
    ) -> Self {
        let size = [shape.along(), shape.around()].map(|n| n as i32 / CHUNK_SIZE);
        let mut out = Self {
            world: World::new(),
            size,
            hull,
        };
        for x in -1..=size[0] {
            for z in -1..=size[1] {
                out.world
                    .insert_chunk(ChunkPos::new(x, FLOOR, z), out.floor());
                out.world
                    .insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        for &(at, id) in cells {
            out.set(at, id, registry);
        }
        out
    }

    /// 还没放方块的底层：表皮位置是空的，再往下是硬壳。
    fn floor(&self) -> Chunk {
        let mut chunk = Chunk::filled(self.hull);
        for depth in 1..=SKIN_LAYERS {
            for i in 0..CHUNK_SIZE * CHUNK_SIZE {
                let p = BlockPos::new(i % CHUNK_SIZE, -depth, i / CHUNK_SIZE);
                chunk.set(p.local(), AIR);
            }
        }
        chunk
    }

    /// 跟上空间里的变化。
    pub fn follow(&mut self, changes: &[Change], registry: &dyn BlockRegistry) {
        for change in changes {
            self.set(change.pos, change.new, registry);
        }
    }

    fn set(&mut self, at: BlockPos, id: BlockId, registry: &dyn BlockRegistry) {
        // 硬壳以内不归玩家管，就算存了方块也不画。
        if at.y < -SKIN_LAYERS {
            return;
        }
        let [along, around] = self.size.map(|n| n * CHUNK_SIZE);
        for u in [at.x - along, at.x, at.x + along] {
            for s in [at.z - around, at.z, at.z + around] {
                let copy = BlockPos::new(u, at.y, s);
                if !self.covers(copy.chunk()) {
                    continue;
                }
                if id != AIR {
                    self.open_above(copy);
                }
                self.world.set_block_with(copy, id, registry);
            }
        }
    }

    /// 方块四周和头顶都要有区块，光才算得对、面才取得到光。
    fn open_above(&mut self, at: BlockPos) {
        let (c, top) = (at.chunk(), at.offset([0, 1, 0]).chunk().y);
        for y in 1..=top {
            for i in 0..9 {
                let p = ChunkPos::new(c.x + i % 3 - 1, y, c.z + i / 3 - 1);
                if self.covers(p) && !self.world.is_loaded(p) {
                    self.world.insert_chunk(p, Chunk::filled(AIR));
                }
            }
        }
    }

    fn covers(&self, p: ChunkPos) -> bool {
        (-1..=self.size[0]).contains(&p.x) && (-1..=self.size[1]).contains(&p.z)
    }

    /// 一格方块变了以后，面或角的遮蔽可能跟着变的区块，最多八个。
    pub fn beside(&self, at: BlockPos) -> impl Iterator<Item = ChunkPos> {
        let [along, around] = self.size.map(|n| n * CHUNK_SIZE);
        (0..27).map(move |i| {
            let p = at.offset([i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1]);
            BlockPos::new(p.x.rem_euclid(along), p.y, p.z.rem_euclid(around)).chunk()
        })
    }

    /// 算好光照，取走要重建的区块。多抄的那一圈只当邻居用，不在其中。
    pub fn settle(&mut self, registry: &dyn BlockRegistry) -> BTreeSet<ChunkPos> {
        FloodLight.update(&mut self.world, registry);
        self.world.drain_events();
        self.world.take_modified();
        let dirty = self.world.take_dirty().into_iter();
        dirty
            .filter(|p| (0..self.size[0]).contains(&p.x) && (0..self.size[1]).contains(&p.z))
            .collect()
    }
}

//! 指挥视角的分层切开：高于切面的方块不进网格，露出屋里和地下。
//!
//! 只包一层网格器，世界数据、碰撞和模拟都不变。切面以上当作空气、给满天光，
//! 切出来的顶面才看得清。改切面后要让已载入的区块重建网格。

use crate::game::VoxelGame;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkMesh, ChunkMesher, ChunkPos, Light,
    LightRows, MeshDetail, AIR, CHUNK_SIZE,
};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

type Mesher = Arc<dyn ChunkMesher + Send + Sync>;

/// 没有切开。
const OFF: i32 = i32::MAX;

/// 一个维度当前的切面高度，网格线程和游戏共用。
#[derive(Clone)]
pub(crate) struct Cut(Arc<AtomicI32>);

impl Default for Cut {
    fn default() -> Self {
        Self(Arc::new(AtomicI32::new(OFF)))
    }
}

impl Cut {
    fn level(&self) -> Option<i32> {
        Some(self.0.load(Ordering::Relaxed)).filter(|&y| y != OFF)
    }

    /// 在 `inner` 外面包上切开。
    pub(crate) fn wrap(&self, inner: Mesher) -> Mesher {
        Arc::new(Cutaway {
            inner,
            cut: self.clone(),
        })
    }
}

struct Cutaway {
    inner: Mesher,
    cut: Cut,
}

/// 切掉上半部分的世界。
struct Below<'a> {
    world: &'a dyn BlockAccess,
    /// 还看得见的最高一层。
    top: i32,
}

impl Below<'_> {
    fn whole(&self, chunk: ChunkPos) -> bool {
        (chunk.y + 1) * CHUNK_SIZE - 1 <= self.top
    }
}

impl BlockAccess for Below<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let id = self.world.block(pos)?;
        Some(if pos.y > self.top { AIR } else { id })
    }

    fn light(&self, pos: BlockPos) -> Light {
        if pos.y > self.top {
            Light { sky: 15, block: 0 }
        } else {
            self.world.light(pos)
        }
    }

    fn cut_faces(&self, pos: BlockPos) -> u8 {
        self.world.cut_faces(pos)
    }

    // 只有整块都在切面以下时才走整块拷贝的快路径，否则逐格问。
    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.world.chunk_ref(pos).filter(|_| self.whole(pos))
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.world.light_ref(pos).filter(|_| self.whole(pos))
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        pos.y * CHUNK_SIZE > self.top || self.world.is_uniform_air(pos)
    }
}

impl ChunkMesher for Cutaway {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        match self.cut.level() {
            // 上面一层区块也在切面下时，这块的网格和不切时一样。
            Some(top) if (chunk.y + 2) * CHUNK_SIZE - 1 > top => {
                let below = Below { world, top };
                self.inner.mesh_detail(&below, registry, chunk, detail)
            }
            _ => self.inner.mesh_detail(world, registry, chunk, detail),
        }
    }

    fn decorate(&self, chunk: ChunkPos, mesh: &mut ChunkMesh) {
        self.inner.decorate(chunk, mesh);
    }
}

impl VoxelGame {
    /// 切面高度：这一层及以下看得见。没切开时为 `None`。
    pub fn cutaway(&self) -> Option<i32> {
        self.dim.cut.level()
    }

    /// 切开到某一层，`None` 恢复原样。
    pub fn set_cutaway(&mut self, top: Option<i32>) {
        let old = self.dim.cut.0.load(Ordering::Relaxed);
        let new = top.unwrap_or(OFF);
        if old == new {
            return;
        }
        self.dim.cut.0.store(new, Ordering::Relaxed);
        // 只有较低那个切面以上的区块画面会变。
        self.dim.streamer.redraw_from(old.min(new));
    }
}

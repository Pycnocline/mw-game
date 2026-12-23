//! 世界数据的共享视图：后台任务拿到的是区块的 `Arc` 句柄，不复制数据。
//!
//! 主线程只收集指针，真正的快照世界在工作线程里拼。主线程之后改某个区块时，
//! 写时复制保证快照里的那份不变。

use std::sync::Arc;

use crate::chunk::Chunk;
use crate::coords::ChunkPos;
use crate::light_rows::LightRows;
use crate::world::World;

/// 一个区块的共享句柄：方块、光照和光照修订号。
#[derive(Clone)]
pub struct SharedChunk {
    /// 区块坐标。
    pub pos: ChunkPos,
    /// 方块内容的共享句柄。
    pub chunk: Arc<Chunk>,
    /// 光照的共享句柄；没有光照时为 `None`。
    pub light: Option<Arc<LightRows>>,
    /// 取得时的光照修订号。
    pub light_revision: u64,
    /// 区块参与上次光照计算时的方块内容，供增量光照比对编辑。
    pub lit: Option<Arc<Chunk>>,
    /// 区块里的连接断面。
    pub cuts: Option<crate::links::ChunkCuts>,
}

impl World {
    /// 已加载的全部区块，只多持有一份引用，不抄方块。之后的改动不影响拿到手的。
    pub fn shared_chunks(&self) -> impl Iterator<Item = (ChunkPos, Arc<Chunk>)> + '_ {
        self.chunks.iter().map(|(pos, c)| (*pos, c.clone()))
    }

    /// 以 `center` 为中心、每轴 `reach` 个区块范围内已加载区块的共享句柄。只复制指针。
    pub fn share_around(&self, center: ChunkPos, reach: i32) -> Vec<SharedChunk> {
        let mut out = Vec::new();
        for dy in -reach..=reach {
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    let pos = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                    if let Some(chunk) = self.chunks.get(&pos) {
                        out.push(SharedChunk {
                            pos,
                            chunk: Arc::clone(chunk),
                            light: self.light.get(&pos).cloned(),
                            light_revision: self.light_revision(pos),
                            lit: self.lit.get(&pos).cloned(),
                            cuts: self.cuts.get(&pos).cloned(),
                        });
                    }
                }
            }
        }
        out
    }

    /// 用共享句柄拼一个只读的小世界（不产生事件，也不标脏），供后台任务计算。
    pub fn from_shared(parts: Vec<SharedChunk>) -> World {
        let mut world = World::new();
        for part in parts {
            world.chunks.insert(part.pos, part.chunk);
            if let Some(light) = part.light {
                world.light.insert(part.pos, light);
            }
            if let Some(cuts) = part.cuts {
                world.cuts.insert(part.pos, cuts);
            }
            if let Some(lit) = part.lit {
                world.lit.insert(part.pos, lit);
            }
            world.light_rev.insert(part.pos, part.light_revision);
        }
        world
    }
}

//! 世界数据的共享视图：后台任务拿到的是区块的 `Arc` 句柄，不复制数据。
//!
//! 主线程只收集指针，真正的快照世界在工作线程里拼。主线程之后改某个区块时，
//! 写时复制保证快照里的那份不变。

use std::sync::Arc;

use crate::chunk::Chunk;
use crate::coords::{ChunkPos, CHUNK_VOLUME};
use crate::world::World;

/// 一个区块的共享句柄：方块、光照和光照修订号。
#[derive(Clone)]
pub struct SharedChunk {
    pub pos: ChunkPos,
    pub chunk: Arc<Chunk>,
    pub light: Option<Arc<[u8; CHUNK_VOLUME]>>,
    pub light_revision: u64,
}

impl World {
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
            world.light_rev.insert(part.pos, part.light_revision);
        }
        world
    }
}

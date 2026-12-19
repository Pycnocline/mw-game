//! 网格采样用的 18³ 扁平邻域缓冲：覆盖当前区块 `0..16` 及其外扩 1 格边界 `-1..=16`。

use crate::block::{BlockId, AIR};
use crate::coords::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use crate::world::{BlockAccess, Light};

const BUF: usize = CHUNK_SIZE as usize + 2;
const BUF3: usize = BUF * BUF * BUF;

#[inline]
fn buf_idx(x: usize, y: usize, z: usize) -> usize {
    (y * BUF + z) * BUF + x
}

/// 缓存 `chunk` 周围 18³ 格的方块编号与打包光照（高 4 位天光，低 4 位方块光）。
pub(crate) struct NeighborBuf {
    origin: BlockPos,
    blocks: Box<[BlockId; BUF3]>,
    lights: Box<[u8; BUF3]>,
}

impl NeighborBuf {
    /// 从只读世界视图批量填充 18³ 邻域。对支持 `chunk_ref`/`light_ref`/`is_uniform_air`
    /// 的视图走快路径，否则逐格退回 `block()`/`light()` 以保持所有 `BlockAccess` 实现语义一致。
    pub(crate) fn collect(world: &dyn BlockAccess, chunk: ChunkPos) -> Self {
        let origin = chunk.origin();
        let mut blocks = Box::new([AIR; BUF3]);
        let mut lights = Box::new([0u8; BUF3]);

        for dy in -1..=1i32 {
            let y0 = (dy * CHUNK_SIZE).max(-1) - dy * CHUNK_SIZE;
            let y1 = ((dy + 1) * CHUNK_SIZE).min(CHUNK_SIZE + 1) - dy * CHUNK_SIZE;
            for dz in -1..=1i32 {
                let z0 = (dz * CHUNK_SIZE).max(-1) - dz * CHUNK_SIZE;
                let z1 = ((dz + 1) * CHUNK_SIZE).min(CHUNK_SIZE + 1) - dz * CHUNK_SIZE;
                for dx in -1..=1i32 {
                    let x0 = (dx * CHUNK_SIZE).max(-1) - dx * CHUNK_SIZE;
                    let x1 = ((dx + 1) * CHUNK_SIZE).min(CHUNK_SIZE + 1) - dx * CHUNK_SIZE;
                    let cp = ChunkPos::new(chunk.x + dx, chunk.y + dy, chunk.z + dz);
                    let base_x = dx * CHUNK_SIZE + 1;
                    let base_y = dy * CHUNK_SIZE + 1;
                    let base_z = dz * CHUNK_SIZE + 1;

                    let uniform_air = world.is_uniform_air(cp);
                    let c_ref = if uniform_air {
                        None
                    } else {
                        world.chunk_ref(cp)
                    };
                    let l_ref = world.light_ref(cp);

                    if !uniform_air {
                        if let Some(c) = c_ref {
                            if let Some(id) = c.uniform() {
                                if id != AIR {
                                    for ly in y0..y1 {
                                        let by = (base_y + ly) as usize;
                                        for lz in z0..z1 {
                                            let bz = (base_z + lz) as usize;
                                            let start = buf_idx((base_x + x0) as usize, by, bz);
                                            let len = (x1 - x0) as usize;
                                            blocks[start..start + len].fill(id);
                                        }
                                    }
                                }
                            } else {
                                for ly in y0..y1 {
                                    let by = (base_y + ly) as usize;
                                    for lz in z0..z1 {
                                        let bz = (base_z + lz) as usize;
                                        for lx in x0..x1 {
                                            let bx = (base_x + lx) as usize;
                                            blocks[buf_idx(bx, by, bz)] =
                                                c.get(LocalPos::new(lx as u8, ly as u8, lz as u8));
                                        }
                                    }
                                }
                            }
                        } else {
                            let c_origin = cp.origin();
                            for ly in y0..y1 {
                                let by = (base_y + ly) as usize;
                                for lz in z0..z1 {
                                    let bz = (base_z + lz) as usize;
                                    for lx in x0..x1 {
                                        let bx = (base_x + lx) as usize;
                                        let p = c_origin.offset([lx, ly, lz]);
                                        blocks[buf_idx(bx, by, bz)] = world.block(p).unwrap_or(AIR);
                                    }
                                }
                            }
                        }
                    }

                    if let Some(l_arr) = l_ref {
                        for ly in y0..y1 {
                            let by = (base_y + ly) as usize;
                            for lz in z0..z1 {
                                let bz = (base_z + lz) as usize;
                                for lx in x0..x1 {
                                    let bx = (base_x + lx) as usize;
                                    lights[buf_idx(bx, by, bz)] =
                                        l_arr[LocalPos::new(lx as u8, ly as u8, lz as u8).index()];
                                }
                            }
                        }
                    } else {
                        let c_origin = cp.origin();
                        for ly in y0..y1 {
                            let by = (base_y + ly) as usize;
                            for lz in z0..z1 {
                                let bz = (base_z + lz) as usize;
                                for lx in x0..x1 {
                                    let bx = (base_x + lx) as usize;
                                    let l = world.light(c_origin.offset([lx, ly, lz]));
                                    lights[buf_idx(bx, by, bz)] = (l.sky << 4) | (l.block & 15);
                                }
                            }
                        }
                    }
                }
            }
        }

        NeighborBuf {
            origin,
            blocks,
            lights,
        }
    }

    #[inline]
    pub(crate) fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let x = pos.x - self.origin.x + 1;
        let y = pos.y - self.origin.y + 1;
        let z = pos.z - self.origin.z + 1;
        if (0..BUF as i32).contains(&x)
            && (0..BUF as i32).contains(&y)
            && (0..BUF as i32).contains(&z)
        {
            Some(self.blocks[buf_idx(x as usize, y as usize, z as usize)])
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn light(&self, pos: BlockPos) -> Option<Light> {
        let x = pos.x - self.origin.x + 1;
        let y = pos.y - self.origin.y + 1;
        let z = pos.z - self.origin.z + 1;
        if (0..BUF as i32).contains(&x)
            && (0..BUF as i32).contains(&y)
            && (0..BUF as i32).contains(&z)
        {
            let v = self.lights[buf_idx(x as usize, y as usize, z as usize)];
            Some(Light {
                sky: v >> 4,
                block: v & 15,
            })
        } else {
            None
        }
    }
}

//! 区块加载与卸载规划。规划是纯函数式的：只比较世界与玩家位置，不执行生成，
//! 所以生成可以放在任意线程，结果再用 [`World::insert_chunk`] 交回。

use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos};
use crate::world::World;

/// 区块内容的提供者，地形生成或存档读取实现它。
/// 同一坐标必须总是给出同样的结果，与调用顺序和线程无关。
pub trait ChunkSource {
    fn generate(&self, pos: ChunkPos) -> Chunk;
}

/// 一次规划的结果。两个列表都按离中心由近到远排序，同距离按坐标排序。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadPlan {
    pub load: Vec<ChunkPos>,
    pub unload: Vec<ChunkPos>,
}

/// 以玩家所在区块为中心的加载范围。水平与垂直半径分开，单位为区块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkLoader {
    pub radius_h: i32,
    pub radius_v: i32,
    /// 卸载滞后量，超出半径这么多才卸载，避免边界来回抖动。
    pub hysteresis: i32,
}

impl ChunkLoader {
    pub fn new(radius_h: i32, radius_v: i32) -> Self {
        Self {
            radius_h,
            radius_v,
            hysteresis: 1,
        }
    }

    fn within(c: ChunkPos, center: ChunkPos, rh: i32, rv: i32) -> bool {
        let dx = (c.x - center.x) as i64;
        let dz = (c.z - center.z) as i64;
        dx * dx + dz * dz <= (rh as i64 * rh as i64) && (c.y - center.y).abs() <= rv
    }

    /// 规划相对当前世界需要加载和卸载哪些区块。
    pub fn plan(&self, world: &World, center: BlockPos) -> LoadPlan {
        let cc = center.chunk();
        let (rh, rv) = (self.radius_h, self.radius_v);
        let mut load = Vec::new();
        for y in -rv..=rv {
            for z in -rh..=rh {
                for x in -rh..=rh {
                    let c = ChunkPos::new(cc.x + x, cc.y + y, cc.z + z);
                    if Self::within(c, cc, rh, rv) && !world.is_loaded(c) {
                        load.push(c);
                    }
                }
            }
        }
        let mut unload: Vec<ChunkPos> = world
            .loaded()
            .filter(|&c| !Self::within(c, cc, rh + self.hysteresis, rv + self.hysteresis))
            .collect();
        let key = |c: &ChunkPos| (c.dist_sq(cc), *c);
        load.sort_by_key(key);
        unload.sort_by_key(|c| (std::cmp::Reverse(c.dist_sq(cc)), *c));
        LoadPlan { load, unload }
    }

    /// 同步执行一步：卸载远处区块（交给 `on_unload` 保存），再最多加载 `max_loads` 个近处区块。
    /// 返回实际加载数量。
    pub fn update(
        &self,
        world: &mut World,
        source: &dyn ChunkSource,
        center: BlockPos,
        max_loads: usize,
        mut on_unload: impl FnMut(ChunkPos, Chunk),
    ) -> usize {
        let plan = self.plan(world, center);
        for pos in plan.unload {
            if let Some(chunk) = world.remove_chunk(pos) {
                on_unload(pos, chunk);
            }
        }
        let n = plan.load.len().min(max_loads);
        for &pos in &plan.load[..n] {
            world.insert_chunk(pos, source.generate(pos));
        }
        n
    }
}

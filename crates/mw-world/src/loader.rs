//! 区块加载与卸载规划。规划是纯函数式的：只比较世界与玩家位置，不执行生成，
//! 所以生成可以放在任意线程，结果再用 [`World::insert_chunk`] 交回。

use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos};
use crate::world::World;

/// 区块内容的提供者，地形生成或存档读取实现它。
/// 同一坐标必须总是给出同样的结果，与调用顺序和线程无关。
pub trait ChunkSource {
    /// 生成区块 `pos` 的内容，同步执行。
    fn generate(&self, pos: ChunkPos) -> Chunk;

    /// 异步来源可只发出请求并返回空缺。完成后由宿主直接安装对应快照。
    fn try_generate(&self, pos: ChunkPos) -> Option<Chunk> {
        Some(self.generate(pos))
    }

    /// 邻区可能不在可见范围，不能阻塞已到达区块的网格化。
    /// 答是的来源，[`Self::try_generate`] 会在主线程上成批调用，只能报个请求，不能做重活。
    fn deferred(&self) -> bool {
        false
    }

    /// 权威端随区块给出的水色。本地来源不提供，由宿主按种子自行计算。
    fn water_tones(&self, _pos: ChunkPos) -> Option<crate::WaterTones> {
        None
    }
}

/// 一次规划的结果。`load` 按离中心由近到远，`unload` 按由远到近，同距离按坐标排序。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadPlan {
    /// 需要加载的区块，按离中心由近到远。
    pub load: Vec<ChunkPos>,
    /// 需要卸载的区块，按离中心由远到近。
    pub unload: Vec<ChunkPos>,
}

/// 以玩家所在区块为中心的加载范围。水平与垂直半径分开，单位为区块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkLoader {
    /// 水平半径，单位为区块。
    pub radius_h: i32,
    /// 垂直半径，单位为区块。
    pub radius_v: i32,
    /// 卸载滞后量，超出半径这么多才卸载，避免边界来回抖动。
    pub hysteresis: i32,
}

impl ChunkLoader {
    /// 创建加载器，卸载滞后量为 1。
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

    /// 生成按距离由近到远、同距离按坐标排序的 `(dx, dy, dz)` 偏移表。
    /// 排序结果与中心平移无关，可按 `(radius_h, radius_v)` 缓存复用。
    pub fn sorted_offsets(radius_h: i32, radius_v: i32) -> Vec<[i32; 3]> {
        let rh = radius_h.max(0);
        let rv = radius_v.max(0);
        let rh_sq = i64::from(rh) * i64::from(rh);
        let mut out = Vec::new();
        for y in -rv..=rv {
            for z in -rh..=rh {
                for x in -rh..=rh {
                    let dx = i64::from(x);
                    let dz = i64::from(z);
                    if dx * dx + dz * dz <= rh_sq {
                        out.push([x, y, z]);
                    }
                }
            }
        }
        out.sort_by_key(|&[dx, dy, dz]| {
            let dist = i64::from(dx) * i64::from(dx)
                + i64::from(dy) * i64::from(dy)
                + i64::from(dz) * i64::from(dz);
            (dist, dx, dy, dz)
        });
        out
    }

    /// 规划相对当前世界需要加载和卸载哪些区块。
    pub fn plan(&self, world: &World, center: BlockPos) -> LoadPlan {
        let cc = center.chunk();
        let (rh, rv) = (self.radius_h, self.radius_v);
        let load: Vec<ChunkPos> = Self::sorted_offsets(rh, rv)
            .into_iter()
            .map(|[dx, dy, dz]| ChunkPos::new(cc.x + dx, cc.y + dy, cc.z + dz))
            .filter(|&c| !world.is_loaded(c))
            .collect();
        let unload = self.plan_unload(world, center);
        LoadPlan { load, unload }
    }

    /// 规划超出滞后半径、需要卸载的已加载区块（由远到近排序）。
    pub fn plan_unload(&self, world: &World, center: BlockPos) -> Vec<ChunkPos> {
        let cc = center.chunk();
        let (rh, rv) = (self.radius_h, self.radius_v);
        let mut unload: Vec<ChunkPos> = world
            .loaded()
            .filter(|&c| !Self::within(c, cc, rh + self.hysteresis, rv + self.hysteresis))
            .collect();
        unload.sort_by_key(|c| (std::cmp::Reverse(c.dist_sq(cc)), *c));
        unload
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

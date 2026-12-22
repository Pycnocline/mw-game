//! 某一列下什么：单机按种子算，联机读服务端随区块发来的气候标记。

use crate::game::VoxelGame;
use mw_world::{column_precipitation, snow_steps, snowfall, snowmelt, ChunkPos, ChunkSource};
use mw_world::{Precipitation, CHUNK_SIZE};
use std::sync::Arc;

/// 按列查地区降水种类（不含高山降雪）。
pub(crate) type Lookup = Arc<dyn Fn(i32, i32) -> Precipitation + Send + Sync>;

pub(crate) fn local(seed: i64) -> Lookup {
    Arc::new(move |x, z| {
        mw_worldgen::water_tone::precipitation_at(seed, i64::from(x), i64::from(z))
    })
}

/// 气候标记与高度无关，读地表附近区块的那一份即可；还没收到时按下雨处理。
pub(crate) fn remote(source: Arc<dyn ChunkSource + Send + Sync>) -> Lookup {
    Arc::new(move |x, z| {
        let size = CHUNK_SIZE;
        (0..16)
            .find_map(|cy| {
                let pos = ChunkPos::new(x.div_euclid(size), cy, z.div_euclid(size));
                source.water_tones(pos)
            })
            .map_or(Precipitation::Rain, |t| {
                column_precipitation(&t, x.rem_euclid(size), z.rem_euclid(size))
            })
    })
}

impl VoxelGame {
    /// 当前维度里 `(x, z)` 列所在地区下什么（不含高山降雪，见
    /// [`Precipitation::at_height`]）。
    pub fn precipitation_at(&self, x: i32, z: i32) -> Precipitation {
        (self.dim.precipitation)(x, z)
    }

    /// 单机：时钟从 `from_ms` 走到现在期间，下雪时地面积薄雪，晴了慢慢化掉。
    pub(crate) fn settle_snow(&mut self, from_ms: u64) {
        let view = self.environment_view();
        if self.remote_life.is_some() || !self.dims.active().is_main() {
            return;
        }
        let seed = self.env.seed();
        for step in snow_steps(from_ms, view.sim_ms) {
            let world = self.dim.streamer.world();
            let kind = |x, z| self.precipitation_at(x, z);
            let chunks = world.loaded();
            let registry = self.registry.as_ref();
            let cells = if view.precipitation > 0 {
                snowfall(world, registry, seed, step, chunks, kind)
            } else {
                snowmelt(world, registry, seed, step, chunks)
            };
            for (p, b) in cells {
                self.set_block(p, b);
            }
        }
    }
}

//! 某一列下什么：单机按种子算，联机读服务端随区块发来的气候标记。

use crate::game::VoxelGame;
use mw_world::{column_precipitation, ChunkPos, ChunkSource, Precipitation, CHUNK_SIZE};
use std::sync::Arc;

/// 按列查地区降水种类（不含高山降雪）。
pub(crate) type Lookup = Box<dyn Fn(i32, i32) -> Precipitation + Send + Sync>;

pub(crate) fn local(seed: i64) -> Lookup {
    Box::new(move |x, z| {
        mw_worldgen::water_tone::precipitation_at(seed, i64::from(x), i64::from(z))
    })
}

/// 气候标记与高度无关，读地表附近区块的那一份即可；还没收到时按下雨处理。
pub(crate) fn remote(source: Arc<dyn ChunkSource + Send + Sync>) -> Lookup {
    Box::new(move |x, z| {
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
}

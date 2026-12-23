//! 区块流式加载。
//!
//! 本包只做调度：把 [`mw_world::ChunkSource`]（地形生成）、光照引擎和网格生成器
//! 串成一条随玩家移动的流水线，不含窗口、输入和 GPU 代码。接缝有三处：
//! - 输入：每帧用玩家眼位调用 [`ChunkStreamer::update`]；
//! - 输出：[`StreamUpdate`] 里的 `meshes` 交给渲染器上传，`removed` 让渲染器释放；
//! - 编辑：通过 [`ChunkStreamer::world_mut`] 改方块，下一次 `update` 自动重建相关网格。

mod clean_cache;
mod config;
mod convert;
mod lod;
mod pool;
mod snapshot;
mod streamer;

pub use clean_cache::{
    default_clean_cache_bytes, registry_fingerprint, CleanCacheKey, CleanCacheStats,
    CleanChunkCache, SharedCleanCache, DEFAULT_CLEAN_CACHE_BYTES, MOBILE_CLEAN_CACHE_BYTES,
};
pub use convert::part as mesh_part;
pub use lod::{cover_reach, cover_rings, rings_for, CoverRings, LodRing};
pub use streamer::{
    ChunkStreamer, QueuePeaks, SlotMap, StreamConfig, StreamStats, StreamTimings, StreamUpdate,
    WaitStats,
};

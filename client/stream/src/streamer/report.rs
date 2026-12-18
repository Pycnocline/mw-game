//! 流式加载对外交出的结果与统计。

use mw_scene::voxel::ChunkMesh;
use mw_world::{Chunk, ChunkPos};
use std::time::Duration;

/// 一次 `update` 的输出。
#[derive(Debug, Default)]
pub struct StreamUpdate {
    /// 新建或重建的区块网格，修订号比之前交出的更高。
    pub meshes: Vec<ChunkMesh>,
    /// 不再有网格的区块（已卸载或变为全空）。
    pub removed: Vec<[i32; 3]>,
    /// 被卸载且改过的区块，调用方必须保存，否则改动会丢。区块内容是卸载时的最终状态。
    pub evicted: Vec<(ChunkPos, Chunk)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamStats {
    pub loaded: usize,
    pub generating: usize,
    pub waiting_to_insert: usize,
    pub waiting_to_mesh: usize,
    pub meshing: usize,
    pub lighting: usize,
    pub live_meshes: usize,
}

/// 主线程各步骤的累计耗时，用于定位卡顿。
#[derive(Clone, Copy, Debug, Default)]
pub struct StreamTimings {
    /// 工作线程累计耗时（毫秒）与任务数：生成、光照、网格。
    pub worker_ms: [u64; 3],
    pub worker_jobs: [u64; 3],
    pub collect: Duration,
    pub plan: Duration,
    pub insert: Duration,
    pub light: Duration,
    pub meshes: Duration,
}

//! 流式加载对外交出的结果与统计。

use mw_coord::Coord;
use mw_scene::voxel::ChunkMesh;
use mw_world::{Chunk, ChunkPos};
use std::time::Duration;

/// 一次 `update` 的输出。
#[derive(Debug, Default)]
pub struct StreamUpdate {
    /// 新建或重建的区块网格，修订号比之前交出的更高。
    pub meshes: Vec<ChunkMesh>,
    /// 不再有网格的区块（已卸载或变为全空）。
    pub removed: Vec<[Coord; 3]>,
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

/// 各内部队列的历史深度峰值。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueuePeaks {
    pub generating: usize,
    pub waiting_to_insert: usize,
    pub waiting_to_mesh: usize,
    pub lighting: usize,
    pub meshing: usize,
}

/// 单阶段等待耗时聚合（微秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitStats {
    pub count: u64,
    pub sum_us: u64,
    pub max_us: u64,
}

impl WaitStats {
    pub fn record(&mut self, us: u64) {
        self.count = self.count.saturating_add(1);
        self.sum_us = self.sum_us.saturating_add(us);
        self.max_us = self.max_us.max(us);
    }

    pub fn mean_us(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.sum_us as f64 / self.count as f64
        }
    }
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
    /// 各队列的历史深度峰值。
    pub queue_peaks: QueuePeaks,
    /// 区块从发起生成请求到插入世界的等待耗时聚合（微秒）。
    pub wait_loaded: WaitStats,
    /// 区块从发起生成请求到首次网格完成的等待耗时聚合（微秒）。
    pub wait_meshed: WaitStats,
}

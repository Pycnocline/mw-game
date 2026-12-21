//! 区块流式加载的只读观测指标：队列峰值、请求到加载/网格化等待耗时和网格就绪集合。

use super::{ChunkStreamer, QueuePeaks, StreamStats, StreamTimings, WaitStats};
use mw_world::{BlockPos, ChunkPos};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::time::Instant;

struct PendingWait {
    requested_at: Instant,
    loaded: bool,
    meshed: bool,
}

#[derive(Default)]
pub(super) struct StreamMetrics {
    pub(super) peaks: QueuePeaks,
    pub(super) wait_loaded: WaitStats,
    pub(super) wait_meshed: WaitStats,
    pub(super) loaded_samples_us: Vec<u64>,
    pub(super) meshed_samples_us: Vec<u64>,
    pending: HashMap<ChunkPos, PendingWait>,
    /// 已完成最新一次网格化（含全空区块）的区块集合。
    meshed: HashSet<ChunkPos>,
}

impl StreamMetrics {
    pub(super) fn record_peaks(&mut self, s: StreamStats) {
        self.peaks.generating = self.peaks.generating.max(s.generating);
        self.peaks.waiting_to_insert = self.peaks.waiting_to_insert.max(s.waiting_to_insert);
        self.peaks.waiting_to_mesh = self.peaks.waiting_to_mesh.max(s.waiting_to_mesh);
        self.peaks.lighting = self.peaks.lighting.max(s.lighting);
        self.peaks.meshing = self.peaks.meshing.max(s.meshing);
    }

    pub(super) fn on_requested(&mut self, pos: ChunkPos) {
        self.pending.entry(pos).or_insert(PendingWait {
            requested_at: Instant::now(),
            loaded: false,
            meshed: false,
        });
    }

    pub(super) fn on_loaded(&mut self, pos: ChunkPos) {
        self.meshed.remove(&pos);
        if let Some(entry) = self.pending.get_mut(&pos) {
            if !entry.loaded {
                let us = entry.requested_at.elapsed().as_micros() as u64;
                entry.loaded = true;
                self.wait_loaded.record(us);
                self.loaded_samples_us.push(us);
            }
        }
    }

    pub(super) fn on_meshed(&mut self, pos: ChunkPos) {
        self.meshed.insert(pos);
        if let Some(entry) = self.pending.get_mut(&pos) {
            if !entry.meshed {
                let us = entry.requested_at.elapsed().as_micros() as u64;
                entry.meshed = true;
                self.wait_meshed.record(us);
                self.meshed_samples_us.push(us);
                if entry.loaded {
                    self.pending.remove(&pos);
                }
            }
        }
    }

    pub(super) fn on_unloaded(&mut self, pos: ChunkPos) {
        self.meshed.remove(&pos);
        self.pending.remove(&pos);
    }

    pub(super) fn is_meshed(&self, pos: ChunkPos) -> bool {
        self.meshed.contains(&pos)
    }
}

impl ChunkStreamer {
    /// 实际启动的区块生成、光照和网格工作线程数。
    pub fn worker_threads(&self) -> usize {
        self.pool.threads()
    }

    pub fn timings(&self) -> StreamTimings {
        let mut t = self.timings;
        for k in 0..3 {
            t.worker_ms[k] = self.worker_ns[k].load(Ordering::Relaxed) / 1_000_000;
            t.worker_jobs[k] = self.worker_ns[k + 3].load(Ordering::Relaxed);
        }
        t.queue_peaks = self.metrics.peaks;
        t.wait_loaded = self.metrics.wait_loaded;
        t.wait_meshed = self.metrics.wait_meshed;
        t
    }

    pub fn stats(&self) -> StreamStats {
        StreamStats {
            loaded: self.world.loaded_count(),
            generating: self.generating.len().saturating_sub(self.arrived.len()),
            waiting_to_insert: self.arrived.len(),
            waiting_to_mesh: self.wanting_mesh.len(),
            meshing: self.meshing,
            lighting: self.lighting.len(),
            live_meshes: self.live.len(),
        }
    }

    /// 玩家周围已全部加载、网格化并已交出。
    pub fn is_idle(&self) -> bool {
        self.generating.is_empty()
            && self.arrived.is_empty()
            && self.wanting_mesh.is_empty()
            && self.meshing == 0
            && self.lighting.is_empty()
            && self.waiting_light.is_empty()
            && self
                .loader
                .plan(&self.world, self.center_block())
                .load
                .is_empty()
    }

    /// 该区块是否已加载进内存世界。
    pub fn is_chunk_loaded(&self, pos: ChunkPos) -> bool {
        self.world.is_loaded(pos)
    }

    /// 该区块是否已完成至少一次当前代次的网格化（含全空区块）。
    pub fn is_chunk_meshed(&self, pos: ChunkPos) -> bool {
        self.metrics.is_meshed(pos)
    }

    /// 以 `eye` 为中心的当前视距目标区块集合（与 `ChunkLoader::plan` 同口径）。
    pub fn target_chunks(&self, eye: BlockPos) -> Vec<ChunkPos> {
        let cc = eye.chunk();
        let (rh, rv) = (self.loader.radius_h, self.loader.radius_v);
        let rh_sq = i64::from(rh) * i64::from(rh);
        let mut out = Vec::new();
        for y in -rv..=rv {
            for z in -rh..=rh {
                for x in -rh..=rh {
                    let dx = i64::from(x);
                    let dz = i64::from(z);
                    if dx * dx + dz * dz <= rh_sq {
                        out.push(ChunkPos::new(cc.x + x, cc.y + y, cc.z + z));
                    }
                }
            }
        }
        out.sort_by_key(|c| (c.dist_sq(cc), *c));
        out
    }

    /// 请求到加载、请求到首次网格完成的原始等待样本（微秒）。
    pub fn wait_samples(&self) -> (&[u64], &[u64]) {
        (
            &self.metrics.loaded_samples_us,
            &self.metrics.meshed_samples_us,
        )
    }
}

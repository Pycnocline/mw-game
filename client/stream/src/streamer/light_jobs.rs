//! 流式加载的光照后台任务：在途上限、写区 L∞ ≤ 2 互斥与天光自上而下优先调度。

use super::budget::Budget;
use super::jobs::{track, SNAPSHOT_BUDGET};
use super::*;
use mw_world::{apply_region, compute_region};

impl ChunkStreamer {
    pub(super) fn apply_light(&mut self, pos: ChunkPos, serial: u64, region: Box<RegionLight>) {
        self.bump_busy(pos, false);
        if self.lighting.get(&pos) != Some(&serial) {
            return;
        }
        self.lighting.remove(&pos);
        for changed in apply_region(&mut self.world, pos, *region) {
            self.world.mark_mesh_dirty(changed);
            changed
                .neighbors26()
                .into_iter()
                .for_each(|n| self.world.mark_mesh_dirty(n));
        }
    }

    /// 光照任务以 `pos` 为中心，会改写 3×3×3 区块，网格采样还会读外扩 1 圈，
    /// 因此 5×5×5 范围内的网格都要等它完成。
    pub(super) fn bump_busy(&mut self, pos: ChunkPos, up: bool) {
        for dy in -2..=2 {
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let p = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                    let n = self.light_busy.entry(p).or_default();
                    if up {
                        *n += 1;
                    } else {
                        *n -= 1;
                        if *n == 0 {
                            self.light_busy.remove(&p);
                        }
                    }
                }
            }
        }
    }

    /// 两个光照任务各自的写入范围都是 3×3×3，中心距 `L∞ ≤ 2` 时写入范围可能重叠。
    fn light_conflicts(&self, pos: ChunkPos) -> bool {
        self.lighting.keys().any(|&q| {
            (pos.x - q.x)
                .abs()
                .max((pos.y - q.y).abs())
                .max((pos.z - q.z).abs())
                <= 2
        })
    }

    /// 光照在途上限：与工作线程数匹配，避免过多快照同时竞争导致修订号冲突丢弃。
    fn max_lighting(&self) -> usize {
        self.cfg.threads.clamp(1, 8)
    }

    pub(super) fn request_light(&mut self) {
        self.waiting_light.extend(self.world.take_light_dirty());
        if self.waiting_light.is_empty() || self.lighting.len() >= self.max_lighting() {
            return;
        }
        let mut list: Vec<ChunkPos> = self.waiting_light.iter().copied().collect();
        // 天光自上而下优先，让上方算完再接力下方，减少重复泛洪。
        list.sort_by_key(|p| (std::cmp::Reverse(p.y), p.dist_sq(self.center), *p));
        let mut budget = self.cfg.max_snapshots;
        let time = Budget::new(SNAPSHOT_BUDGET);
        let max_lighting = self.max_lighting();
        for pos in list {
            if !self.world.is_loaded(pos) {
                self.waiting_light.remove(&pos);
                continue;
            }
            if self.lighting.len() >= max_lighting {
                break;
            }
            // 复制 5×5×5 区块的快照很重，一帧最多花这么久，剩下的下一帧再交。
            if budget == 0 || (budget < self.cfg.max_snapshots && time.spent()) {
                break;
            }
            if !self.neighbours_present(pos) || self.light_conflicts(pos) {
                continue;
            }
            budget -= 1;
            self.waiting_light.remove(&pos);
            self.serial += 1;
            let serial = self.serial;
            self.lighting.insert(pos, serial);
            self.bump_busy(pos, true);
            // 主线程只收集共享指针，5×5×5 的小世界到工作线程里再拼。
            let shared = self.world.share_around(pos, 2);
            let (registry, tx, ns) = (
                Arc::clone(&self.registry),
                self.tx.clone(),
                Arc::clone(&self.worker_ns),
            );
            self.pool.submit(true, move || {
                let t = Instant::now();
                let mini = World::from_shared(shared);
                let region = Box::new(compute_region(&mini, &*registry, pos));
                track(&ns, 1, t);
                let _ = tx.send(Msg::Lit {
                    pos,
                    serial,
                    region,
                });
            });
        }
    }
}

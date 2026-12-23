//! 流式加载的光照任务：近处和视野内先算，同一列自上而下；填满的和开阔天空的区块当场写好，
//! 其余交给后台，写区 L∞ ≤ 2 互斥并限制在途数。

use super::budget::Budget;
use super::depth::Kind;
use super::jobs::{track, SNAPSHOT_BUDGET};
use super::*;
use std::cmp::Reverse;

use mw_coord::{delta, Coord};
use mw_world::{apply_region, compute_region, PlainLight};

/// 一帧里至少看多少个暂时还不能算的区块。加载时等邻居的可能有几千个，逐个检查比算还贵。
pub(super) const MIN_MISSES: usize = 192;
/// 看够 [`MIN_MISSES`] 个之后，这段时间还没用完就接着看。
pub(super) const MISS_BUDGET: Duration = Duration::from_micros(500);

impl ChunkStreamer {
    pub(super) fn apply_light(&mut self, pos: ChunkPos, serial: u64, region: Box<RegionLight>) {
        self.bump_busy(pos, false);
        if self.lighting.get(&pos) != Some(&serial) {
            return;
        }
        self.lighting.remove(&pos);
        self.groups.lit(pos);
        for changed in apply_region(&mut self.world, pos, *region) {
            self.groups.lit(changed);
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

    /// 光照在途上限。结果每帧只收一次，在途数要比工作线程多，线程才不会空等下一帧。
    fn max_lighting(&self) -> usize {
        let threads = self.cfg.threads;
        self.depth
            .limit(Kind::Light, threads, (threads * 2).clamp(2, 32))
    }

    /// 光照先后：编辑过的先算；其余水平距离近的先算，身后的按两倍距离排；
    /// 同一列自上而下，天光一次传到底。
    fn light_order(&self, p: ChunkPos) -> (bool, i64, Reverse<Coord>, ChunkPos) {
        let (dx, dz) = (delta(p.x, self.center.x), delta(p.z, self.center.z));
        let dist = i64::from(dx).pow(2) + i64::from(dz).pow(2);
        let ahead = dx as f32 * self.facing[0] + dz as f32 * self.facing[1];
        let weight = if ahead < 0. { 4 } else { 1 };
        let loading = !self.world.light_settled(p);
        (loading, dist.saturating_mul(weight), Reverse(p.y), p)
    }

    /// 新放入的区块要等上方两层先算好：计算范围的顶面从那里取天光，提前算只会得到一片黑，
    /// 之后还要重来。编辑引起的重算不等，立即进行。
    fn waits_for_sky(&self, p: ChunkPos) -> bool {
        !self.world.light_settled(p)
            && (1..=2).any(|dy| {
                (0..9).any(|i| {
                    let n = ChunkPos::new(p.x + i % 3 - 1, p.y + dy, p.z + i / 3 - 1);
                    self.world.is_loaded(n) && !self.world.light_settled(n)
                })
            })
    }

    /// 告诉调度玩家的水平朝向 `[x, z]`，视野内的光照先算。全零表示不分前后。
    pub fn set_facing(&mut self, facing: [f32; 2]) {
        self.facing = facing;
    }

    pub(super) fn request_light(&mut self) {
        self.waiting_light.extend(self.world.take_light_dirty());
        if self.waiting_light.is_empty() || self.lighting.len() >= self.max_lighting() {
            return;
        }
        let mut list: Vec<ChunkPos> = self.waiting_light.iter().copied().collect();
        list.sort_by_cached_key(|p| self.light_order(*p));
        let mut budget = self.depth.per_frame(self.cfg.max_snapshots);
        let (mut handled, mut misses) = (0, 0);
        let time = Budget::new(self.depth.time_per_frame(SNAPSHOT_BUDGET));
        let scan = Budget::new(self.depth.time_per_frame(MISS_BUDGET));
        let max_lighting = self.max_lighting();
        // 编辑过的每帧都看，加载中的从上一帧停下的地方接着看，轮完再从最近处开始。
        let edited = list.partition_point(|p| self.world.light_settled(*p));
        let resume = std::mem::take(&mut self.light_resume).clamp(edited, list.len());
        let turn = (0..edited).chain(resume..list.len());
        for (i, pos) in turn.map(|i| (i, list[i])) {
            if !self.world.is_loaded(pos) {
                self.waiting_light.remove(&pos);
                continue;
            }
            // 收集 5×5×5 区块的快照较重，一帧最多花这么久，剩下的下一帧再交。
            let full = self.lighting.len() >= max_lighting || budget == 0;
            if full || (handled > 0 && time.spent()) {
                if i < edited {
                    // 还没轮到加载中的，下一帧仍从原处接着看。
                    self.light_resume = resume;
                }
                break;
            }
            if misses >= MIN_MISSES && scan.spent() {
                self.light_resume = i;
                break;
            }
            if self.light_conflicts(pos) || !self.neighbours_present(pos) {
                misses += 1;
                continue;
            }
            // 只有真正写好或交出去的才算进度；等上方光照的不算，否则时间用完会一直停在它们身上。
            match self.world.settle_plain_light(pos, &*self.registry) {
                PlainLight::Settled => {
                    self.groups.lit(pos);
                    handled += 1;
                    self.waiting_light.remove(&pos);
                    continue;
                }
                PlainLight::Waiting => {
                    misses += 1;
                    continue;
                }
                PlainLight::No if self.waits_for_sky(pos) => {
                    misses += 1;
                    continue;
                }
                PlainLight::No => {}
            }
            handled += 1;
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
                mw_trace::zone!("区块.光照");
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

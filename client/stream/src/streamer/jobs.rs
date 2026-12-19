//! 流式加载的后台任务：请求、光照、网格化与放入世界。

use super::budget::Budget;
use super::*;
use crate::convert::part;
use crate::lod::step_for;
use crate::snapshot::Snapshot;
use mw_world::{apply_region, compute_region};
use mw_world::{CoarseView, LodMesher};
use std::sync::atomic::Ordering;

/// 一帧里复制光照和网格快照的时间预算（光照和网格各一份）。
const SNAPSHOT_BUDGET: Duration = Duration::from_micros(1500);

impl ChunkStreamer {
    /// 取走自上次以来改过的已加载区块的副本，供定时存档。区块仍留在世界里。
    pub fn take_modified(&mut self) -> Vec<(ChunkPos, Chunk)> {
        let list = self.world.take_modified();
        let world = &self.world;
        list.into_iter()
            .filter_map(|p| world.chunk(p).map(|c| (p, c.clone())))
            .collect()
    }

    pub(super) fn center_block(&self) -> BlockPos {
        self.center.origin()
    }

    /// 位于加载范围内。`slack` 为卸载滞后量，加载范围本身为 0。
    pub(super) fn within(&self, p: ChunkPos, slack: i32) -> bool {
        let (dx, dz) = (
            i64::from(p.x - self.center.x),
            i64::from(p.z - self.center.z),
        );
        let rh = i64::from(self.cfg.radius_h + slack);
        dx * dx + dz * dz <= rh * rh && (p.y - self.center.y).abs() <= self.cfg.radius_v + slack
    }

    pub(super) fn desired(&self, p: ChunkPos) -> bool {
        self.within(p, self.loader.hysteresis)
    }

    /// 26 个邻居都已加载，或不会再被加载时，才算齐全。环境遮蔽和顶点光照会采样到
    /// 棱角相邻的区块，等齐了再算光照和网格，避免同一区块在加载期间反复重建。
    pub(super) fn neighbours_present(&self, p: ChunkPos) -> bool {
        p.neighbors26()
            .into_iter()
            .all(|n| self.world.is_loaded(n) || !self.within(n, 0))
    }

    /// 邻居齐全，且周围没有未完成的光照任务时，才网格化。
    pub(super) fn ready(&self, p: ChunkPos) -> bool {
        self.light_busy.get(&p).is_none_or(|n| *n == 0) && self.neighbours_present(p)
    }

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

    /// 光照任务以 `pos` 为中心，会改写 5 × 5 × 5 范围内的区块，范围内的网格都要等它完成。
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

    pub(super) fn request_light(&mut self) {
        self.waiting_light.extend(self.world.take_light_dirty());
        let mut list: Vec<ChunkPos> = self.waiting_light.iter().copied().collect();
        list.sort_by_key(|p| (p.dist_sq(self.center), *p));
        let mut budget = self.cfg.max_snapshots;
        let time = Budget::new(SNAPSHOT_BUDGET);
        for pos in list {
            if !self.world.is_loaded(pos) {
                self.waiting_light.remove(&pos);
                continue;
            }
            // 复制 5×5×5 区块的快照很重，一帧最多花这么久，剩下的下一帧再交。
            if budget == 0 || (budget < self.cfg.max_snapshots && time.spent()) {
                break;
            }
            if !self.neighbours_present(pos) {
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

    pub(super) fn request_generation(&mut self, load: Vec<ChunkPos>) {
        for pos in load {
            if self.generating.len() >= self.cfg.max_generating {
                break;
            }
            if !self.generating.insert(pos) {
                continue;
            }
            self.metrics.on_requested(pos);
            let (source, tx, ns) = (
                Arc::clone(&self.source),
                self.tx.clone(),
                Arc::clone(&self.worker_ns),
            );
            self.pool.submit(false, move || {
                let t = Instant::now();
                let chunk = source.generate(pos);
                track(&ns, 0, t);
                let _ = tx.send(Msg::Generated(pos, chunk));
            });
        }
    }

    pub(super) fn insert_arrived(&mut self) {
        for _ in 0..self.cfg.max_inserts {
            let Some((pos, chunk)) = self.arrived.pop_front() else {
                break;
            };
            self.generating.remove(&pos);
            // 玩家已经走远的区块直接丢弃，下次靠近时再生成。
            if self.desired(pos) && !self.world.is_loaded(pos) {
                self.world.insert_chunk(pos, chunk);
                self.metrics.on_loaded(pos);
            }
        }
    }

    /// 玩家换了区块后，步长变了的区块重新网格化。
    pub(super) fn retier(&mut self) {
        if self.cfg.lod.is_empty() || self.center == self.tiered_at {
            return;
        }
        self.tiered_at = self.center;
        let stale: Vec<ChunkPos> = self
            .mesh_step
            .iter()
            .filter(|(p, s)| step_for(&self.cfg.lod, self.center, **p, **s) != **s)
            .map(|(p, _)| *p)
            .collect();
        // 粗细切换后，贴着它的细区块要重新网格化，边界面才会跟着变。
        let fine_next_to: Vec<ChunkPos> = stale
            .iter()
            .flat_map(|p| neighbours(*p))
            .filter(|n| self.mesh_step.get(n).copied() == Some(1))
            .collect();
        self.wanting_mesh.extend(stale);
        self.wanting_mesh.extend(fine_next_to);
    }

    /// 邻接的区块里，当前以粗网格显示的那些。
    fn coarse_around(&self, pos: ChunkPos) -> HashSet<ChunkPos> {
        neighbours(pos)
            .filter(|n| self.mesh_step.get(n).is_some_and(|s| *s > 1))
            .collect()
    }

    pub(super) fn request_meshes(&mut self) {
        self.wanting_mesh.extend(self.world.take_dirty());
        let mut list: Vec<ChunkPos> = self.wanting_mesh.iter().copied().collect();
        list.sort_by_key(|p| (p.dist_sq(self.center), *p));
        let mut budget = self.cfg.max_snapshots;
        let time = Budget::new(SNAPSHOT_BUDGET);
        for pos in list {
            if !self.world.is_loaded(pos) {
                self.wanting_mesh.remove(&pos);
            } else if budget > 0
                && !(budget < self.cfg.max_snapshots && time.spent())
                && self.ready(pos)
            {
                budget -= 1;
                self.wanting_mesh.remove(&pos);
                self.serial += 1;
                let serial = self.serial;
                self.latest.insert(pos, serial);
                self.meshing += 1;
                let shared = self.world.share_around(pos, 1);
                let step = step_for(
                    &self.cfg.lod,
                    self.center,
                    pos,
                    self.mesh_step.get(&pos).copied().unwrap_or(1),
                );
                self.mesh_step.insert(pos, step);
                let (mesher, registry, slots, tx, ns) = (
                    if step > 1 {
                        Arc::new(LodMesher::new(step)) as Arc<dyn ChunkMesher + Send + Sync>
                    } else {
                        Arc::clone(&self.mesher)
                    },
                    Arc::clone(&self.registry),
                    Arc::clone(&self.slots),
                    self.tx.clone(),
                    Arc::clone(&self.worker_ns),
                );
                let skirt = (step > 1).then_some(step as f32);
                // 细区块贴着粗区块时，把粗区块读作空气，朝它的边界面才会画出来。
                let coarse = if step == 1 {
                    self.coarse_around(pos)
                } else {
                    HashSet::new()
                };
                self.pool.submit(true, move || {
                    let t = Instant::now();
                    let snap = Snapshot::from_shared(shared);
                    let is_coarse = |c: ChunkPos| coarse.contains(&c);
                    let m = if coarse.is_empty() {
                        mesher.mesh(&snap, &*registry, pos)
                    } else {
                        mesher.mesh(&CoarseView::new(&snap, &is_coarse), &*registry, pos)
                    };
                    track(&ns, 2, t);
                    let _ = tx.send(Msg::Meshed {
                        pos,
                        serial,
                        opaque: part(&m.opaque, &*slots, skirt),
                        translucent: part(&m.translucent, &*slots, None),
                    });
                });
            }
        }
        let s = self.stats();
        self.metrics.record_peaks(s);
    }
}

/// 区块周围 26 个相邻区块。
fn neighbours(p: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    (-1..=1).flat_map(move |dy| {
        (-1..=1).flat_map(move |dz| {
            (-1..=1)
                .filter(move |dx| (*dx, dy, dz) != (0, 0, 0))
                .map(move |dx| ChunkPos::new(p.x + dx, p.y + dy, p.z + dz))
        })
    })
}

fn track(ns: &[AtomicU64; 6], kind: usize, since: Instant) {
    ns[kind].fetch_add(since.elapsed().as_nanos() as u64, Ordering::Relaxed);
    ns[kind + 3].fetch_add(1, Ordering::Relaxed);
}

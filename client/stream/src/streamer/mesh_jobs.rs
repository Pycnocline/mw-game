//! 流式加载的网格后台任务：粗细层级切换与网格任务派发。

use super::budget::Budget;
use super::jobs::{neighbours, track, SNAPSHOT_BUDGET};
use super::*;
use crate::convert::part;
use crate::lod::step_for;
use crate::snapshot::Snapshot;
use mw_world::{CoarseView, LodMesher};

impl ChunkStreamer {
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

    pub(super) fn request_meshes(&mut self, out: &mut StreamUpdate) {
        self.wanting_mesh.extend(self.world.take_dirty());
        let mut list: Vec<ChunkPos> = self.wanting_mesh.iter().copied().collect();
        list.sort_by_key(|p| (p.dist_sq(self.center), *p));
        let mut budget = self.cfg.max_snapshots;
        let time = Budget::new(SNAPSHOT_BUDGET);
        for pos in list {
            let Some(chunk) = self.world.chunk(pos) else {
                self.wanting_mesh.remove(&pos);
                continue;
            };
            if chunk.is_empty() {
                self.wanting_mesh.remove(&pos);
                self.serial += 1;
                self.latest.insert(pos, self.serial);
                self.metrics.on_meshed(pos);
                if self.live.remove(&pos) {
                    out.removed.push([pos.x, pos.y, pos.z]);
                }
                continue;
            }
            if budget > 0 && !(budget < self.cfg.max_snapshots && time.spent()) && self.ready(pos) {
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

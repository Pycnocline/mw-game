//! 流式加载的网格后台任务：粗细层级切换与网格任务派发。

use super::budget::Budget;
use super::jobs::{neighbours, track, SNAPSHOT_BUDGET};
use super::*;
use crate::convert::part;
use crate::lod::{bushy_at, step_for};
use crate::snapshot::Snapshot;
use mw_world::{estimate_sky, CoarseView, LodMesher, MeshDetail, SharedChunk};

impl ChunkStreamer {
    /// 运行中改视距和细节距离：水平半径和粗网格环一起换，下一次 `update` 起生效，
    /// 已加载的区块按新环重新网格化，超出新半径的区块随后卸载。
    /// 创建时没有开粗网格的流式加载保持关闭。
    pub fn set_view(&mut self, radius_h: i32, detail: i32) {
        let radius_h = radius_h.max(2);
        self.cfg.radius_h = radius_h;
        self.cfg.lod = if self.lod_enabled {
            crate::lod::rings_for(radius_h, detail)
        } else {
            Vec::new()
        };
        self.loader.radius_h = radius_h;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.tiered_at = ChunkPos::new(i32::MIN, 0, 0);
        // 视距变了要马上重新规划，不等节流的间隔。
        self.planned_at = ChunkPos::new(i32::MIN, 0, 0);
    }

    /// 玩家换了区块后，步长变了的区块重新网格化。
    pub(super) fn retier(&mut self) {
        if self.center == self.tiered_at {
            return;
        }
        self.tiered_at = self.center;
        self.retier_leaves();
        if self.cfg.lod.is_empty() {
            return;
        }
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

    /// 蓬松树叶的范围跟着玩家走。只重建真有树叶、且画法要变的区块。
    fn retier_leaves(&mut self) {
        let changed: Vec<ChunkPos> = self
            .mesh_step
            .keys()
            .filter(|p| {
                let now = self.bushy.contains(p);
                bushy_at(self.bushy_radius, self.center, **p, now) != now && self.has_leaves(**p)
            })
            .copied()
            .collect();
        self.wanting_mesh.extend(changed);
    }

    fn has_leaves(&self, pos: ChunkPos) -> bool {
        self.world.chunk(pos).is_some_and(|c| {
            let bushy = |id| {
                self.registry
                    .def(id)
                    .is_some_and(|d| d.finish.bushy.is_some())
            };
            c.palette().iter().any(|&id| bushy(id))
        })
    }

    /// 蓬松树叶当前的范围（区块）。
    pub fn bushy_radius(&self) -> i32 {
        self.bushy_radius
    }

    /// 蓬松树叶画到水平多少个区块以内，0 为不画（默认）；下一次 `update` 起生效。
    pub fn set_bushy(&mut self, radius: i32) {
        if self.bushy_radius != radius {
            self.bushy_radius = radius;
            self.tiered_at = ChunkPos::new(i32::MIN, 0, 0);
        }
    }

    /// 邻接的区块里，当前以粗网格显示的那些。
    fn coarse_around(&self, pos: ChunkPos) -> HashSet<ChunkPos> {
        neighbours(pos)
            .filter(|n| self.mesh_step.get(n).is_some_and(|s| *s > 1))
            .collect()
    }

    /// 让这些区块在下一次 `update` 里重建网格，方块没变但画法变了时用（如整体模型登记或撤销）。
    pub fn remesh(&mut self, chunks: impl IntoIterator<Item = ChunkPos>) {
        let loaded: Vec<_> = chunks
            .into_iter()
            .filter(|c| self.world.is_loaded(*c))
            .collect();
        self.wanting_mesh.extend(loaded);
    }

    /// 标记玩家直接编辑涉及的区块（含贴边邻区块），下次网格调度走 `Priority::Interactive`
    /// 并旁路 `max_meshing`。未显式标记的常规重建（如初始加载、LOD 切换）受 `max_meshing` 约束。
    pub fn mark_interactive(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        self.interactive_dirty.insert(c);
        let l = pos.local();
        let reach = |v: u8| match v {
            0 => -1,
            v if i32::from(v) == mw_world::CHUNK_SIZE - 1 => 1,
            _ => 0,
        };
        let (rx, ry, rz) = (reach(l.x), reach(l.y), reach(l.z));
        for dx in [0, rx] {
            for dy in [0, ry] {
                for dz in [0, rz] {
                    let n = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
                    if n != c && self.world.is_loaded(n) {
                        self.interactive_dirty.insert(n);
                    }
                }
            }
        }
    }

    /// 已经在屏上，而周围光照还没算完：等算完一次重建，不用中间结果反复重建。
    /// 还没上过屏的不等，先用估值画出来。
    fn shown_and_unsettled(&self, pos: ChunkPos) -> bool {
        let unsettled = |p| self.world.is_loaded(p) && !self.world.light_settled(p);
        self.live.contains(&pos) && (unsettled(pos) || neighbours(pos).any(unsettled))
    }

    /// `pos` 周围还有光照没算完的区块时，取它们上方直到加载顶端的区块，供网格任务估算直射天光。
    fn unlit_cover(&self, pos: ChunkPos, around: &[SharedChunk]) -> Vec<SharedChunk> {
        if around.iter().all(|p| p.lit.is_some()) {
            return Vec::new();
        }
        let top = self.center.y + self.cfg.radius_v + self.loader.hysteresis;
        (pos.y + 3..=top + 1)
            .step_by(3)
            .flat_map(|y| self.world.share_around(ChunkPos::new(pos.x, y, pos.z), 1))
            .collect()
    }

    /// 后台网格化并发上限（显式标记的玩家交互编辑可旁路）。
    pub(super) fn max_meshing(&self) -> usize {
        (self.cfg.threads * 4).clamp(4, 32)
    }

    pub(super) fn request_meshes(&mut self, out: &mut StreamUpdate) {
        self.wanting_mesh.ensure_center(self.center);
        self.wanting_mesh.extend(self.world.take_dirty());
        self.interactive_dirty
            .retain(|p| self.wanting_mesh.contains(p));
        let mut budget = self.cfg.max_snapshots;
        let time = Budget::new(SNAPSHOT_BUDGET);
        let max_meshing = self.max_meshing();
        let mut deferred = Vec::new();
        while let Some(pos) = self.wanting_mesh.pop() {
            let Some(chunk) = self.world.chunk(pos) else {
                self.interactive_dirty.remove(&pos);
                continue;
            };
            if chunk.is_empty() {
                self.interactive_dirty.remove(&pos);
                self.serial += 1;
                self.latest.insert(pos, self.serial);
                self.metrics.on_meshed(pos);
                if self.live.remove(&pos) {
                    let key = [pos.x, pos.y, pos.z];
                    // 这一帧刚收到的旧网格不能再上屏。
                    out.meshes.retain(|m| m.key != key);
                    out.removed.push(key);
                }
                continue;
            }
            let interactive = self.interactive_dirty.contains(&pos);
            if budget == 0 || (budget < self.cfg.max_snapshots && time.spent()) {
                deferred.push(pos);
                break;
            }
            if !interactive && self.meshing >= max_meshing {
                deferred.push(pos);
                if self.interactive_dirty.is_empty() {
                    break;
                }
                continue;
            }
            if !self.ready(pos) || (!interactive && self.shown_and_unsettled(pos)) {
                deferred.push(pos);
                continue;
            }
            self.interactive_dirty.remove(&pos);
            budget -= 1;
            self.serial += 1;
            let serial = self.serial;
            self.latest.insert(pos, serial);
            self.meshing += 1;
            let mut shared = self.world.share_around(pos, 1);
            let above = self.unlit_cover(pos, &shared);
            let step = step_for(
                &self.cfg.lod,
                self.center,
                pos,
                self.mesh_step.get(&pos).copied().unwrap_or(1),
            );
            self.mesh_step.insert(pos, step);
            let detail = MeshDetail {
                bushy_leaves: step == 1
                    && bushy_at(
                        self.bushy_radius,
                        self.center,
                        pos,
                        self.bushy.contains(&pos),
                    ),
            };
            if detail.bushy_leaves {
                self.bushy.insert(pos);
            } else {
                self.bushy.remove(&pos);
            }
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
            let decorator = Arc::clone(&self.mesher);
            let skirt = (step > 1).then_some(step as f32);
            // 细区块贴着粗区块时，把粗区块读作空气，朝它的边界面才会画出来。
            let coarse = if step == 1 {
                self.coarse_around(pos)
            } else {
                HashSet::new()
            };
            let prio = if interactive {
                crate::pool::Priority::Interactive
            } else {
                crate::pool::Priority::Urgent
            };
            self.pool.submit_with(prio, move || {
                mw_trace::zone!("区块.网格");
                let t = Instant::now();
                estimate_sky(&mut shared, &above, &*registry);
                let snap = Snapshot::from_shared(shared);
                let is_coarse = |c: ChunkPos| coarse.contains(&c);
                let mut m = if coarse.is_empty() {
                    mesher.mesh_detail(&snap, &*registry, pos, detail)
                } else {
                    mesher.mesh_detail(&CoarseView::new(&snap, &is_coarse), &*registry, pos, detail)
                };
                decorator.decorate(pos, &mut m);
                track(&ns, 2, t);
                let _ = tx.send(Msg::Meshed {
                    pos,
                    serial,
                    opaque: part(&m.opaque, &*slots, skirt),
                    translucent: part(&m.translucent, &*slots, None),
                });
            });
        }
        self.wanting_mesh.extend(deferred);
        let s = self.stats();
        self.metrics.record_peaks(s);
    }
}

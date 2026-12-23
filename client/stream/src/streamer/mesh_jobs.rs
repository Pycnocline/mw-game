//! 流式加载的网格后台任务：粗细层级切换与网格任务派发。

use super::budget::Budget;
use super::depth::Kind;
use super::jobs::{neighbours, track, SNAPSHOT_BUDGET};
use super::*;
use crate::convert::part;
use crate::lod::step_for;
use crate::snapshot::Snapshot;
use mw_coord::coord;
use mw_scene::voxel::lamps::lamps_in;
use mw_world::{estimate_open, estimate_sky, CoarseView, LodMesher, SharedChunk};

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
        self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
        // 视距变了要马上重新规划，不等节流的间隔。
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 运行中改竖直半径，下一次 `update` 起生效。
    pub fn set_vertical(&mut self, radius_v: i32) {
        let radius_v = radius_v.max(1);
        self.cfg.radius_v = radius_v;
        self.loader.radius_v = radius_v;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 玩家换了区块后，步长变了的区块重新网格化。
    pub(super) fn retier(&mut self) {
        if self.center == self.tiered_at {
            return;
        }
        self.tiered_at = self.center;
        self.retier_finishes();
        if self.cfg.lod.is_empty() {
            return;
        }
        let stale: Vec<(ChunkPos, i32)> = self
            .mesh_step
            .iter()
            .map(|(p, s)| (*p, self.step_at(*p), *s))
            .filter(|(_, new, old)| new != old)
            .map(|(p, new, _)| (p, new))
            .collect();
        // 先把新步长都记下：近处的先重建，那时它要看得到远一点的邻居将变成什么样，
        // 按旧的算就会留下一面朝着邻居的多余侧面，或者漏掉该有的。
        self.mesh_step.extend(stale.iter().copied());
        // 粗细切换后，贴着它的细区块要重新网格化，边界面才会跟着变。
        let fine_next_to: Vec<ChunkPos> = stale
            .iter()
            .flat_map(|(p, _)| neighbours(*p))
            .filter(|n| self.mesh_step.get(n).copied() == Some(1))
            .collect();
        self.wanting_mesh.extend(stale.into_iter().map(|(p, _)| p));
        self.wanting_mesh.extend(fine_next_to);
    }

    /// `pos` 该用的合并步长，区块每次换步长都先记进 `mesh_step`。
    fn step_at(&self, pos: ChunkPos) -> i32 {
        let current = self.mesh_step.get(&pos).copied().unwrap_or(1);
        step_for(&self.cfg.lod, self.detail_center(pos), pos, current)
    }

    /// 邻接的区块里用粗网格的那些。还没建网格的按它将用的算，并且记下来：
    /// 玩家在它建好之前走开，步长变了，[`Self::retier`] 才知道这里也要跟着重建。
    /// 空区块没有网格，不算。
    fn coarse_around(&mut self, pos: ChunkPos) -> HashSet<ChunkPos> {
        let solid = |p: &ChunkPos| self.world.chunk(*p).is_some_and(|c| !c.is_empty());
        let steps: Vec<_> = neighbours(pos)
            .filter(solid)
            .map(|p| (p, self.step_at(p)))
            .collect();
        self.mesh_step.extend(steps.iter().copied());
        steps
            .into_iter()
            .filter(|(_, step)| *step > 1)
            .map(|(p, _)| p)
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

    /// 改过方块、新光照还没算完的区块按估值画：爆炸掏出来的面不会先黑一阵。
    /// 返回其中手头还有旧亮度的，那些亮度可以再往新打开的格子传。
    fn estimate_stale(&self, parts: &mut [SharedChunk]) -> Vec<ChunkPos> {
        let mut edited = Vec::new();
        for p in parts {
            if self.waiting_light.contains(&p.pos) || self.lighting.contains_key(&p.pos) {
                p.lit = None;
                if p.light.is_some() {
                    edited.push(p.pos);
                }
            }
        }
        edited
    }

    /// `pos` 周围还有光照没算完的区块时，取它们上方直到加载顶端的区块，供网格任务估算直射天光。
    fn unlit_cover(&self, pos: ChunkPos, around: &[SharedChunk]) -> Vec<SharedChunk> {
        if around.iter().all(|p| p.lit.is_some()) {
            return Vec::new();
        }
        let top = self.center.y + coord(self.cfg.radius_v) + coord(self.loader.hysteresis);
        (pos.y + 3..=top + 1)
            .step_by(3)
            .flat_map(|y| self.world.share_around(ChunkPos::new(pos.x, y, pos.z), 1))
            .collect()
    }

    /// 后台网格化并发上限（显式标记的玩家交互编辑可旁路）。
    pub(super) fn max_meshing(&self) -> usize {
        let threads = self.cfg.threads;
        self.depth
            .limit(Kind::Mesh, threads, (threads * 4).clamp(4, 32))
    }

    pub(super) fn request_meshes(&mut self, out: &mut StreamUpdate) {
        self.wanting_mesh.ensure_center(self.focus());
        self.queue_visible_ticketed();
        self.wanting_mesh.extend(self.world.take_dirty());
        self.interactive_dirty
            .retain(|p| self.wanting_mesh.contains(p));
        let snapshots = self.depth.per_frame(self.cfg.max_snapshots);
        let mut budget = snapshots;
        let time = Budget::new(SNAPSHOT_BUDGET);
        let max_meshing = self.max_meshing();
        let mut deferred = Vec::new();
        while let Some(pos) = self.wanting_mesh.pop() {
            // 归某一批整体换上的，等那一批发完再按常规补。
            if self.groups.holds(&pos) {
                deferred.push(pos);
                continue;
            }
            let Some(chunk) = self.world.chunk(pos) else {
                self.interactive_dirty.remove(&pos);
                continue;
            };
            if !self.needs_mesh(pos) {
                self.interactive_dirty.remove(&pos);
                self.note_stale_ticket_mesh(pos);
                continue;
            }
            if chunk.is_empty() {
                self.interactive_dirty.remove(&pos);
                self.serial += 1;
                self.latest.insert(pos, self.serial);
                self.metrics.on_meshed(pos);
                if self.live.remove(&pos) {
                    let key = [pos.x, pos.y, pos.z];
                    let key64 = key.map(i64::from);
                    // 这一帧刚收到的旧网格不能再上屏。
                    out.meshes.retain(|m| m.key != key64);
                    out.removed.push(key);
                }
                continue;
            }
            let interactive = self.interactive_dirty.contains(&pos);
            if budget == 0 || (budget < snapshots && time.spent()) {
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
            self.submit_mesh(pos, interactive);
        }
        self.wanting_mesh.extend(deferred);
        let s = self.stats();
        self.metrics.record_peaks(s);
    }

    /// 给 `pos` 派一个网格任务，取此刻的世界；返回结果应带的序号。
    pub(super) fn submit_mesh(&mut self, pos: ChunkPos, interactive: bool) -> u64 {
        self.serial += 1;
        let serial = self.serial;
        self.latest.insert(pos, serial);
        self.meshing += 1;
        let mut shared = self.world.share_around(pos, 1);
        let edited = self.estimate_stale(&mut shared);
        let above = self.unlit_cover(pos, &shared);
        let step = self.step_at(pos);
        self.mesh_step.insert(pos, step);
        let detail = self.finishes.settle(self.center, pos, step);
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
            // 只有成批换上和玩家改动这类网格要传开；加载途中的不值得花这个时间。
            if interactive {
                estimate_open(&mut shared, &edited, &*registry);
            }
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
                lamps: lamps_in(&snap, pos, &*registry),
            });
        });
        serial
    }
}

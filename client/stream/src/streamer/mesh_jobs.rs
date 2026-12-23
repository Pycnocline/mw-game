//! 流式加载的网格后台任务：挑出能建的区块，派发网格任务。

use super::budget::Budget;
use super::depth::Kind;
use super::jobs::{neighbours, track, SNAPSHOT_BUDGET};
use super::light_jobs::{MIN_MISSES, MISS_BUDGET};
use super::*;
use crate::convert::part;
use crate::snapshot::Snapshot;
use mw_coord::coord;
use mw_scene::voxel::lamps::lamps_in;
use mw_world::{estimate_open, estimate_sky, CoarseView, LodMesher, SharedChunk};

impl ChunkStreamer {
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
        if !self.interactive_dirty.is_empty() {
            self.wanting_mesh.recall();
        }
        let snapshots = self.depth.per_frame(self.cfg.max_snapshots);
        let mut budget = snapshots;
        let time = Budget::new(self.depth.time_per_frame(SNAPSHOT_BUDGET));
        let scan = Budget::new(self.depth.time_per_frame(MISS_BUDGET));
        let max_meshing = self.max_meshing();
        let mut deferred = Vec::new();
        let mut unready = Vec::new();
        // 只因看得太久而停下时，下一帧从停下的地方接着看，远处能建的才不会一直轮不到。
        // 还有玩家改动排在后面时不停，要一路看到它。
        let mut resume = false;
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
                // 玩家改动的每帧都要看，不搁置。
                if interactive {
                    deferred.push(pos);
                    continue;
                }
                unready.push(pos);
                let cut = self.interactive_dirty.is_empty() && scan.spent();
                if cut && unready.len() >= MIN_MISSES {
                    resume = true;
                    break;
                }
                continue;
            }
            self.interactive_dirty.remove(&pos);
            budget -= 1;
            self.submit_mesh(pos, interactive);
        }
        unready.into_iter().for_each(|p| self.wanting_mesh.park(p));
        if !resume {
            self.wanting_mesh.recall();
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

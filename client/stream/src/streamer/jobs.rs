//! 流式加载的后台任务公共逻辑：范围判定、生成请求与结果放入世界。

use super::budget::Budget;
use super::depth::Kind;
use super::*;
use mw_coord::coord;
use std::sync::atomic::Ordering;

/// 一帧里把新区块放入世界的时间预算。
const INSERT_BUDGET: Duration = Duration::from_micros(500);
/// 一帧里复制光照和网格快照的时间预算（光照和网格各一份），按 8 毫秒一帧算，帧更长时按比例增加。
pub(super) const SNAPSHOT_BUDGET: Duration = Duration::from_micros(1000);

/// 区块由宿主送来时，每帧至多报这么多块：够凑满两批，又不至于让主线程反复空跑。
pub(super) const DEFERRED_MOST: usize = 256;

impl ChunkStreamer {
    /// 取走自上次以来改过的已加载区块的副本，供定时存档。区块仍留在世界里。
    pub fn take_modified(&mut self) -> Vec<(ChunkPos, Chunk)> {
        let list = self.world.take_modified();
        let world = &self.world;
        list.into_iter()
            .filter_map(|p| world.chunk(p).map(|c| (p, c.clone())))
            .collect()
    }

    /// 立即撤销地形、网格及在途结果。下一帧通知渲染器移除。
    pub fn revoke(&mut self, pos: ChunkPos) {
        let mut out = StreamUpdate::default();
        self.unload_with(&[pos], false, &mut out);
        self.lighting.remove(&pos);
        self.revoked.extend(out.removed);
    }

    /// 这个流要被换走（例如玩家换了维度）时调用：取走渲染器上现有的全部网格键，由调用方交给
    /// 渲染器移除。区块与在途结果保留，换回后用 [`Self::remesh_all`] 重新出网格。
    pub fn withdraw_meshes(&mut self) -> Vec<[Coord; 3]> {
        self.live.drain().map(|p| [p.x, p.y, p.z]).collect()
    }

    /// 这个流被换回来时调用：已加载的区块全部重新排队网格化，渲染器上才会重新有它们。
    pub fn remesh_all(&mut self) {
        let all: Vec<ChunkPos> = self.world.loaded().collect();
        self.wanting_mesh.extend(all);
    }

    /// 画法从高度 `y` 往上变了（如指挥视角分层切开）：够得着这个高度的已加载区块马上重建网格。
    ///
    /// 按玩家直接操作处理：不等周围光照算完，也不受后台网格化并发上限限制。
    /// 区块的网格会看上下相邻一格，所以往下多带一个区块。
    pub fn redraw_from(&mut self, y: i32) {
        let size = mw_world::CHUNK_SIZE;
        let hit: Vec<ChunkPos> = self
            .world
            .loaded()
            .filter(|c| (c.y + 2) * coord(size) > coord(y))
            .collect();
        self.interactive_dirty.extend(hit.iter().copied());
        self.wanting_mesh.extend(hit);
    }

    pub(super) fn center_block(&self) -> BlockPos {
        self.center.origin()
    }

    /// 位于加载范围内。`slack` 为卸载滞后量，加载范围本身为 0。
    pub(super) fn within(&self, p: ChunkPos, slack: i32) -> bool {
        self.within_view(p, slack) || self.watched(p, slack) || self.is_ticketed(p)
    }

    pub(super) fn desired(&self, p: ChunkPos) -> bool {
        self.within(p, self.loader.hysteresis)
    }

    /// 26 个邻居都已加载，或不会再被加载时，才算齐全。环境遮蔽和顶点光照会采样到
    /// 棱角相邻的区块，等齐了再算光照和网格，避免同一区块在加载期间反复重建。
    pub(super) fn neighbours_present(&self, p: ChunkPos) -> bool {
        self.source.deferred()
            || p.neighbors26()
                .into_iter()
                .all(|n| self.world.is_loaded(n) || !self.within(n, 0))
    }

    /// 邻居齐全，且周围没有未完成的光照任务时，才网格化。
    pub(super) fn ready(&self, p: ChunkPos) -> bool {
        self.light_busy.get(&p).is_none_or(|n| *n == 0) && self.neighbours_present(p)
    }

    /// 若加载半径发生变化，重建预排序偏移表；未变化时直接复用缓存。
    pub(super) fn refresh_load_offsets(&mut self) {
        let radii = (self.cfg.radius_h, self.cfg.radius_v);
        if self.offsets_radii != radii || self.offsets_lead != self.lead {
            self.offsets_radii = radii;
            self.offsets_lead = self.lead;
            self.load_offsets = ChunkLoader::sorted_offsets(radii.0, radii.1);
            if self.lead != [0; 3] {
                motion::sort_toward(&mut self.load_offsets, self.lead);
            }
            self.load_cursor = 0;
        }
    }

    /// 生成任务的在途上限。
    pub(super) fn max_generating(&self) -> usize {
        let (threads, base) = (self.cfg.threads, self.cfg.max_generating);
        // 区块要等宿主送来时，任务只是报个坐标，耗时说明不了什么。收请求的一方自己去重、
        // 由近到远挑，这里报少了它就凑不满一批，每帧至多到这么多块，铺世界就卡在帧率上；
        // 报多了主线程每帧白跑，所以封顶。
        if self.source.deferred() {
            (base * super::depth::MOST).min(base.max(DEFERRED_MOST))
        } else {
            self.depth.limit(Kind::Generate, threads, base)
        }
    }

    /// 沿缓存的预排序偏移表推进游标并派发生成任务，保证玩家静止时加载不中断。
    pub(super) fn request_generation_cursor(&mut self) {
        self.refresh_load_offsets();
        self.request_watched();
        let center = self.center;
        let limit = self.max_generating();
        while self.generating.len() < limit && self.load_cursor < self.load_offsets.len() {
            let [dx, dy, dz] = self.load_offsets[self.load_cursor];
            self.load_cursor += 1;
            let pos = center.offset([dx, dy, dz]);
            self.request_chunk(pos);
        }
        self.request_ticketed();
    }

    /// 派发一个区块的生成任务；已加载或在生成中的跳过。
    pub(super) fn request_chunk(&mut self, pos: ChunkPos) {
        if self.world.is_loaded(pos) || !self.generating.insert(pos) {
            return;
        }
        self.metrics.on_requested(pos);
        if self.source.deferred() {
            // 只是报个坐标，当场做完比派给工作线程便宜得多；之后收结果时再销账。
            let chunk = self.source.try_generate(pos);
            let _ = self.tx.send(Msg::Generated(pos, chunk));
            return;
        }
        if let Some(chunk) = self.clean_cache.take(pos) {
            self.arrived.push_back((pos, chunk));
            return;
        }
        let (source, tx, ns) = (
            Arc::clone(&self.source),
            self.tx.clone(),
            Arc::clone(&self.worker_ns),
        );
        self.pool
            .submit_with(crate::pool::Priority::Normal, move || {
                mw_trace::zone!("区块.生成");
                let t = Instant::now();
                let chunk = source.try_generate(pos);
                track(&ns, 0, t);
                let _ = tx.send(Msg::Generated(pos, chunk));
            });
    }

    pub(super) fn insert_arrived(&mut self) {
        let time = Budget::new(INSERT_BUDGET);
        for n in 0..self.depth.per_frame(self.cfg.max_inserts) {
            if n > 0 && time.spent() {
                break;
            }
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
}

/// 区块周围 26 个相邻区块。
pub(super) fn neighbours(p: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    (-1..=1).flat_map(move |dy| {
        (-1..=1).flat_map(move |dz| {
            (-1..=1)
                .filter(move |dx| (*dx, dy, dz) != (0, 0, 0))
                .map(move |dx| ChunkPos::new(p.x + dx, p.y + dy, p.z + dz))
        })
    })
}

pub(super) fn track(ns: &[AtomicU64; 6], kind: usize, since: Instant) {
    ns[kind].fetch_add(since.elapsed().as_nanos() as u64, Ordering::Relaxed);
    ns[kind + 3].fetch_add(1, Ordering::Relaxed);
}

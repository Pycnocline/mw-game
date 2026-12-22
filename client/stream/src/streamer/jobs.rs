//! 流式加载的后台任务公共逻辑：范围判定、生成请求与结果放入世界。

use super::*;
use std::sync::atomic::Ordering;

/// 一帧里复制光照和网格快照的时间预算（光照和网格各一份）。
pub(super) const SNAPSHOT_BUDGET: Duration = Duration::from_micros(1500);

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
        self.unload(&[pos], &mut out);
        self.lighting.remove(&pos);
        self.revoked.extend(out.removed);
    }

    /// 这个流要被换走（例如玩家换了维度）时调用：取走渲染器上现有的全部网格键，由调用方交给
    /// 渲染器移除。区块与在途结果保留，换回后用 [`Self::remesh_all`] 重新出网格。
    pub fn withdraw_meshes(&mut self) -> Vec<[i32; 3]> {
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
            .filter(|c| (c.y + 2) * size > y)
            .collect();
        self.interactive_dirty.extend(hit.iter().copied());
        self.wanting_mesh.extend(hit);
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
        let near = dx * dx + dz * dz <= rh * rh
            && (p.y - self.center.y).abs() <= self.cfg.radius_v + slack;
        near || self.watched(p, slack)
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

    /// 沿缓存的预排序偏移表推进游标并派发生成任务，保证玩家静止时加载不中断。
    pub(super) fn request_generation_cursor(&mut self) {
        self.refresh_load_offsets();
        self.request_watched();
        let center = self.center;
        while self.generating.len() < self.cfg.max_generating
            && self.load_cursor < self.load_offsets.len()
        {
            let [dx, dy, dz] = self.load_offsets[self.load_cursor];
            self.load_cursor += 1;
            let pos = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
            self.request_chunk(pos);
        }
    }

    /// 派发一个区块的生成任务；已加载或在生成中的跳过。
    pub(super) fn request_chunk(&mut self, pos: ChunkPos) {
        if self.world.is_loaded(pos) || !self.generating.insert(pos) {
            return;
        }
        self.metrics.on_requested(pos);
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

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, FaceCullMesher, Registry};

    struct EmptySrc;
    impl ChunkSource for EmptySrc {
        fn generate(&self, _pos: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }

    fn test_streamer(threads: usize, rh: i32, rv: i32) -> ChunkStreamer {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let cfg = StreamConfig {
            threads,
            radius_h: rh,
            radius_v: rv,
            max_generating: 2,
            ..StreamConfig::default()
        };
        ChunkStreamer::new(
            Arc::new(EmptySrc),
            Arc::new(reg),
            Arc::new(FaceCullMesher),
            cfg,
        )
    }

    #[test]
    fn cursor_resets_when_crossing_chunk_boundary_and_set_view() {
        let mut s = test_streamer(1, 3, 2);
        let _ = s.update(BlockPos::new(8, 8, 8));
        let advanced = s.load_cursor;
        assert!(advanced > 0);
        // 跨区块移动：游标必须归零（若生成槽位有空位则从头推进，已满则停在 0）。
        s.generating.clear();
        s.load_cursor = s.load_offsets.len();
        let _ = s.update(BlockPos::new(40, 8, 8));
        assert!(s.load_cursor > 0 && s.load_cursor <= s.cfg.max_generating);
        s.load_cursor = s.load_offsets.len();
        let _ = s.update(BlockPos::new(72, 8, 8));
        assert_eq!(s.load_cursor, 0);
        // set_view 改半径：刷新偏移表并重置游标。
        let old_len = s.load_offsets.len();
        s.load_cursor = s.load_offsets.len();
        s.set_view(5, 2);
        assert_eq!(s.view_radius(), 5);
        assert_eq!(s.load_cursor, 0);
        assert!(s.load_offsets.len() > old_len);
    }

    #[test]
    fn max_meshing_caps_non_interactive_while_interactive_bypasses() {
        let mut s = test_streamer(1, 3, 2);
        s.center = ChunkPos::new(0, 0, 0);
        let max_m = s.max_meshing();
        assert_eq!(max_m, 4);
        // 放入 5×5×5 实心区块，保证 (0,0,0) 与 (1,0,0) 的 26 邻都齐全。
        for dy in -2..=2 {
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let cp = ChunkPos::new(dx, dy, dz);
                    s.world
                        .insert_chunk(cp, Chunk::filled(mw_world::BlockId(1)));
                }
            }
        }
        // 非交互重建应严格受 max_meshing = 4 约束。
        let mut out = StreamUpdate::default();
        s.request_meshes(&mut out);
        assert!(s.meshing <= max_m, "meshing={} > max={max_m}", s.meshing);
        // 模拟已达上限：常规脏区块被挡住，显式 mark_interactive 的区块仍可旁路派发。
        s.meshing = max_m;
        let p_normal = BlockPos::new(4, 4, 4);
        let p_inter = BlockPos::new(16 + 4, 4, 4);
        s.world.set_block(p_normal, mw_world::BlockId(1));
        s.world.mark_mesh_dirty(p_normal.chunk());
        s.request_meshes(&mut out);
        assert_eq!(s.meshing, max_m);
        s.world.mark_mesh_dirty(p_inter.chunk());
        s.mark_interactive(p_inter);
        s.request_meshes(&mut out);
        assert_eq!(s.meshing, max_m + 1);
    }
}

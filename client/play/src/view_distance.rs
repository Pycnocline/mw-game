//! 运行中调整视距与模拟距离：设置页滑块落到流式加载与局部模拟范围上。

use crate::game::VoxelGame;
use mw_world::sim_range::SimRange;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

/// 桌面模拟距离默认值上限（区块）。
const DEFAULT_SIM_CHUNKS: u32 = 8;
/// 渲染距离允许时的模拟距离下限（区块）。
const MIN_SIM_CHUNKS: u32 = 4;

fn sim_bounds(view_chunks: u32) -> (u32, u32) {
    let hi = view_chunks.max(1);
    (MIN_SIM_CHUNKS.min(hi), hi)
}

impl VoxelGame {
    /// 运行中改视距（水平半径，区块）和细节距离（这个范围内用完整网格）。
    pub fn set_view_distance(&mut self, radius_h: i32, detail: i32) {
        self.dim.streamer.set_view(radius_h, detail);
    }

    /// 运行中设定模拟距离（水平半径，区块）；自动收敛到视距与服务端上限内。
    pub fn set_simulation_distance(&mut self, chunks: u32) {
        self.simulation_distance = Some(chunks.max(1));
    }

    /// 联机握手收到服务端模拟距离上限后写入；`None` 表示无外部上限（单机）。
    pub fn set_remote_sim_cap(&mut self, cap: Option<u32>) {
        self.remote_sim_cap = cap.map(|c| c.max(1));
    }

    /// 当前生效的模拟距离（水平半径，区块）。
    ///
    /// 默认 `min(view_distance, 8)`；范围收敛在 `4..=view_distance`（视距低于 4 时跟随视距），
    /// 联机时不超过服务端上限。
    pub fn simulation_distance(&self) -> u32 {
        let view = self.view_distance().max(1) as u32;
        let (lo, hi) = sim_bounds(view);
        let raw = self
            .simulation_distance
            .unwrap_or_else(|| view.min(DEFAULT_SIM_CHUNKS));
        let clamped = raw.clamp(lo, hi);
        match self.remote_sim_cap {
            Some(cap) => clamped.min(cap).max(1),
            None => clamped,
        }
    }

    /// 设置外部强制加载区块集合（预留给加载票系统，集合内区块始终参与局部模拟）。
    pub fn set_forced_sim_chunks(&mut self, chunks: BTreeSet<ChunkPos>) {
        self.dim.forced_sim_chunks = chunks;
    }

    /// 读取当前维度叠加的外部强制加载区块集合。
    pub fn forced_sim_chunks(&self) -> &BTreeSet<ChunkPos> {
        &self.dim.forced_sim_chunks
    }

    /// 当前玩家模拟范围与外部强制加载区块的并集。
    pub fn sim_range(&self) -> SimRange {
        let p = self.player.body.pos;
        let center =
            BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32).chunk();
        SimRange::new(
            vec![center],
            self.simulation_distance(),
            self.dim.forced_sim_chunks.clone(),
        )
    }

    /// 运行中改竖直加载半径（区块）。高过缺省范围的巨型结构要放大它才看得全。
    pub fn set_vertical_view(&mut self, radius_v: i32) {
        self.dim.streamer.set_vertical(radius_v);
    }

    /// 蓬松树叶画到水平多少个区块以内，0 为关。
    pub fn set_bushy_leaves(&mut self, radius: i32) {
        self.dim.streamer.set_bushy(radius);
    }

    /// 装饰草的三圈范围，见 [`mw_stream::cover_rings`]；全 0 为关。
    pub fn set_ground_cover(&mut self, rings: mw_stream::CoverRings) {
        self.dim.streamer.set_cover(rings);
    }

    /// 当前水平加载半径（区块）。
    pub fn view_distance(&self) -> i32 {
        self.dim.streamer.view_radius()
    }

    /// 玩家周围加载到多低（方块）。更低的地面没有真方块，要由远景画。
    pub fn loaded_floor(&self) -> i32 {
        let here = self.player.body.pos.y.floor() as i32;
        let layer = here.div_euclid(mw_world::CHUNK_SIZE) - self.dim.streamer.view_radii().1;
        layer * mw_world::CHUNK_SIZE
    }
}

//! 运行中调整视距：设置页的“视距”滑块落到流式加载上。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 运行中改视距（水平半径，区块）和细节距离（这个范围内用完整网格）。
    pub fn set_view_distance(&mut self, radius_h: i32, detail: i32) {
        self.dim.streamer.set_view(radius_h, detail);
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
}

//! 运行中调整视距：设置页的“视距”滑块落到流式加载上。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 运行中改视距（水平半径，区块）和细节距离（这个范围内用完整网格）。
    pub fn set_view_distance(&mut self, radius_h: i32, detail: i32) {
        self.dim.streamer.set_view(radius_h, detail);
    }

    /// 当前水平加载半径（区块）。
    pub fn view_distance(&self) -> i32 {
        self.dim.streamer.view_radius()
    }
}

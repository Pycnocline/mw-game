//! 运行中调整视距：设置页的“视距”滑块落到流式加载上。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 运行中改视距（水平半径，区块）。
    pub fn set_view_distance(&mut self, radius_h: i32) {
        self.streamer.set_view(radius_h);
    }

    /// 当前水平加载半径（区块）。
    pub fn view_distance(&self) -> i32 {
        self.streamer.view_radius()
    }
}

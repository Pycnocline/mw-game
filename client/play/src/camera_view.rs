//! 渲染用相机：第一人称原样，背后和正面视角遇墙拉近（规则见 `mw_player::render_view`）。

use crate::game::VoxelGame;
use glam::Vec3;
use mw_player::{render_view, ViewMode, WorldView};

impl VoxelGame {
    /// 返回 `(相机位置, 朝向)`。只用于画面；瞄准、挖掘、放置仍用真实眼位。
    pub fn render_view(&self, mode: ViewMode, eye: Vec3, forward: Vec3) -> (Vec3, Vec3) {
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        render_view(&view, mode, eye, forward)
    }
}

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

    /// 格内线框的盒子组（0..=1），每组单独描轮廓；整格给一个满盒。线框和裂纹按它画。
    pub fn outline_groups(&self, cell: [i32; 3]) -> Vec<Vec<([f32; 3], [f32; 3])>> {
        let at = mw_world::BlockPos::new(cell[0], cell[1], cell[2]);
        mw_world::outline_groups(self.dim.streamer.world(), &*self.registry, at).map_or_else(
            || vec![vec![([0.0; 3], [1.0; 3])]],
            |groups| {
                groups
                    .into_iter()
                    .map(|g| g.into_iter().map(|b| b.to_f32()).collect())
                    .collect()
            },
        )
    }
}

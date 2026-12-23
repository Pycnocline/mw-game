//! 渲染用相机：第一人称原样，背后和正面视角遇墙拉近（规则见 `mw_player::render_view`）。

use crate::game::VoxelGame;
use crate::spaces::Loaded;
use glam::{DVec3, Vec3};
use mw_player::{render_view, ViewMode, WorldView};
use mw_world::BlockRegistry;

impl VoxelGame {
    /// 返回 `(相机位置, 朝向)`。只用于画面；瞄准、挖掘、放置仍用真实眼位。
    pub fn render_view(&self, mode: ViewMode, eye: DVec3, forward: Vec3) -> (DVec3, Vec3) {
        let view = Loaded(WorldView::new(self.dim.streamer.world(), &*self.registry));
        let (at, way) = render_view(&view, mode, eye, forward);
        (self.camera_clear(eye, at), way)
    }

    /// 格内线框的盒子组（0..=1），每组单独描轮廓；整格给一个满盒。线框和裂纹按它画。
    pub fn outline_groups(&self, cell: [i32; 3]) -> Vec<Vec<([f32; 3], [f32; 3])>> {
        let at = mw_world::BlockPos::new(cell[0], cell[1], cell[2]);
        if let Some(whole) = self.whole_outline(at) {
            return whole;
        }
        groups(self.dim.streamer.world(), &self.registry, at)
    }
}

/// 一格的线框盒子组，见 [`VoxelGame::outline_groups`]。主世界和附着空间共用。
pub(crate) fn groups(
    world: &dyn mw_world::BlockAccess,
    registry: &mw_world::Registry,
    at: mw_world::BlockPos,
) -> Vec<Vec<([f32; 3], [f32; 3])>> {
    mw_world::outline_groups(world, registry, at).map_or_else(
        || vec![vec![([0.0; 3], [1.0; 3])]],
        |groups| {
            groups
                .into_iter()
                .map(|g| g.into_iter().map(|b| b.to_f32()).collect())
                .collect()
        },
    )
}

impl VoxelGame {
    /// 从 `origin` 沿 `dir` 看到的第一个可点方块，最远 `reach` 格。只给指挥视角这类只读用途；
    /// 挖掘和放置仍走玩家自己的准星。
    pub fn pick_far(&self, origin: Vec3, dir: Vec3, reach: f32) -> Option<[i32; 3]> {
        // 切开时切面以上看不见，射线从切面起算。
        let skip = self.cutaway().map_or(0., |top| {
            let above = origin.y - (top + 1) as f32;
            if above > 0. && dir.y < 0. {
                above / -dir.y
            } else {
                0.
            }
        });
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        mw_player::raycast(&view, origin + dir * skip, dir, reach).map(|h| h.cell.to_array())
    }

    /// `(x, z)` 这一列从 `from` 往下 `depth` 格内最高的实心方块高度；没有或还没载入为 `None`。
    pub fn surface_below(&self, x: i32, z: i32, from: i32, depth: i32) -> Option<i32> {
        let from = self.cutaway().map_or(from, |top| from.min(top));
        (from - depth..=from).rev().find(|&y| {
            self.block(mw_world::BlockPos::new(x, y, z))
                .and_then(|id| self.registry.def(id))
                .is_some_and(|d| d.solid)
        })
    }

    /// 这一格是不是指挥台。
    pub fn is_command_post(&self, cell: [i32; 3]) -> bool {
        let at = mw_world::BlockPos::new(cell[0], cell[1], cell[2]);
        let id = self.block(at);
        id.is_some() && id == self.registry.lookup(mw_command::POST_BLOCK)
    }
}

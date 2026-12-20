//! 移动玩家：截图、测试和命令把玩家放到指定位置。

use crate::VoxelGame;
use glam::Vec3;
use mw_player::Player;
use mw_player::{Camera, Hit, UseAction};
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, Face, Placement};

impl VoxelGame {
    /// 玩家的可变引用，用来改位置和视角。
    pub fn player_mut(&mut self) -> &mut Player {
        &mut self.player
    }
}

impl VoxelGame {
    /// 这次右键实际放下的方块：手里的方块按点击的面和玩家朝向选出族内的变体（贴墙的火把、
    /// 半砖、楼梯）；需要支撑的方块下方（或依附的那一侧）没有整格实心方块时放不下，返回 `None`。
    pub(crate) fn block_to_place(
        &self,
        action: Option<UseAction>,
        target: Option<Hit>,
        cam: &Camera,
        held: Option<BlockId>,
    ) -> Option<BlockId> {
        let (Some(UseAction::Place(c)), Some(hit), Some(block)) = (action, target, held) else {
            return held;
        };
        let look = Vec3::new(cam.yaw.sin(), 0.0, -cam.yaw.cos());
        let horizontal = if look.x.abs() > look.z.abs() {
            if look.x > 0.0 {
                Face::PosX
            } else {
                Face::NegX
            }
        } else if look.z > 0.0 {
            Face::PosZ
        } else {
            Face::NegZ
        };
        let n = hit.normal;
        let hit_face = Face::ALL
            .into_iter()
            .find(|f| f.axes().0 == [n.x, n.y, n.z])
            .unwrap_or(horizontal.opposite());
        let steep = cam.pitch.abs() > 1.05;
        let eye_y = cam.eye.y + cam.pitch.sin() * hit.distance;
        let ctx = Placement {
            horizontal,
            vertical: steep.then_some(if cam.pitch > 0.0 {
                Face::PosY
            } else {
                Face::NegY
            }),
            hit_face,
            hit_y: (eye_y - hit.cell.y as f32).clamp(0.0, 1.0),
        };
        let block = self.registry.placement(block, &ctx);
        let at = BlockPos::new(c.x, c.y, c.z);
        can_stand(self.dim.streamer.world(), &*self.registry, at, block).then_some(block)
    }
}

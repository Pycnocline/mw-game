//! 移动玩家：截图、测试和命令把玩家放到指定位置。

use crate::VoxelGame;
use glam::Vec3;
use mw_player::Player;
use mw_player::{Camera, Hit, UseAction};
use mw_world::{can_stand, BlockAccess, BlockId, BlockPos, BlockRegistry, Face, Placement};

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
        let ctx = self.placement_ctx(hit, cam);
        let block = self.registry.placement(block, &ctx);
        let at = BlockPos::new(c.x, c.y, c.z);
        can_stand(self.dim.streamer.world(), &*self.registry, at, block).then_some(block)
    }
    /// 点在半砖空着那半边的面上、手里是同种半砖：返回被点的格和叠成的整格。
    pub(crate) fn stack_slab(
        &self,
        hit: Option<Hit>,
        block: BlockId,
    ) -> Option<(BlockPos, BlockId)> {
        let hit = hit?;
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let n = hit.normal;
        let face = Face::ALL
            .into_iter()
            .find(|f| f.axes().0 == [n.x, n.y, n.z])?;
        let under = self.dim.streamer.world().block(at)?;
        mw_world::merge_slab(&*self.registry, under, face, block).map(|full| (at, full))
    }
    /// 放置实际改动的格：半砖叠整格时是被点的格，否则是 `at`；要占的格子碰到身体时返回 `None`。
    pub(crate) fn placed_cell(
        &self,
        hit: Option<Hit>,
        block: BlockId,
        at: BlockPos,
        overlap: impl Fn(BlockPos) -> bool,
    ) -> Option<BlockPos> {
        let cell = self.stack_slab(hit, block).map_or(at, |(cell, _)| cell);
        (!self.body_hits(cell, block, overlap)).then_some(cell)
    }
    /// 这次放置的环境：玩家朝向、命中面和点击高度，已量化到动作请求能带的精度，
    /// 这样界面选变体和 `mw-actions` 按编码选变体得到同一个方块。
    pub(crate) fn placement_ctx(&self, hit: Hit, cam: &Camera) -> Placement {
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
        let eye_y = cam.eye.y + f64::from(cam.pitch.sin() * hit.distance);
        let ctx = Placement {
            horizontal,
            vertical: steep.then_some(if cam.pitch > 0.0 {
                Face::PosY
            } else {
                Face::NegY
            }),
            hit_face,
            hit_y: (eye_y - f64::from(hit.cell.y)).clamp(0.0, 1.0) as f32,
        };
        ctx.quantized()
    }
}

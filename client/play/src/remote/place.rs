//! 联机放置的点击信息：把本机选出的放置格还原成“点哪个方块的哪一面、什么朝向”，交给服务端按同一规则选变体。

use super::RemoteClick;
use crate::game_edit::face_of;
use crate::VoxelGame;
use mw_player::{Camera, Hit};
use mw_world::{BlockId, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 放在 `at` 的 `block` 对应的点击信息。
    ///
    /// 只有主手放手持方块、且本机按放置环境选出的变体正是 `block` 时才给：服务端从手持方块和
    /// 环境编码推出变体，两边必须得到同一个方块，否则退回按名字放置。
    pub(crate) fn remote_click(
        &self,
        at: BlockPos,
        hit: Hit,
        cam: &Camera,
        held: Option<BlockId>,
        block: BlockId,
    ) -> Option<RemoteClick> {
        let ctx = self.placement_ctx(hit, cam);
        if self.registry.placement(held?, &ctx) != block {
            return None;
        }
        let face = face_of(hit.normal)?;
        let n = hit.normal.to_array();
        let cell = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        // 点在可替换的方块（草丛之类）上时放进被点的那一格：点击格取它背面的邻格。
        let click = if cell.offset(n) == at {
            cell
        } else if cell == at {
            at.offset([-n[0], -n[1], -n[2]])
        } else {
            return None;
        };
        Some(RemoteClick {
            pos: [click.x, click.y, click.z],
            face,
            look: ctx.to_code(),
        })
    }
}

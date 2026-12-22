//! 右键砂床和青铜钟：砂床登记一次开窗请求，钟敲一下。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use mw_player::FrameInput;
use mw_sandbox::casting_bed::BRONZE_BELL;
use mw_world::{BlockPos, BlockRegistry};

/// 每帧调用。潜行右键照常贴着放方块。
pub(crate) fn casting(game: &mut VoxelGame, input: &FrameInput, out: &FrameOutput) {
    let sneaking = game.player().body.crouching;
    let Some(hit) = out.target.filter(|_| input.use_pressed && !sneaking) else {
        return;
    };
    let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    if game.is_casting_bed(at) {
        game.utility.casting = Some(at);
    } else if game.block(at).is_some() && game.block(at) == game.registry().lookup(BRONZE_BELL) {
        let (n, _) = game.utility.rung;
        game.utility.rung = (n + 1, [at.x, at.y, at.z].map(|v| v as f32 + 0.5));
    }
}

impl VoxelGame {
    /// 这一局敲过几次钟，以及最近敲的那口的位置。
    pub fn bell_rung(&self) -> (u32, [f32; 3]) {
        self.utility.rung
    }
}

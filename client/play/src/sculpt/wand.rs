//! 选区权杖与远程笔刷的帧内点击钩子。

use super::{pos_msg, sculpt_err, summary_msg};
use crate::game::VoxelGame;
use mw_player::{raycast, FrameInput, FrameOutput, MiningEvent, WorldView};
use mw_world::BlockPos;

const BRUSH_REACH: f32 = 128.0;

impl VoxelGame {
    /// 处理选区权杖与笔刷按键；返回 `true` 时吞掉本帧正常放置与方块使用。
    pub(crate) fn step_sculpt_tool(
        &mut self,
        input: &FrameInput,
        out: &mut FrameOutput,
        notices: &mut Vec<String>,
    ) -> bool {
        let attack_pressed = input.attack_held && !self.sculpt_attack_was_held;
        self.sculpt_attack_was_held = input.attack_held;
        if !self.sculpt_allowed {
            return false;
        }
        let brush = self.sculpt.brush().is_some();
        if brush && input.use_pressed {
            let hit = raycast(
                &WorldView::new(self.dim.streamer.world(), &*self.registry),
                out.camera.eye,
                self.player.look.direction(),
                BRUSH_REACH,
            );
            let Some(hit) = hit else {
                return false;
            };
            let center = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            // 联机由服务端落笔，本机只发命令。
            if self.remote_edits.is_some() {
                self.send_sculpt_brush(center);
                return true;
            }
            let mut session = std::mem::take(&mut self.sculpt);
            let res = session.exec_brush(&mut super::world::GameSculptWorld::new(self), center);
            self.sculpt = session;
            notices.push(res.map(summary_msg).unwrap_or_else(sculpt_err));
            return true;
        }
        if !self.sculpt.wand_active() {
            return false;
        }
        let Some(hit) = out.target else {
            return false;
        };
        let cell = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        if attack_pressed {
            self.sculpt.set_pos1(cell);
            self.send_sculpt_pos(1, cell);
            notices.push(pos_msg("play.sculpt.pos1", cell));
        }
        if input.attack_held {
            out.mining = MiningEvent::Idle;
        }
        if input.use_pressed {
            self.sculpt.set_pos2(cell);
            self.send_sculpt_pos(2, cell);
            notices.push(pos_msg("play.sculpt.pos2", cell));
            return true;
        }
        false
    }
}

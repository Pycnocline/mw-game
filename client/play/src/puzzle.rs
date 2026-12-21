//! 宝库谜题的右键：电路导线转向、裂纹墙顶地凿开，都不是则交给实用方块（显示板、门铃）。
//! 薄适配，规则在 `mw-mod-blocks::puzzles` 与 `utility`。
//!
//! 方块状态就是编号，结果直接写本机世界并重画网格。联机时这类方块仍由服务端裁决，本机暂不预测。

use crate::creative::held_mining_tool;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_mod_blocks::puzzles::{chisel, rotate};
use mw_world::BlockPos;

fn holds_pickaxe(s: Option<&Survival<'_>>) -> bool {
    s.is_none_or(|s| {
        s.mode == Mode::Creative
            || held_mining_tool(s).is_some_and(|t| t.kind == mw_world::ToolKind::Pickaxe)
    })
}

impl VoxelGame {
    /// 玩家右键点了 `at`：是裂纹表面且手持镐（创造模式视为有）则凿开，是板面内的导线则转一下；有响应返回真。
    pub(crate) fn use_puzzle(
        &mut self,
        at: BlockPos,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let has_pickaxe = holds_pickaxe(survival);
        let reg = self.registry.clone();
        let world = self.dim.streamer.world_mut();
        if chisel(world, &*reg, at, has_pickaxe) {
            notes.push(crate::i18n::tr("play.puzzle.chiselled"));
            self.dim.streamer.mark_interactive(at);
            return true;
        }
        let Some(r) = rotate(world, &*reg, at) else {
            return self.use_utility(at, notes);
        };
        if r.solved {
            notes.push(crate::i18n::tr("play.puzzle.solved"));
        }
        // 灯的换号由世界写入自己标脏，这里只补触发点所在的网格。
        self.dim.streamer.mark_interactive(at);
        true
    }
}

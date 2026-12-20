//! 推进之前提交预测动作，等世界和背包都归还以后再处理开窗请求。

use super::VoxelUi;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;

impl VoxelUi {
    /// 推进一帧。暂停菜单打开时游戏时间不走。
    pub fn frame(&mut self, game: &mut VoxelGame, input: &FrameInput, dt: f32) -> FrameOutput {
        let dt = if self.ui.paused() { 0. } else { dt };
        self.submit_staged(game);
        let out = self.ui.with_survival(|s| game.frame_with(input, dt, s));
        self.finish_frame(game, out)
    }

    pub(crate) fn overlap<R>(
        &mut self,
        game: &mut VoxelGame,
        input: &FrameInput,
        dt: f32,
        display: impl FnOnce() -> R,
    ) -> (FrameOutput, R, mw_play::FrameTiming) {
        let dt = if self.ui.paused() { 0. } else { dt };
        self.submit_staged(game);
        let (out, result, timing) = self
            .ui
            .with_survival(|s| game.frame_with_overlapped(input, dt, s, display));
        (self.finish_frame(game, out), result, timing)
    }

    fn finish_frame(&mut self, game: &mut VoxelGame, mut out: FrameOutput) -> FrameOutput {
        #[cfg(feature = "factory")]
        if let Some(pos) = out.opened.take() {
            self.open_machine(game, pos);
        }
        #[cfg(feature = "vault")]
        self.open_requested_terminal(game, out.opened_vault.take());
        self.open_chest_or_bench(game, &mut out);
        if let Some(pos) = out.furnace.take() {
            self.open_furnace(game, pos);
        }
        #[cfg(feature = "factory")]
        if let Some(req) = out.label.take() {
            self.open_label(game, req.pos, req.tag);
        }
        out
    }
}

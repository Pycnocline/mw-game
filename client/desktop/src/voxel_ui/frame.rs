//! 推进之前提交预测动作，等世界和背包都归还以后再处理开窗请求。

use super::VoxelUi;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;

impl VoxelUi {
    /// 只有单机（含本地宿主）会因为暂停菜单停住时间。联机时世界和别人都照常走，
    /// 本人只是不再收到移动输入，重力和惯性照算。
    pub(crate) fn frozen(&self) -> bool {
        (!self.local.online || self.local.hosted) && self.ui.paused()
    }

    /// 推进一帧。单机打开暂停菜单时游戏时间不走。
    pub fn frame(&mut self, game: &mut VoxelGame, input: &FrameInput, dt: f32) -> FrameOutput {
        let dt = if self.frozen() { 0. } else { dt };
        self.submit_staged(game);
        let out = self.ui.with_survival(|s| game.frame_with(input, dt, s));
        self.finish_frame(game, out, input, dt)
    }

    pub(crate) fn overlap<R>(
        &mut self,
        game: &mut VoxelGame,
        input: &FrameInput,
        dt: f32,
        display: impl FnOnce() -> R,
    ) -> (FrameOutput, R, mw_play::FrameTiming) {
        let dt = if self.frozen() { 0. } else { dt };
        self.submit_staged(game);
        let (out, result, timing) = self
            .ui
            .with_survival(|s| game.frame_with_overlapped(input, dt, s, display));
        (self.finish_frame(game, out, input, dt), result, timing)
    }

    fn finish_frame(
        &mut self,
        game: &mut VoxelGame,
        mut out: FrameOutput,
        input: &FrameInput,
        dt: f32,
    ) -> FrameOutput {
        self.refill_held(input, dt);
        self.open_requested_casting(game);
        self.open_requested_trade(game);
        #[cfg(feature = "factory")]
        self.tick_site(game, dt);
        #[cfg(feature = "factory")]
        if input.use_pressed
            && out.target.is_none()
            && !out.vitals.dead
            && !self.ui.ui.wants_pointer()
        {
            self.open_orderer(game, &mut out.notices);
        }
        #[cfg(feature = "factory")]
        if let Some(pos) = out.opened.take() {
            if self.local.online {
                self.local.machine_request = Some(pos);
            } else if pos == mw_play::POUCH || game.is_frequency_chest(pos) {
                self.local_frequency(game, pos, true);
            } else if !self.open_structure(game, pos) {
                self.open_machine(game, pos);
            }
        }
        #[cfg(feature = "vault")]
        self.open_requested_terminal(game, out.opened_vault.take(), &mut out.notices);
        self.open_chest_or_bench(game, &mut out);
        if let Some(pos) = out.furnace.take() {
            if self.local.online {
                // 联机熔炉与箱子同一条路：登记请求，宿主查询服务端内容，到了再开窗。
                self.local.chest_request = Some(pos);
            } else {
                self.open_furnace(game, pos);
            }
        }
        #[cfg(feature = "factory")]
        if let Some(target) = out.cover.take() {
            self.open_cover(game, target);
        }
        #[cfg(feature = "factory")]
        if let Some(pos) = out.sorter.take() {
            if self.local.online {
                // 联机与机器窗口同一条路：向服务端查询，内容到了再开名单页。
                self.local.machine_request = Some(pos);
            } else {
                self.open_sorter(game, pos);
            }
        }
        #[cfg(feature = "factory")]
        if let Some(pos) = out.tank.take() {
            if self.local.online {
                // 联机与机器窗口同一条路：向服务端查询，内容到了再开储罐页。
                self.local.machine_request = Some(pos);
            } else {
                self.open_tank(game, pos);
            }
        }
        #[cfg(feature = "factory")]
        if let Some(req) = out.label.take() {
            self.open_label(game, req.pos, req.tag);
        }
        out
    }
}

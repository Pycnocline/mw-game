//! 界面动作的执行：窗口开关、存档退出，以及各玩法窗口提交的操作。

use super::{Instant, Play};
use mw_ui::UiAction;
use winit::event_loop::ActiveEventLoop;

impl Play {
    /// 界面打开时释放鼠标，关闭后重新捕获；设置落盘；退出前存档。
    pub(super) fn ui_action(&mut self, events: &ActiveEventLoop, action: UiAction) {
        #[cfg(feature = "vault")]
        self.vui.vault_action(&mut self.game, &action);
        match action {
            UiAction::Opened => self.sync_cursor(),
            UiAction::Closed => {
                self.last = Instant::now();
                self.sync_cursor();
                self.save_settings_now();
            }
            UiAction::Dispose { recover } => self.vui.apply_disposal(&mut self.game, recover),
            UiAction::Casting(cmd) => self.vui.apply_casting(&mut self.game, cmd),
            UiAction::RunAction(id) => self.run_action(&id),
            UiAction::WheelChanged(_) => self.save_settings_now(),
            UiAction::SaveGame => self.save(),
            UiAction::QuitToTitle => {
                self.save_on_exit();
                self.leave = true;
            }
            UiAction::OpenPerfTest => {
                self.save_settings_now();
                self.save_on_exit();
                self.leave = true;
                self.perf = true;
            }
            UiAction::ExitGame => {
                self.save_on_exit();
                events.exit();
            }
            #[cfg(feature = "factory")]
            UiAction::ApplyTag(c) => {
                let note = self.vui.apply_tag(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyTag(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyLists(c) => {
                let note = self.vui.apply_lists(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyLists(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyForm(c) => {
                let note = self.vui.apply_form(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyForm(_) => {}
            UiAction::SitePress(i) if self.vui.trading() => self.vui.trade(&mut self.game, i),
            #[cfg(feature = "factory")]
            UiAction::SitePress(i) => {
                if let Some(note) = self.vui.press_site(&mut self.game, i) {
                    self.push_notice(note);
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::SitePress(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyRoute(c) => {
                let note = self.vui.apply_route(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyRoute(_) => {}
            #[cfg(feature = "factory")]
            UiAction::Frequency { pos, spec } => {
                if !self.vui.apply_frequency(&mut self.game, pos, spec) {
                    self.push_notice(mw_ui::i18n::tr("ui.freq.failed"));
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::Frequency { .. } => {}
            // 库网终端的动作在 `VoxelUi::vault_action` 里处理。
            UiAction::VaultQuery(_)
            | UiAction::VaultTake { .. }
            | UiAction::VaultPut { .. }
            | UiAction::VaultPutCursor { .. }
            | UiAction::VaultPattern(_)
            | UiAction::VaultCraft { .. }
            | UiAction::PatternEdit(_)
            | UiAction::PatternWrite(_)
            | UiAction::PatternTake { .. }
            | UiAction::PatternPut { .. }
            | UiAction::OrderOpen { .. }
            | UiAction::OrderJobs
            | UiAction::OrderPlan { .. }
            | UiAction::OrderKeep { .. }
            | UiAction::OrderStart { .. }
            | UiAction::OrderCancel { .. }
            | UiAction::DriveEject { .. }
            | UiAction::DriveInsert { .. }
            | UiAction::CabinetClick { .. } => {}
            UiAction::SettingsChanged(_) => self.apply_settings(),
            #[cfg(feature = "lab")]
            UiAction::ToggleLab(row, on) => {
                crate::lab::toggle(row, on, &mut self.gpu, &self.game);
                self.vui.ui.ui.set_lab(crate::lab::rows());
                self.apply_quality();
            }
            #[cfg(not(feature = "lab"))]
            UiAction::ToggleLab(..) => {}
            #[cfg(feature = "lab")]
            UiAction::LabBench => {
                let size = self.window.inner_size();
                match crate::lab::bench::launch([size.width, size.height]) {
                    Ok(()) => {
                        self.save_on_exit();
                        events.exit();
                    }
                    Err(e) => self.push_notice(e),
                }
            }
            #[cfg(not(feature = "lab"))]
            UiAction::LabBench => {}
            // 单机里经窗口动作丢出的那一堆已经排了 `Throw` 请求，不再直接丢一次；
            // 联机时物品在服务端，丢出由 `Throw` 命令完成，本机不生成掉落。
            UiAction::Drop(stack) => {
                if self.net.is_none() && !self.vui.swallow_drop(stack) {
                    self.game.throw_stack(stack)
                }
            }
        }
    }

    /// 实验版每帧要做的事：记正常运行，响应 F3+Y 把超分对比切到下一项。
    #[cfg(feature = "lab")]
    pub(super) fn serve_lab(&mut self) {
        crate::lab::frame(&mut self.vui.ui.ui);
        if std::mem::take(&mut self.overlay.upscale_next)
            && crate::lab::next_upscaler(&mut self.gpu, &self.game)
        {
            self.vui.ui.ui.set_lab(crate::lab::rows());
            self.apply_quality();
        }
    }
}

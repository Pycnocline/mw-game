//! 体素局里的生死：死亡记录、重生按键。

use super::Play;
use mw_play::FrameOutput;
use std::time::{Duration, Instant};
use winit::keyboard::KeyCode as Key;

impl Play {
    pub(super) fn push_notice(&mut self, msg: String) {
        self.notices.push(msg, Instant::now());
    }

    pub(super) fn push_notice_for(&mut self, msg: String, duration: Duration) {
        crate::agent::record_event(self.game.global_time_ms(), "notice", msg.clone());
        self.notices.push_for(msg, duration, Instant::now());
    }

    pub(super) fn set_notice(&mut self, msg: String) {
        self.push_notice_for(msg, Duration::from_secs(6));
    }

    /// 每帧：刚死就交给叠加界面记录，并推进音效。
    pub(super) fn on_life(&mut self, out: &FrameOutput, dt: f32) {
        // 自动存档由本端统一触发，世界和玩家状态同一时刻写盘；联机模式跳过本地存档。
        if out.autosave_due && self.net.is_none() {
            self.save_auto();
        }
        self.overlay.sfx.update(&self.game, out, dt);
        if let Some(msg) = self.overlay.sfx.take_notice() {
            self.push_notice_for(msg, Duration::from_secs(4));
        }
        for (name, at) in self.game.take_archive_marks() {
            self.overlay.on_archive_mark(&name, at);
        }
        if let Some(death) = out.died.as_ref() {
            crate::agent::record_event(self.game.global_time_ms(), "death", format!("{death:?}"));
            self.vui.ui.close_for_death();
            self.overlay.on_death(death);
            self.sync_cursor();
        }
    }

    /// 播放本帧积累的界面音效并处理界面动作队列。
    pub(super) fn finish_ui_frame(&mut self, events: &winit::event_loop::ActiveEventLoop) {
        self.overlay.sfx.play_ui_sounds(self.vui.ui.take_sounds());
        for action in self.vui.take_actions() {
            self.ui_action(events, action);
        }
    }

    /// 死着时 Enter 或空格重生。返回是否用掉了这次按键。
    pub(super) fn respawn_key(&mut self, k: Key, repeat: bool) -> bool {
        if !self.game.vitals_view().dead {
            return false;
        }
        if self.overlay.captures() || !matches!(k, Key::Enter | Key::NumpadEnter | Key::Space) {
            return false;
        }
        // 联机：请求交给服务端，死亡画面等回执再收；单机本机重生。
        if self.net.is_some() {
            if !repeat {
                self.game.request_remote_respawn();
            }
        } else if !repeat && self.game.respawn() {
            self.overlay.on_respawn();
            self.sync_cursor();
        }
        true
    }
}

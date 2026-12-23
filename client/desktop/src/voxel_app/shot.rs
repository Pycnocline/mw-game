//! 截图：F2（可改键）把当前帧（含界面）复制出来，后台写成 PNG，聊天栏提示路径。画面不重渲染，主线程不等待。

use super::Play;
use crate::gpu_bench::live::{Event, Scene};
use mw_chat::Kind;
use std::path::PathBuf;

impl Play {
    /// 本帧要截图就返回新路径。创建目录失败时在聊天栏报错并放弃。
    pub(super) fn shot_path(&mut self) -> Option<PathBuf> {
        if let Some(path) = self.overlay.gpu_export.take_shot() {
            return Some(path);
        }
        if let Some(path) = crate::agent::take_shot_for_draw() {
            return Some(path);
        }
        if !std::mem::take(&mut self.shot) {
            return None;
        }
        match crate::storage::screenshot_path() {
            Ok(p) => Some(p),
            Err(e) => {
                self.overlay.say(Kind::Error, e);
                None
            }
        }
    }

    /// F3+P 的显卡报告：每画完一帧推进一步，开始和结束各在聊天栏说一句。
    pub(super) fn export_gpu(&mut self) {
        let (game, settings) = (&self.game, &self.vui.ui.ui.settings);
        let (time, size) = (self.gpu.time_of_day, self.window.inner_size());
        let scene = || {
            let player = game.player();
            let (at, look) = (player.body.pos, &player.look);
            Scene {
                size: size.into(),
                scale: f32::from(settings.upscale.scale()) / 100.,
                glow: settings.glow,
                radius: game.view_distance(),
                place: format!(
                    "坐标 {:.1} {:.1} {:.1}，水平角 {:.0}°，俯仰 {:.2}，一天的 {:.0}%，超分{}",
                    at.x,
                    at.y,
                    at.z,
                    look.yaw.to_degrees(),
                    look.pitch,
                    time * 100.,
                    if settings.upscale.temporal() {
                        "开"
                    } else {
                        "关"
                    },
                ),
            }
        };
        let (kind, text) = match self.overlay.gpu_export.after_draw(&mut self.gpu, scene) {
            None => return,
            Some(Event::Started) => (Kind::System, mw_ui::i18n::tr("desk.gpu_export.started")),
            Some(Event::Saved(dir)) => {
                let path = dir.display().to_string();
                let text = mw_ui::i18n::tr_args("desk.gpu_export.saved", &[("path", &path)]);
                (Kind::System, text)
            }
            Some(Event::Failed(e)) => {
                let text = mw_ui::i18n::tr_args("desk.gpu_export.failed", &[("error", &e)]);
                (Kind::Error, text)
            }
        };
        self.overlay.say(kind, text);
    }

    /// 把已经写完或失败的截图告诉玩家。每帧调一次，不等显卡也不等磁盘；
    /// 失败只在聊天栏说一句，游戏照常。
    pub(super) fn report_shots(&mut self) {
        for (path, result) in self.gpu.take_shots() {
            if crate::agent::finish_shot(&path, &result) {
                continue;
            }
            match result {
                Ok(()) => {
                    let text = mw_ui::i18n::tr_args(
                        "desk.shot.saved",
                        &[("path", &path.display().to_string())],
                    );
                    self.overlay.say(Kind::System, text);
                }
                Err(e) => {
                    let text =
                        mw_ui::i18n::tr_args("desk.shot.failed", &[("error", &e.to_string())]);
                    self.overlay.say(Kind::Error, text);
                }
            }
        }
    }
}

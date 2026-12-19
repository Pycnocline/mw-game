//! 截图：F2（可改键）把当前帧（含界面）复制出来，后台写成 PNG，聊天栏提示路径。画面不重渲染，主线程不等待。

use super::Play;
use mw_chat::Kind;
use std::path::PathBuf;

impl Play {
    /// 本帧要截图就返回新路径。创建目录失败时在聊天栏报错并放弃。
    pub(super) fn shot_path(&mut self) -> Option<PathBuf> {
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

    /// 把已经写完或失败的截图告诉玩家。每帧调一次，不等显卡也不等磁盘；
    /// 失败只在聊天栏说一句，游戏照常。
    pub(super) fn report_shots(&mut self) {
        for (path, result) in self.gpu.take_shots() {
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

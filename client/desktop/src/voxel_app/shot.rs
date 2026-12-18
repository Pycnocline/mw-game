//! 截图：F2（可改键）下一帧把整个画面（含界面）存成 PNG，聊天栏提示路径。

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

    /// 截图画完后在聊天栏说明结果。
    pub(super) fn shot_done(&mut self, path: &std::path::Path, ok: bool) {
        if ok {
            let text = format!("截图已保存：{}", path.display());
            self.overlay.say(Kind::System, text);
        }
    }
}

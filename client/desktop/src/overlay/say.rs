//! 游戏其他部分往聊天栏写一行系统消息。

use super::Overlay;
use mw_chat::Kind;

impl Overlay {
    pub fn say(&mut self, kind: Kind, text: impl Into<String>) {
        self.chat.say(kind, text, self.now);
    }
}

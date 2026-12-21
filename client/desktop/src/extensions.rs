//! 客户端装配扩展按键动作的唯一位置。

use mw_keymap::Extensions;

/// 玩法包在这里登记动作、菜单项和订阅，写法见 `crates/mw-keymap/README.md`。
/// 目前没有包登记动作。
pub fn build() -> Extensions {
    Extensions::default()
}

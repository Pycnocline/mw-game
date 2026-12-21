//! 容器窗口的浅灰像素风：同一套界面代码，画到打开了 `light` 的 [`DrawList`]
//! 上时，把主题色换成浅色版本。菜单等深色界面不打开它。

use crate::draw::Color;
use crate::pixel::{RAISED, SUNKEN};
use crate::theme::*;

/// 浅灰底上的正文与次要文字。
pub const INK: Color = Color::rgb(0x2b2e35);
pub const INK_DIM: Color = Color::rgb(0x565a63);
pub const BAD_INK: Color = Color::rgb(0xa8231f);
pub const GOOD_INK: Color = Color::rgb(0x25662f);
/// 条带、未选中页签一类的次级底色。
pub const BAND: Color = Color::rgb(0x9a9da5);
pub const SLOT_LIT: Color = Color::rgb(0xbfc2ca);

pub(crate) fn text(c: Color) -> Color {
    match c {
        TEXT => INK,
        TEXT_DIM => INK_DIM,
        ACCENT | ACCENT_DIM => INK,
        CYAN => INK,
        WARN => BAD_INK,
        GOOD => GOOD_INK,
        other => other,
    }
}

pub(crate) fn fill(c: Color) -> Color {
    match c {
        PANEL | STEEL => RAISED.fill,
        SLOT | WELL => SUNKEN.fill,
        SLOT_HOVER | WELL_HOVER => SLOT_LIT,
        STEEL_DARK | PANEL_LIGHT => BAND,
        other => other,
    }
}

pub(crate) fn frame(c: Color) -> Color {
    match c {
        PANEL_EDGE | STEEL_DARK => Color::rgb(0x44474f),
        PANEL_LIGHT | STEEL_LIGHT => Color::rgb(0x6d7078),
        CYAN_DIM => RAISED.light,
        other => other,
    }
}

//! 界面自有配色：深青灰面板、暖铜强调色，像炉边的工作台。

use crate::draw::Color;

pub const PANEL: Color = Color::rgb(0x1d2830);
pub const PANEL_EDGE: Color = Color::rgb(0x0e1418);
pub const PANEL_LIGHT: Color = Color::rgb(0x34454f);
pub const SLOT: Color = Color::rgb(0x121b21);
pub const SLOT_HOVER: Color = Color::rgb(0x2a3b46);
pub const ACCENT: Color = Color::rgb(0xe0883a);
pub const ACCENT_DIM: Color = Color::rgb(0x8f5524);
pub const TEXT: Color = Color::rgb(0xe9e4d8);
pub const TEXT_DIM: Color = Color::rgb(0x8d9aa2);
pub const WARN: Color = Color::rgb(0xd9534f);
pub const GOOD: Color = Color::rgb(0x6cbf7a);
pub const ENERGY: Color = Color::rgb(0xe8c43a);
pub const SCRIM: Color = Color(0, 0, 0, 140);
/// 悬停提示框底色：深青灰高不透明，与主面板和暖铜边框一致。
pub const TIP_BG: Color = Color(0x14, 0x1c, 0x22, 242);

/// 格子边长与间距，逻辑像素。
pub const SLOT_SIZE: f32 = 36.0;
pub const SLOT_GAP: f32 = 3.0;
pub const PAD: f32 = 10.0;
pub const TEXT_SIZE: f32 = 12.0;
pub const TITLE_SIZE: f32 = 14.0;

/// 存储网络窗口的金属外壳：深灰钢板、亮边、铜橙描线、青色发光。
pub const STEEL: Color = Color::rgb(0x2a2c33);
pub const STEEL_DARK: Color = Color::rgb(0x121317);
pub const STEEL_LIGHT: Color = Color::rgb(0x4d505b);
pub const WELL: Color = Color::rgb(0x1b1a22);
pub const WELL_HOVER: Color = Color::rgb(0x2c2a38);
pub const CYAN: Color = Color::rgb(0x35d8e8);
pub const CYAN_DIM: Color = Color::rgb(0x1c7e8a);
/// 金属面板上的黄铜铭牌配色。
pub const PLATE: Color = Color::rgb(0x6e5f39);
pub const PLATE_EDGE: Color = Color::rgb(0xc9b878);
pub const PLATE_TEXT: Color = Color::rgb(0xf4ecd0);

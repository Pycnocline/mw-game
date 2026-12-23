//! 告示板、地毯、桌子与椅子。

use mw_coord::Coord;
use std::collections::BTreeMap;

/// 地毯的 8 种颜色，按登记册顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Color8 {
    /// 白。
    White,
    /// 黑。
    Black,
    /// 红。
    Red,
    /// 橙。
    Orange,
    /// 黄。
    Yellow,
    /// 绿。
    Green,
    /// 蓝。
    Blue,
    /// 紫。
    Purple,
}

impl Color8 {
    /// 全部 8 色。
    pub const ALL: [Color8; 8] = [
        Color8::White,
        Color8::Black,
        Color8::Red,
        Color8::Orange,
        Color8::Yellow,
        Color8::Green,
        Color8::Blue,
        Color8::Purple,
    ];

    /// 地毯的登记册标识，如 `base:carpet_red`。
    pub fn carpet_key(self) -> &'static str {
        match self {
            Color8::White => "base:carpet_white",
            Color8::Black => "base:carpet_black",
            Color8::Red => "base:carpet_red",
            Color8::Orange => "base:carpet_orange",
            Color8::Yellow => "base:carpet_yellow",
            Color8::Green => "base:carpet_green",
            Color8::Blue => "base:carpet_blue",
            Color8::Purple => "base:carpet_purple",
        }
    }

    /// 由地毯标识反查颜色。
    pub fn from_carpet_key(key: &str) -> Option<Color8> {
        Self::ALL.into_iter().find(|c| c.carpet_key() == key)
    }
}

/// 地毯不影响碰撞：任何生物都可穿行。
pub const CARPET_SOLID: bool = false;

/// 椅子的坐下结果：只给出坐姿，重生点不变。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    /// 坐下后玩家所在格。
    pub cell: (Coord, Coord, Coord),
}

/// 坐在椅子上：返回坐姿，不改变传入的重生点。
pub fn sit(
    chair: (Coord, Coord, Coord),
    spawn: (Coord, Coord, Coord),
) -> (Seat, (Coord, Coord, Coord)) {
    (Seat { cell: chair }, spawn)
}

/// 桌子台面可放的小物件数；说明列没有给出数量，这里不设上限，由接线侧决定。
pub const TABLE_ITEM_LIMIT: Option<usize> = None;

/// 告示板可绑定设备所需的最低设备档位（I2）。
pub const BIND_MIN_TIER: u8 = 2;

/// 告示板绑定失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindError {
    /// 设备档位低于 I2。
    TierTooLow,
}

/// 设备状态摘要：由接线侧从设备读出，规则只负责排版。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusSummary {
    /// 设备名称。
    pub name: String,
    /// 状态键值，按键名排序显示。
    pub fields: BTreeMap<String, String>,
}

/// 告示板：多行文字；I2 起可绑定一台设备，在文字下方显示它的状态摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoticeBoard {
    lines: Vec<String>,
    bound: Option<u64>,
}

impl NoticeBoard {
    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:notice_board";

    /// 空告示板。
    pub fn new() -> Self {
        Self::default()
    }

    /// 整体写入文字，按换行拆成多行。
    pub fn set_text(&mut self, text: &str) {
        self.lines = text.split('\n').map(str::to_owned).collect();
    }

    /// 文字各行。
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// 绑定一台设备；设备档位低于 I2 时拒绝，原绑定不变。
    pub fn bind(&mut self, device: u64, device_tier: u8) -> Result<(), BindError> {
        if device_tier < BIND_MIN_TIER {
            return Err(BindError::TierTooLow);
        }
        self.bound = Some(device);
        Ok(())
    }

    /// 解除绑定。
    pub fn unbind(&mut self) {
        self.bound = None;
    }

    /// 当前绑定的设备。
    pub fn bound(&self) -> Option<u64> {
        self.bound
    }

    /// 排出显示的全部行：先文字，已绑定且给出摘要时再追加摘要。
    pub fn render(&self, status: Option<&StatusSummary>) -> Vec<String> {
        let mut out = self.lines.clone();
        if let (Some(_), Some(s)) = (self.bound, status) {
            out.push(s.name.clone());
            out.extend(s.fields.iter().map(|(k, v)| format!("{k}: {v}")));
        }
        out
    }
}

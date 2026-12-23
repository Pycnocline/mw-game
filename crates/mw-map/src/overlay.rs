//! 只读地图叠加标记：宿主把勘探、领地等玩法包的只读快照投影到此结构，
//! 让 `mw-map` 保持零依赖且不认识任何具体玩法包。

use mw_coord::Coord;

/// 叠加标记的通用视觉类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerKind {
    /// 矿床位置。
    Deposit,
    /// 地下流体田。
    FluidField,
    /// 遗迹或地表建筑点。
    Ruin,
    /// 领地范围或锚点。
    Claim,
    /// 自定义扩展类别。
    Custom,
}

/// 由宿主投影到地图上的只读标记点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayMarker {
    /// 标记类别。
    pub kind: MarkerKind,
    /// 方块坐标 `[x, y, z]`。
    pub pos: [Coord; 3],
    /// 显示颜色（RGB）。
    pub color: [u8; 3],
    /// 可选短标签。
    pub label: String,
}

impl OverlayMarker {
    /// 构造一个只读叠加标记。
    pub fn new(
        kind: MarkerKind,
        pos: [Coord; 3],
        color: [u8; 3],
        label: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            pos,
            color,
            label: label.into(),
        }
    }
}

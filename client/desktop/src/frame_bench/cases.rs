//! 基准的几组画面：相机怎么动、屏幕上有什么界面。

/// 相机与区块的变化方式。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Motion {
    /// 完全不动。
    Still,
    /// 原地转头，每帧半度。
    Turn,
    /// 向前走并缓慢转头，每帧 0.1 格。
    Walk,
    /// 不动，每帧重传一个区块（周围有设备在改方块）。
    Edit,
}

/// 屏幕上的界面。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Panel {
    /// 快捷栏、小地图、时钟、坐标，内容不变。
    Idle,
    /// 同上，坐标和朝向每帧都在变。
    Moving,
    /// 打开 F3 调试面板，坐标每帧在变。
    Debug,
    /// 背包加常驻查询栏。
    Inventory,
}

pub(super) const CASES: [(&str, Motion, Panel); 7] = [
    ("still-idle", Motion::Still, Panel::Idle),
    ("turn-moving", Motion::Turn, Panel::Moving),
    ("walk-moving", Motion::Walk, Panel::Moving),
    ("edit-idle", Motion::Edit, Panel::Idle),
    ("walk-debug", Motion::Walk, Panel::Debug),
    ("still-inventory", Motion::Still, Panel::Inventory),
    ("walk-inventory", Motion::Walk, Panel::Inventory),
];

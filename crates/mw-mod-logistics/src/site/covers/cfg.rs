//! 面件的设置类型与常量。

use mw_logistics::logistics_machine_covers::MeterMode;

/// 一个格子有六个面：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
pub const FACES: u8 = 6;
/// 一个推送件的白名单最多几项。
pub const WHITELIST_MAX: usize = 9;

pub(super) const STEP: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 信号件读宿主的什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalSource {
    /// 库存占容量的比例：箱子看总数，机器看最满的一格产物，储罐看液量。
    Stock,
    /// 机器第一批的进度。
    Progress,
    /// 机器是否正在运转，是则 15。
    Working,
}

/// 一个面件的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverCfg {
    /// 推送件：级别 0 至 3，从机器推出或从邻格拉入，只放行 `keys`（空表示不限）。
    Push {
        /// 级别。
        tier: u8,
        /// 从邻格拉入。
        pull: bool,
        /// 放行的物品编号。
        keys: Vec<u32>,
        /// 规则原文。有它时 `keys` 是宿主按规则判定出的物品，没有项数上限，空表示什么都不搬。
        rule: Option<String>,
    },
    /// 定量件：对一种物品按模式搬运。
    Meter {
        /// 从邻格拉入。
        pull: bool,
        /// 物品编号。
        item: u32,
        /// 模式与件数。
        mode: MeterMode,
    },
    /// 泵件：搬液体，级别决定速率。
    Pump {
        /// 级别。
        tier: u8,
        /// 从邻格拉入。
        pull: bool,
    },
    /// 信号件：读宿主，给出 0 至 15 的强度。
    Signal(SignalSource),
    /// 开关件：同一格的信号强度达到阈值，宿主机器和同格的搬运件才工作。
    Switch(u8),
    /// 读数件：只给界面看宿主里有多少，不搬东西也不出信号。
    Readout,
}

/// 设置被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverError {
    /// 面序号不在 0 至 5。
    BadFace,
    /// 级别高于 3。
    BadTier,
    /// 白名单项数超过上限。
    TooMany,
    /// 定量件的数不合规则。
    BadMeter,
    /// 开关件阈值高于 15。
    BadThreshold,
}

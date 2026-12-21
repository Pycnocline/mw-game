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

/// 一个推送件的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverCfg {
    /// 级别 0 至 3。
    pub tier: u8,
    /// 从机器推出，或从邻格拉入。
    pub pull: bool,
    /// 放行的物品编号；空表示不限。
    pub keys: Vec<u32>,
    /// 定量件：对哪种物品、按什么模式；有它时本件是定量件，级别与白名单不起作用。
    pub meter: Option<(u32, MeterMode)>,
    /// 泵件：搬液体而不是物品，级别决定速率，白名单与定量不起作用。
    pub pump: bool,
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
}

//! 大型设备运转时远远就看得到的景象：只有数据，由宿主算出、随区块下发，客户端照着画。

use crate::BlockPos;

/// 景象的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpectacleKind {
    /// 点着的恒星熔炉，`at` 是炉心。
    StarForge,
    /// 堆芯水池透上来的蓝光，`at` 是水面那一格，没有水时是格架上面一格。
    PoolGlow,
    /// 冷却塔冒的白汽，`at` 是汽口中间那一格。
    Plume,
}

/// 一处景象。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spectacle {
    /// 种类。
    pub kind: SpectacleKind,
    /// 位置，含义见 [`SpectacleKind`]。
    pub at: BlockPos,
    /// 半径（格）；恒星熔炉大小固定，填 0。
    pub radius: u8,
    /// 强弱，千分之几。0 表示东西在、但没有在运转。
    pub permille: u16,
}

impl Spectacle {
    /// 炉心在 `at`、正点着的恒星熔炉。
    pub fn star_forge(at: BlockPos) -> Self {
        Self {
            kind: SpectacleKind::StarForge,
            at,
            radius: 0,
            permille: 1000,
        }
    }
}

//! 无线接入点：覆盖按三维直线距离的平方比较，不开方。

use crate::federation::NetId;
use crate::Cell;

/// 基础覆盖半径，格。
pub const BASE_RADIUS: i64 = 16;
/// 每个增程件加的半径。
pub const BOOST_RADIUS: i64 = 8;
/// 最多 4 个增程件，最大半径 48 格。
pub const MAX_BOOSTERS: u8 = 4;

/// 区域编号。接入点与玩家分属不同区域时即使只隔一格也不覆盖。
pub type Area = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessPoint {
    pub net: NetId,
    pub area: Area,
    pub at: Cell,
    pub boosters: u8,
    /// 占通道设备，通道不足或离线时不提供覆盖。
    pub online: bool,
}

impl AccessPoint {
    pub fn radius(&self) -> i64 {
        BASE_RADIUS + BOOST_RADIUS * i64::from(self.boosters.min(MAX_BOOSTERS))
    }

    pub fn covers(&self, area: Area, pos: Cell) -> bool {
        if !self.online || self.area != area {
            return false;
        }
        let d: i64 = (0..3)
            .map(|i| (i64::from(pos[i]) - i64::from(self.at[i])).pow(2))
            .sum();
        d <= self.radius() * self.radius()
    }
}

/// 玩家是否在某张网络任一在线接入点的覆盖内。
pub fn covered(points: &[AccessPoint], net: NetId, area: Area, pos: Cell) -> bool {
    points
        .iter()
        .filter(|p| p.net == net)
        .any(|p| p.covers(area, pos))
}

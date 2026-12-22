//! 随身终端：手持它在无线接入点附近右键，就打开那张网络的终端。
//!
//! 接入点本身按终端算，占一条通道；覆盖半径取 `mw_vault` 的基础值。绑定、电量和
//! 增程件还没接。

use mw_vault::wireless::BASE_RADIUS;
use mw_world::BlockPos;

/// 随身终端的物品键。
pub const POCKET_ITEM: &str = "vault_tool_pocket";
/// 无线接入点的方块名。
pub const POINT_BLOCK: &str = "base:vault_wireless_point";

/// 离接入点 `point` 最远能用到的格距。
pub const POCKET_RADIUS: i32 = BASE_RADIUS as i32;

/// 站在 `feet` 这一格能否用到 `point` 处的接入点。
pub fn in_reach_of_point(point: BlockPos, feet: BlockPos) -> bool {
    distance_squared(point, feet) <= BASE_RADIUS * BASE_RADIUS
}

/// 两格之间直线距离的平方。
pub fn distance_squared(a: BlockPos, b: BlockPos) -> i64 {
    let d = |a: i32, b: i32| (i64::from(a) - i64::from(b)).pow(2);
    d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
}

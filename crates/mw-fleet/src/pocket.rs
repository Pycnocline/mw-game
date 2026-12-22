//! 载具上的箱子和熔炉记在哪。
//!
//! 箱子表和熔炉表按世界坐标记内容。载具上的格子不在世界里，这里给每一格配一个固定的、
//! 世界永远不会载入的远处坐标，叫“口袋”。单机和服务端用同一套，窗口和命令也用它指明是哪一格。
use mw_space_store::SpaceKey;
use mw_world::BlockPos;

/// 每个空间在水平方向占多宽，等于空间坐标的全部取值范围。
const WIDE: i32 = 1 << 16;
/// 口袋所在的高度，远超世界能载入的范围。
const HIGH: i32 = 1 << 30;
/// 横着排多少个空间后换一行。
const ROW: u32 = 1 << 15;

/// 内容和位置绑在一起、还不能跟着走的箱子：换算抽屉要按方块重装规则，工程仓的机队认它的位置。
pub const PINNED: [&str; 2] = ["base:drawer_convert", "base:work_depot"];

/// 空间里一格对应的口袋。
#[must_use]
pub fn pocket(key: SpaceKey, cell: BlockPos) -> BlockPos {
    let side = |n: u32| (n as i32 - (ROW / 2) as i32) * WIDE;
    BlockPos::new(
        side(key.0 % ROW) + cell.x,
        HIGH + cell.y,
        side(key.0 / ROW % ROW) + cell.z,
    )
}

/// 口袋对应空间里的哪一格；普通世界坐标返回 `None`。
#[must_use]
pub fn pocketed(at: BlockPos) -> Option<(SpaceKey, BlockPos)> {
    if at.y < HIGH - WIDE {
        return None;
    }
    let half = WIDE / 2;
    let split = |v: i32| {
        let n = (v + half).div_euclid(WIDE);
        ((n + (ROW / 2) as i32) as u32, v - n * WIDE)
    };
    let ((low, x), (high, z)) = (split(at.x), split(at.z));
    Some((SpaceKey(high * ROW + low), BlockPos::new(x, at.y - HIGH, z)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pockets_round_trip_and_never_collide() {
        let edge = mw_space_store::LIMIT;
        let cells = [[0, 0, 0], [-edge, -edge, -edge], [edge - 1; 3], [5, -7, 9]];
        let mut seen = std::collections::BTreeSet::new();
        for key in [0, 1, 2, ROW - 1, ROW, ROW + 1, 1 << 29] {
            for [x, y, z] in cells {
                let cell = BlockPos::new(x, y, z);
                let at = pocket(SpaceKey(key), cell);
                assert_eq!(pocketed(at), Some((SpaceKey(key), cell)));
                assert!(seen.insert(at));
            }
        }
        assert_eq!(pocketed(BlockPos::new(3, 4_000, -8)), None);
    }
}

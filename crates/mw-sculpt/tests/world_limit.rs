//! 雕刻边界校验统一使用 `mw_world::HORIZONTAL_LIMIT` 的测试。

use mw_sculpt::{check_bounds, SculptError, MAX_ABS_XZ};
use mw_world::{BlockPos, Coord, HORIZONTAL_LIMIT};

#[test]
fn sculpt_bounds_follow_world_horizontal_limit() {
    assert_eq!(MAX_ABS_XZ as i64, HORIZONTAL_LIMIT);
    // 超过旧 3000 万限制但在统一上限内。
    assert_eq!(
        check_bounds(BlockPos::new(40_000_000, 0, -40_000_000)),
        Ok(())
    );
    assert_eq!(
        check_bounds(BlockPos::new(MAX_ABS_XZ, 0, -MAX_ABS_XZ)),
        Ok(())
    );
    assert_eq!(
        check_bounds(BlockPos::new(Coord::MIN, 0, 0)),
        Err(SculptError::OutOfBounds)
    );
    assert_eq!(
        check_bounds(BlockPos::new(0, 0, Coord::MIN)),
        Err(SculptError::OutOfBounds)
    );
}

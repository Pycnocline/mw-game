//! 从载具上挖下来的东西落在车里还是车外。

use mw_space_store::Space;
use mw_world::{BlockId, BlockPos};

/// 往下找多少格。再高的车厢也够用。
const DEEP: i32 = 64;

/// `at` 挖空以后，正下方有没有一格 `solid` 的方块接住掉落物。
///
/// 掉落物只认所在空间的方块，车里没东西接住时会一直往下穿过地面，所以那时要落到车外。
pub fn catches(space: &Space, at: BlockPos, solid: impl Fn(BlockPos, BlockId) -> bool) -> bool {
    (1..=DEEP)
        .map(|d| at.offset([0, -d, 0]))
        .any(|p| solid(p, space.get(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_solid_block_below_catches() {
        let mut space = Space::default();
        let (stone, grass) = (BlockId(1), BlockId(2));
        space.set(BlockPos::new(0, 0, 0), stone);
        space.set(BlockPos::new(3, 0, 0), grass);
        let solid = |_, b| b == stone;
        assert!(catches(&space, BlockPos::new(0, 5, 0), solid));
        assert!(!catches(&space, BlockPos::new(3, 5, 0), solid));
        assert!(!catches(&space, BlockPos::new(0, 0, 0), solid));
    }
}

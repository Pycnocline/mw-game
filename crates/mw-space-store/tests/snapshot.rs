//! 只读副本：和拿到手那一刻的空间一样，之后的改动不影响它。
use mw_space_store::{Space, Wrap};
use mw_world::{BlockId, BlockPos, AIR};

#[test]
fn a_snapshot_keeps_what_the_space_held() {
    let mut space = Space::looped(Wrap::new(64, 32).unwrap());
    let at = BlockPos::new(40, -3, 17);
    space.set(at, BlockId(5)).unwrap();
    let before = space.snapshot();
    space.set(at, AIR).unwrap();
    assert_eq!(before.get(at), BlockId(5));
    assert_eq!(space.snapshot().get(at), AIR);
    assert_eq!(before.get(BlockPos::new(900, 0, 0)), AIR, "没有的地方");
}

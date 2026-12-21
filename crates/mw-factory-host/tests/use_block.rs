//! 通用“使用方块”钩子：登记、认领、先登记先问、没人认领不动状态。

use mw_factory_host::{Industry, UseHandler};
use mw_world::{BlockPos, Registry};
use std::sync::atomic::{AtomicU32, Ordering};

static TURNS: AtomicU32 = AtomicU32::new(0);

const CRANK: BlockPos = BlockPos::new(3, 4, 5);

fn is_crank(_: &Industry, at: BlockPos) -> bool {
    at == CRANK
}

fn turn(_: &mut Industry, _: BlockPos) -> bool {
    TURNS.fetch_add(1, Ordering::SeqCst);
    true
}

fn never(_: &Industry, _: BlockPos) -> bool {
    false
}

fn unreachable_act(_: &mut Industry, _: BlockPos) -> bool {
    panic!("没认领就不该执行");
}

#[test]
fn the_first_claiming_handler_acts_and_unclaimed_blocks_are_left_alone() {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    assert!(!ind.usable(CRANK));
    assert!(!ind.use_block(CRANK), "还没登记");
    ind.register_use(UseHandler {
        usable: never,
        act: unreachable_act,
    });
    ind.register_use(UseHandler {
        usable: is_crank,
        act: turn,
    });
    assert!(ind.usable(CRANK));
    assert!(!ind.usable(BlockPos::new(0, 0, 0)));
    assert!(ind.use_block(CRANK));
    assert!(ind.use_block(CRANK));
    assert!(!ind.use_block(BlockPos::new(0, 0, 0)));
    assert_eq!(TURNS.load(Ordering::SeqCst), 2);
}

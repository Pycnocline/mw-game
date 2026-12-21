#![cfg(feature = "factory")]
//! 第一条自动化产线：源箱 — 管 — 粉碎机 — 管 — 成品箱，发电机经电缆供电。
//! 只用开局手工就能做出的东西，摆好之后不再动手。

mod node_fixture;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_world::{BlockPos, BlockRegistry};
use node_fixture::build;

#[test]
fn chest_pipe_crusher_pipe_chest_runs_by_itself() {
    let mut fx = build();
    let at = |x| BlockPos::new(x, 1, 5);
    for (pos, name) in [
        (at(0), "base:chest"),
        (at(1), "base:pipe"),
        (at(2), "base:crusher"),
        (at(3), "base:pipe"),
        (at(4), "base:chest"),
        (BlockPos::new(2, 1, 6), "base:cable"),
        (BlockPos::new(2, 1, 7), "base:generator"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(pos, id);
    }
    fx.settle();
    // 默认从箱子往外抽；成品一侧要用流向扳手指向成品箱。
    assert!(fx.cond.set_arrow(&fx.world, at(3), at(4)));
    fx.settle();
    let (ore, dust) = (fx.id("iron_ore"), fx.id("iron_dust"));
    let fuel = fx.ind.add_fuel(BlockPos::new(2, 1, 7), "coal", 4);
    assert_eq!(fuel, 4, "发电机收下煤");
    let src = fx.cont.chest_at(&fx.world, at(0)).unwrap();
    src.write().unwrap().give(Stack {
        item: ore,
        count: 8,
    });
    for _ in 0..600 {
        fx.ind.tick(0.1);
    }
    let out = fx.count(at(4), dust);
    assert_eq!(out, 12, "8 矿出 12 粉，全部进了成品箱");
}

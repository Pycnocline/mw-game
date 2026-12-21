//! 泵件：按级别每 250 毫秒搬液体，和推进步长无关。级别 0 每拍 250 毫升，级别 1 每拍 500 毫升。

mod cover_common;

use cover_common::*;
use mw_world::{BlockPos, BlockRegistry};

/// 两个相邻的储罐：左罐装 10,000 毫升流体 1，右罐空。返回现场。
fn tank_pair() -> (Site, BlockPos, BlockPos) {
    let mut s = Site::open();
    let (a, b) = (BlockPos::new(2, 6, 8), BlockPos::new(3, 6, 8));
    let tank = s.reg.lookup("base:tank").unwrap();
    s.world.set_block(a, tank);
    s.world.set_block(b, tank);
    s.feed();
    let t = s.chests.tanks().tank_at(&s.world, a).unwrap();
    assert_eq!(t.write().unwrap().fill(1, 10_000).unwrap(), 10_000);
    (s, a, b)
}

fn amounts(s: &mut Site, a: BlockPos, b: BlockPos) -> [u32; 2] {
    let amt = |s: &mut Site, p| {
        let t = s.chests.tanks().tank_at(&s.world, p).unwrap();
        let n = t.read().unwrap().amount();
        n
    };
    [amt(s, a), amt(s, b)]
}

#[test]
fn a_pump_cover_moves_fluid_by_tier_and_not_by_step_size() {
    // 级别 0 每秒 1,000 毫升即每拍 250；级别 1 每拍 500，6 拍共 3,000。
    for (tier, total, want) in [(0, 2000, 2000), (1, 1500, 3000)] {
        for steps in [&[1500][..], &[250], &[123, 877, 1]] {
            let (mut s, a, b) = tank_pair();
            let spec = cover_pump_item(0, false, tier);
            assert!(s.state.industry.configurable(a, &spec));
            s.state.industry.configure(a, &spec).unwrap();
            s.feed();
            s.run(steps, total);
            assert_eq!(
                amounts(&mut s, a, b),
                [10_000 - want, want],
                "{tier} {steps:?}"
            );
        }
    }
}

#[test]
fn a_pull_pump_on_the_empty_tank_drains_the_full_one_and_survives_a_save() {
    let (mut s, a, b) = tank_pair();
    let spec = cover_pump_item(1, true, 0);
    s.state.industry.configure(b, &spec).unwrap();
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    s.feed();
    s.run(&[500], 1000);
    assert_eq!(amounts(&mut s, a, b), [9_000, 1_000]);
    let (mut fresh, _, _) = tank_pair();
    fresh.state.industry.load_transit(&mut store).unwrap();
    assert_eq!(fresh.state.industry.config_of(b).last(), Some(&spec));
}

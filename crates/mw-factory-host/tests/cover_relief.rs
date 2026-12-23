//! 泄压阀的信号与手动控制。预期值手算：阀罐 4,000 毫升，每批 2 秒放 1,000 毫升（开批即扣）；
//! 强度 = 现量 × 15 ÷ 4000 向下取整，3000→11，2000→7，1000→3。

mod cover_common;

use cover_common::Site;
use mw_mod_factory::{cover_item, CoverWant};
use mw_world::{BlockPos, BlockRegistry};

const VALVE: BlockPos = BlockPos::new(8, 4, 8);

fn open() -> Site {
    let mut s = Site::open();
    let id = s.reg.lookup("base:steam_relief_valve_t0").unwrap();
    s.world.set_block(VALVE, id);
    s.feed();
    s
}

fn set(s: &mut Site, face: u8, want: Option<CoverWant<'_>>) {
    let spec = cover_item(face, want.as_ref());
    s.state.industry.configure(VALVE, &spec).unwrap();
    s.feed();
}

fn fill(s: &mut Site, ml: u32) {
    let steam = (0..400)
        .find(|&i| s.state.industry.fluid_key(i) == Some("steam"))
        .unwrap();
    s.state
        .industry
        .with_machine(VALVE, |m| m.tanks_in[0].write().unwrap().fill(steam, ml))
        .unwrap()
        .unwrap();
}

fn steam(s: &Site) -> u32 {
    s.state
        .industry
        .read_machine(VALVE, |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap()
}

#[test]
fn a_signal_and_switch_vent_only_above_the_threshold() {
    let mut s = open();
    set(&mut s, 2, Some(CoverWant::Signal("stock")));
    set(&mut s, 3, Some(CoverWant::Switch(4)));
    fill(&mut s, 3000);
    s.run(&[50], 20_000);
    // 3000 与 2000 各开一批；剩 1000 时强度 3，低于 4，阀停住。
    assert_eq!(steam(&s), 1000);
    fill(&mut s, 3000);
    s.run(&[50], 20_000);
    assert_eq!(steam(&s), 1000);
}

#[test]
fn a_switch_alone_decides_and_removing_it_returns_the_valve_to_shut() {
    let mut s = open();
    set(&mut s, 3, Some(CoverWant::Switch(15)));
    fill(&mut s, 3000);
    s.run(&[50], 20_000);
    assert_eq!(steam(&s), 3000);
    // 阀默认关着：撤掉开关件后回到手动开关，不自动放汽。
    set(&mut s, 3, None);
    s.run(&[50], 20_000);
    assert_eq!(steam(&s), 3000);
    // 阈值为 0 的开关件总是放行，三批放完。
    set(&mut s, 3, Some(CoverWant::Switch(0)));
    s.run(&[50], 20_000);
    assert_eq!(steam(&s), 0);
}

//! 冷却剂缓存块：堆壳热到降功率线时一次吸走 600 热，然后失效。
//!
//! 手算：一根孤立燃料棒每毫秒发热 12 毫热，降功率线 4,800,000 毫热。
//! - 400,000 毫秒到线，缓存块吸走 600,000，剩 4,200,000，仍满功率；
//! - 再过 600,000 / 12 = 50,000 毫秒（即 450,000 毫秒）才降功率；
//! - 两块缓存块依次用掉，500,000 毫秒降功率。

use mw_reactor::fission::{Cell, Core, Layout, Mode};

fn core_with(cells: &[(usize, usize)]) -> Core {
    let mut core = Core::new(Layout::default());
    core.place(2, 2, Cell::Rod, true);
    for &(r, c) in cells {
        core.place(r, c, Cell::Coolant, true);
    }
    core
}

#[test]
fn a_cell_delays_the_derate_once_and_is_then_spent() {
    let mut core = core_with(&[(0, 0)]);
    core.advance(400_000);
    assert_eq!(core.mode(), Mode::Full);
    assert_eq!(core.shell_mheat(), 4_200_000);
    assert!(core.coolant_spent(0, 0));
    assert_eq!(core.next_event_ms(), Some(50_000));
    core.advance(50_000);
    assert_eq!(core.mode(), Mode::Derated);
}

#[test]
fn two_cells_are_used_one_after_the_other_and_step_size_does_not_matter() {
    let mut whole = core_with(&[(0, 0), (0, 1)]);
    whole.advance(499_999);
    assert_eq!(whole.mode(), Mode::Full);
    let mut steps = core_with(&[(0, 0), (0, 1)]);
    for _ in 0..499 {
        steps.advance(1_000);
    }
    steps.advance(999);
    assert_eq!(steps, whole);
    whole.advance(1);
    assert_eq!(whole.mode(), Mode::Derated);
}

#[test]
fn the_save_keeps_spent_cells_and_replacing_one_renews_it() {
    let mut core = core_with(&[(0, 0)]);
    core.advance(401_000);
    let mut back = Core::decode(&core.encode()).unwrap();
    assert_eq!(back, core);
    back.place(0, 0, Cell::Coolant, false);
    assert!(back.coolant_spent(0, 0), "没动过的缓存块保持失效");
    back.place(0, 0, Cell::Coolant, true);
    assert!(!back.coolant_spent(0, 0));
}

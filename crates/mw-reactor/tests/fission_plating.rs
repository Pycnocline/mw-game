//! 堆壳加固板：每块给堆壳加 500 热容量，四条温度线跟着按 50%、40%、80%、20% 挪。
//!
//! 手算：一根不与任何格相邻的燃料棒满功率发热 12 热/秒，即每毫秒 12 毫热。
//! - 没有加固板：容量 9,600,000 毫热，降功率线 4,800,000，用时 4,800,000 / 12 = 400,000 毫秒。
//! - 两块加固板：容量 9,600,000 + 2 × 500,000 = 10,600,000，降功率线 5,300,000，
//!   用时 5,300,000 / 12 = 441,666.67，向上取整 441,667 毫秒。

use mw_reactor::fission::{capacity_mheat, Cell, Core, Layout, Lines, Mode};

fn core_with(plates: &[(usize, usize)]) -> Core {
    let mut core = Core::new(Layout::default());
    core.place(2, 2, Cell::Rod, true);
    for &(r, c) in plates {
        core.place(r, c, Cell::Plating, true);
    }
    core
}

#[test]
fn plates_raise_the_capacity_and_the_lines() {
    assert_eq!(capacity_mheat(0), 9_600_000);
    assert_eq!(capacity_mheat(2), 10_600_000);
    let l = Lines::for_plates(2);
    assert_eq!(l.high, 5_300_000 * 24);
    assert_eq!(l.low, 4_240_000 * 24);
    assert_eq!(l.stop, 8_480_000 * 24);
    assert_eq!(l.start, 2_120_000 * 24);
}

#[test]
fn the_first_derate_comes_later_with_plates() {
    assert_eq!(core_with(&[]).next_event_ms(), Some(400_000));
    assert_eq!(core_with(&[(0, 0), (0, 1)]).next_event_ms(), Some(441_667));
}

#[test]
fn removing_a_plate_pulls_the_mode_onto_the_new_lines_and_the_save_stays_valid() {
    let mut core = core_with(&[(0, 0), (0, 1)]);
    // 420,000 毫秒后热量 5,040,000：在两块板的线（5,300,000）下还没降功率。
    core.advance(420_000);
    assert_eq!(core.mode(), Mode::Full);
    // 拆掉一块板后线是 5,050,000 → 热量 5,040,000 仍低；拆掉两块线回到 4,800,000，已越线。
    core.place(0, 0, Cell::Empty, false);
    core.place(0, 1, Cell::Empty, false);
    assert_eq!(core.mode(), Mode::Derated);
    assert_eq!(Core::decode(&core.encode()).unwrap(), core);
}

#[test]
fn the_save_roundtrips_with_plates() {
    let mut core = core_with(&[(4, 4)]);
    core.advance(1_000);
    assert_eq!(Core::decode(&core.encode()).unwrap(), core);
}

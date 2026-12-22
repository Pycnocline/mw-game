//! 蒸汽口取热。手算（1 热 = 1000 毫热 = 24000 个 1/24 毫热，取热上限 100 热/秒 = 每毫秒 2400）：
//!
//! 密集布局：燃料棒在（1,1）（1,2）（2,1）（2,2），八块散热片各只挨一根，满功率 160 单位/秒，
//! 堆壳净进 64 热/秒，没有蒸汽口时第 75 秒降功率。
//! - 接上蒸汽口：64 < 100，进多少取多少，堆壳一直是 0，100 秒取 6,400 热，发电 16,000 单位，不降功率；
//! - 堆壳先攒 30 秒 = 1,920 热再接：每秒净降 36 热，1,920 ÷ 36 = 53.33 秒取空，
//!   60 秒共取 1,920 + 64×60 = 5,760 热，堆壳为 0；
//! - 热预算只有 640 热时：10 秒取完，之后和没接一样，再 75 秒到 4,800 热降功率。

use mw_reactor::fission::{Cell, Core, Event, Layout, Mode, SteamDraw};

const HEAT: u64 = 24_000;
const CAP: u64 = 2_400;

fn dense() -> Core {
    let mut l = Layout::default();
    for (r, c) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
        l.cells[r][c] = Cell::Rod;
    }
    for (r, c) in [
        (0, 1),
        (0, 2),
        (1, 0),
        (2, 0),
        (3, 1),
        (3, 2),
        (1, 3),
        (2, 3),
    ] {
        l.cells[r][c] = Cell::Sink;
    }
    Core::new(l)
}

fn draw(budget_heat: u64) -> SteamDraw {
    SteamDraw {
        max_per_ms_x24: CAP,
        budget_x24: budget_heat * HEAT,
    }
}

#[test]
fn a_steam_port_keeps_the_dense_board_at_full_power() {
    let mut c = dense();
    let s = c.advance_with_steam(100_000, draw(1_000_000));
    assert_eq!(s.steam_heat_x24, 6_400 * HEAT);
    assert_eq!(s.energy_mu, 16_000_000);
    assert_eq!((c.shell_mheat(), c.mode()), (0, Mode::Full));
    assert!(s.events.is_empty());
}

#[test]
fn stored_heat_is_drawn_down_at_the_cap_and_nothing_is_lost() {
    let mut c = dense();
    c.advance(30_000);
    assert_eq!(c.shell_mheat(), 1_920_000);
    let s = c.advance_with_steam(60_000, draw(1_000_000));
    assert_eq!(s.steam_heat_x24, 5_760 * HEAT);
    assert_eq!(c.shell_mheat(), 0);
}

#[test]
fn running_out_of_water_puts_the_heat_back_in_the_shell() {
    let mut c = dense();
    let s = c.advance_with_steam(84_999, draw(640));
    assert_eq!(s.steam_heat_x24, 640 * HEAT);
    assert!(s.events.is_empty());
    let s = c.advance_with_steam(1, draw(0));
    assert_eq!(s.events, [Event::Derated]);
    assert_eq!(c.shell_mheat(), 4_800_000);
}

#[test]
fn a_stopped_core_without_sinks_cools_through_the_steam_port() {
    // 四根燃料棒没有散热片：停堆时堆壳 7,680.024 热，之后不再进热。
    // 每秒取 100 热降到 1,920 热（20%）要 5,760.024 ÷ 0.1 = 57,600.24，进位到 57,601 毫秒重启。
    let mut l = Layout::default();
    for (r, c) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
        l.cells[r][c] = Cell::Rod;
    }
    let mut c = Core::new(l);
    c.advance(73_333);
    assert_eq!((c.mode(), c.shell_mheat()), (Mode::Stopped, 7_680_024));
    c.advance_with_steam(57_600, draw(1_000_000));
    assert_eq!(c.mode(), Mode::Stopped);
    c.advance_with_steam(1, draw(1_000_000));
    assert_eq!(c.mode(), Mode::Full);
}

#[test]
fn any_split_of_time_gives_the_same_heat_and_state() {
    // 覆盖升温、满取、取空、预算用完、散热片有余量（堆壳净降）的各段。
    let sparse = || {
        let mut l = Layout::default();
        l.cells[2][2] = Cell::Rod;
        l.cells[2][3] = Cell::Sink;
        l.cells[0][0] = Cell::Sink;
        let mut c = Core::new(l);
        c.load_rod(2, 2, 14_400_000);
        c
    };
    let boards: [fn() -> Core; 2] = [dense, sparse];
    for (b, make) in boards.into_iter().enumerate() {
        for budget in [0, 7, 640, 5_000, 1_000_000] {
            for warm in [0, 12_345, 74_000] {
                let run = |step: u64| {
                    let mut c = make();
                    c.advance(warm);
                    let (mut left, mut energy, mut taken) = (budget * HEAT, 0, 0);
                    let mut t = 0;
                    while t < 150_000 {
                        let dt = step.min(150_000 - t);
                        let s = c.advance_with_steam(
                            dt,
                            SteamDraw {
                                max_per_ms_x24: CAP + 7,
                                budget_x24: left,
                            },
                        );
                        left -= s.steam_heat_x24;
                        energy += s.energy_mu;
                        taken += s.steam_heat_x24;
                        t += dt;
                    }
                    (c, energy, taken)
                };
                // 逐毫秒的定义只对一组跑，其余拿互质的小步长互相核对，免得测试太慢。
                let fine = if budget == 640 && warm == 12_345 {
                    1
                } else {
                    11
                };
                let one = run(fine);
                for step in [53, 997, 150_000] {
                    assert_eq!(
                        run(step),
                        one,
                        "布局 {b} 预算 {budget} 预热 {warm} 步长 {step}"
                    );
                }
            }
        }
    }
}

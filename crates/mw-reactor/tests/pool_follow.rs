//! 大堆芯跟着用汽量升降功率。时间按“满功率秒”记，1 满功率秒 = 停堆线的六十分之一。手算：
//!
//! - 攒热 2 秒以内不压功率，12 秒压到零，中间每多 1 秒压掉十分之一；控制棒每秒最多走百分之一；
//! - 满功率时忽然不用汽：先攒 2 秒，之后压的速度（每秒十分之一）比棒快，棒一路走 100 秒到零，
//!   放出 100 ÷ 2 = 50 秒的热。合计 52 秒多一点，比停堆线少 7 秒以上；
//! - 只用一半的汽：稳在功率 500‰，对应攒热 12 − 10×0.5 = 7 秒。

use mw_reactor::pool::{Pool, FULL, PER_MHEAT, SLOTS, TRIP};

const BEAT_MS: u64 = 50;
const SECOND: u64 = TRIP / 60;
/// 满功率一拍放出的热（份）。
const BEAT_HEAT: u64 = SLOTS * FULL * BEAT_MS;

fn full() -> Pool {
    let mut p = Pool::new();
    p.load(SLOTS);
    p.set_power(1000);
    p.advance(100_000, u64::MAX / 2);
    assert_eq!(p.level(), FULL);
    p
}

/// 走 `seconds` 秒，每拍最多取 `budget` 份；返回一共取走多少。
fn run(p: &mut Pool, seconds: u64, budget: u64) -> u64 {
    (0..seconds * 1000 / BEAT_MS)
        .map(|_| {
            p.follow();
            let s = p.advance(BEAT_MS, budget);
            assert!(!s.tripped, "用电起落不该停堆");
            s.taken
        })
        .sum()
}

#[test]
fn losing_the_whole_load_does_not_trip_it() {
    let mut p = full();
    run(&mut p, 110, 0);
    assert!(p.is_idle() && !p.is_tripped());
    let held = p.stored();
    assert!((52 * SECOND..53 * SECOND).contains(&held), "{held}");
    // 一直没人用就一直停着，热也不再涨。
    run(&mut p, 1_000, 0);
    assert_eq!(p.stored(), held);
    // 又要满负荷的汽：攒着的热先顶上，功率随后升回去。
    let taken = run(&mut p, 30, BEAT_HEAT);
    assert_eq!(taken, 30 * SECOND);
    run(&mut p, 170, BEAT_HEAT);
    assert_eq!(p.level(), FULL);
}

#[test]
fn half_the_load_settles_at_half_power_and_never_runs_short() {
    let mut p = full();
    let taken = run(&mut p, 300, BEAT_HEAT / 2);
    assert_eq!(taken, 150 * SECOND, "降功率途中也不断汽");
    assert!(p.level().abs_diff(FULL / 2) <= FULL / 100, "{}", p.level());
    let held = p.stored();
    assert!(held.abs_diff(7 * SECOND) <= SECOND / 5, "{held}");
    // 再走 700 秒，连同先前共烧掉两件，剩 62 件要各开到 32/62 ≈ 516‰ 才供得上。
    assert_eq!(run(&mut p, 700, BEAT_HEAT / 2), 350 * SECOND);
    assert_eq!(p.assemblies(), 62);
    assert!(p.level().abs_diff(51_600) <= 200, "{}", p.level());
}

#[test]
fn the_players_setting_stays_the_ceiling() {
    let mut p = full();
    p.set_power(300);
    run(&mut p, 200, BEAT_HEAT);
    assert_eq!((p.level(), p.power_setting()), (FULL * 3 / 10, 300));
    assert_eq!(Pool::decode(&p.encode()), Ok(p.clone()));
    assert_eq!(p.heat_per_s() * PER_MHEAT * 1000, SECOND * 3 / 10);
}

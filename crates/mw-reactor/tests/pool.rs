//! 池式大堆芯。手算（满功率时一件组件每毫秒放 100,000 份，1 热 = 400,000 份）：
//!
//! - 从全插升到满功率：每毫秒走一格，100 秒里一件放 1+2+…+100,000 = 5,000,050,000 份；
//!   64 件共 320,003,200,000 份 = 800,008 热。之后每秒 64×250 = 16,000 热；
//! - 蒸汽全堵：满功率 60 秒正好攒到停堆线 384,000,000,000 份；插棒的 100 秒里再放
//!   64×(99,999+…+0) = 319,996,800,000 份，合计 703,996,800,000 份后不再涨；
//! - 一件组件 1.6×10¹² 份：升功率用掉 5,000,050,000，余下 ÷ 100,000 = 15,949,999.5 毫秒，
//!   进位后第 100,000 + 15,950,000 = 16,050,000 毫秒烧完。

use mw_reactor::pool::{Pool, ASSEMBLY, FULL, PER_MHEAT, RESET, SLOTS, TRIP};

const HEAT: u64 = PER_MHEAT * 1000;
const NO_LIMIT: u64 = u64::MAX / 2;

fn full() -> Pool {
    let mut p = Pool::new();
    assert_eq!(p.load(100), SLOTS);
    p.set_power(1000);
    let s = p.advance(100_000, NO_LIMIT);
    assert_eq!(s.taken, 800_008 * HEAT);
    p
}

#[test]
fn it_ramps_up_and_then_gives_sixteen_thousand_heat_a_second() {
    let mut p = full();
    assert_eq!((p.level(), p.heat_per_s(), p.stored()), (FULL, 16_000, 0));
    assert_eq!(p.advance(1_000, NO_LIMIT).taken, 16_000 * HEAT);
}

#[test]
fn half_power_burns_half_the_fuel() {
    let mut p = full();
    p.set_power(500);
    p.advance(50_000, NO_LIMIT);
    assert_eq!((p.power_setting(), p.heat_per_s()), (500, 8_000));
    assert_eq!(p.advance(1_000, NO_LIMIT).taken, 8_000 * HEAT);
}

/// 限在四分之一：75 秒降下来后每秒 4,000 热；设定不变，放开后再走 75 秒回到满功率。
#[test]
fn a_limit_holds_power_down_without_touching_the_setting() {
    let mut p = full();
    p.set_limit(250);
    p.advance(75_000, NO_LIMIT);
    assert_eq!(
        (p.power_setting(), p.power_limit(), p.heat_per_s()),
        (1000, 250, 4_000)
    );
    assert_eq!(Pool::decode(&p.encode()), Ok(p.clone()));
    p.set_limit(1000);
    p.advance(75_000, NO_LIMIT);
    assert_eq!(p.heat_per_s(), 16_000);
}

#[test]
fn blocked_steam_trips_the_core_and_it_comes_back_by_itself() {
    let mut p = full();
    assert!(!p.advance(59_999, 0).tripped);
    assert!(p.advance(1, 0).tripped);
    assert_eq!(p.stored(), TRIP);
    p.advance(100_000, 0);
    assert_eq!((p.level(), p.stored()), (0, 703_996_800_000));
    p.advance(3_600_000, 0);
    assert_eq!(p.stored(), 703_996_800_000, "停稳后热量不再变");
    // 取到恢复线上方一份仍停着，再取一份就恢复，下一毫秒开始升功率。
    p.advance(1, 703_996_800_000 - RESET - 1);
    assert!(p.is_tripped());
    p.advance(1, 1);
    assert!(!p.is_tripped());
    p.advance(10, NO_LIMIT);
    assert_eq!(p.level(), 10);
}

#[test]
fn an_assembly_lasts_its_rated_life() {
    let mut p = Pool::new();
    p.load(1);
    p.set_power(1000);
    assert_eq!(p.advance(16_049_999, NO_LIMIT).spent, 0);
    assert_eq!(p.assemblies(), 1);
    let s = p.advance(1, NO_LIMIT);
    assert_eq!((s.spent, p.assemblies()), (1, 0));
    assert_eq!(p.advance(1_000, NO_LIMIT).taken, 0);
}

#[test]
fn every_unit_of_fuel_ends_up_as_steam_or_warm_water() {
    let mut p = Pool::new();
    p.load(3);
    p.set_power(1000);
    let s = p.advance(400_000_000, 2 * ASSEMBLY);
    assert_eq!(s.taken, 2 * ASSEMBLY);
    // 取热额度用完后攒到停堆线，插棒，剩下的燃料还在组件里。
    assert!(p.is_tripped());
    assert_eq!(p.assemblies(), 1);
    assert_eq!(s.spent, 2);
}

#[test]
fn any_split_of_time_gives_the_same_state() {
    for budget in [0, 5_000 * HEAT, 900_000 * HEAT, 3_000_000 * HEAT, NO_LIMIT] {
        for (load, power) in [(1, 1000), (7, 370), (64, 1000)] {
            let run = |step: u64| {
                let mut p = Pool::new();
                p.load(load);
                p.set_power(power);
                let (mut left, mut taken, mut trips, mut t) = (budget, 0, 0, 0);
                while t < 300_000 {
                    let dt = step.min(300_000 - t);
                    let s = p.advance(dt, left);
                    left -= s.taken;
                    taken += s.taken;
                    trips += u64::from(s.tripped);
                    t += dt;
                }
                (p, taken, trips)
            };
            let one = run(1);
            for step in [7, 50, 997, 300_000] {
                assert_eq!(
                    run(step),
                    one,
                    "额度 {budget} 装 {load} 功率 {power} 步长 {step}"
                );
            }
        }
    }
}

#[test]
fn saves_round_trip_and_bad_ones_are_refused() {
    let mut p = full();
    p.advance(60_500, 0);
    let bytes = p.encode();
    assert_eq!(Pool::decode(&bytes), Ok(p));
    assert!(Pool::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut bad = bytes;
    let last = bad.len() - 1;
    bad[last] = 0; // 热量过了停堆线却说没停
    assert!(Pool::decode(&bad).is_err());
}

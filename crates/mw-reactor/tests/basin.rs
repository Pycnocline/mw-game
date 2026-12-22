//! 乏燃料水池验收：预期值按规则手算，不从实现抄。

use mw_reactor::basin::{Basin, BASIN_SLOTS, COOL_MS, PER_ML};

const PLENTY: u64 = u64::MAX;

#[test]
fn one_assembly_cools_in_8000_s_and_boils_80_litres() {
    let mut b = Basin::default();
    assert_eq!(b.put(1), 1);
    // 每秒 10 毫升，8,000 秒共 80,000 毫升。
    let used = b.advance(7_999_999, PLENTY);
    assert_eq!((b.hot(), b.cooled()), (1, 0));
    assert_eq!(used + b.advance(1, PLENTY), 80_000 * PER_ML);
    assert_eq!((b.hot(), b.cooled()), (0, 1));
    // 凉透后不再耗水。
    assert_eq!(b.advance(1_000_000, PLENTY), 0);
}

#[test]
fn dry_basin_waits_without_losing_progress() {
    let mut b = Basin::default();
    b.put(2);
    // 两件每毫秒 2 份，2,001 份只够走 1,000 毫秒，余 1 份不动。
    assert_eq!(b.advance(5_000, 2_001), 2_000);
    assert_eq!(b.next_ready_ms(), Some(COOL_MS - 1_000));
    assert_eq!(b.advance(5_000, 0), 0);
    assert_eq!(b.next_ready_ms(), Some(COOL_MS - 1_000));
}

#[test]
fn cooled_assemblies_hold_their_place_until_taken() {
    let mut b = Basin::default();
    assert_eq!(b.put(100), BASIN_SLOTS);
    b.advance(COOL_MS, PLENTY);
    assert_eq!((b.cooled(), b.free(), b.put(1)), (64, 0, 0));
    assert_eq!(b.take(10), 10);
    assert_eq!((b.free(), b.put(20)), (10, 10));
}

#[test]
fn step_size_and_reload_do_not_change_the_books() {
    let run = |step: u64, reload: bool| {
        let mut b = Basin::default();
        let mut used = 0;
        let mut now = 0;
        // 每 250 秒进一件，共 40 件；一共推进 9,000 秒。
        while now < 9_000_000 {
            if now % 250_000 == 0 && now / 250_000 < 40 {
                b.put(1);
            }
            used += b.advance(step, PLENTY);
            now += step;
            if reload {
                b = Basin::decode(&b.encode()).unwrap();
            }
        }
        (b.hot(), b.cooled(), b.next_ready_ms(), used)
    };
    // 第 k 件在 250k 秒进、8,000 + 250k 秒凉透：9,000 秒时进了 36 件，凉透 k = 0..=4 共 5 件，
    // 下一件是 k = 5，还差 250 秒。前 5 件各用 8,000 秒，其余 31 件用 9,000 - 250k 秒，
    // k 从 5 到 35 的和是 620，合计 40,000 + 279,000 - 155,000 = 164,000 件秒。
    let want = (31, 5, Some(250_000), 164_000_000);
    assert_eq!(run(250_000, false), want);
    assert_eq!(run(1_000, false), want);
    assert_eq!(run(50_000, true), want);
}

#[test]
fn bad_saves_are_refused() {
    let mut b = Basin::default();
    b.put(3);
    b.advance(10, PLENTY);
    let good = b.encode();
    assert_eq!(Basin::decode(&good).unwrap().encode(), good);
    assert!(Basin::decode(&good[..good.len() - 1]).is_err());
    let mut late = good.clone();
    // 末尾那件的剩余时间改成超过上限。
    let n = late.len();
    late[n - 8..].copy_from_slice(&(COOL_MS + 1).to_le_bytes());
    assert!(Basin::decode(&late).is_err());
}

//! 干式贮存场验收：预期值按规则手算，不从实现抄。

use mw_reactor::dry_store::{DryStore, LIFE_MS, STORE_SLOTS};

#[test]
fn one_assembly_halves_its_power_then_goes_cold() {
    let mut s = DryStore::default();
    assert_eq!(s.put(1), 1);
    // 前 8,000 秒每秒 2 单位，后 8,000 秒每秒 1 单位。
    assert_eq!(s.power(), 2);
    s.advance(7_999_999);
    assert_eq!(s.power(), 2);
    s.advance(1);
    assert_eq!(s.power(), 1);
    s.advance(7_999_999);
    assert_eq!((s.power(), s.warm(), s.aged()), (1, 1, 0));
    s.advance(1);
    assert_eq!((s.power(), s.warm(), s.aged()), (0, 0, 1));
}

#[test]
fn aged_assemblies_hold_their_place_until_taken() {
    let mut s = DryStore::default();
    assert_eq!(s.put(100), STORE_SLOTS);
    // 满场每秒 128 单位。
    assert_eq!(s.power(), 128);
    s.advance(LIFE_MS);
    assert_eq!((s.aged(), s.free(), s.put(1)), (64, 0, 0));
    assert_eq!(s.take(10), 10);
    assert_eq!((s.free(), s.put(20)), (10, 10));
    assert_eq!((s.take(100), s.take(100)), (54, 0));
}

#[test]
fn step_size_and_reload_do_not_change_the_books() {
    let run = |step: u64, reload: bool| {
        let mut s = DryStore::default();
        let (mut now, mut taken) = (0, 0);
        // 一座满功率大堆芯每 250 秒来一件，陈化的随时取走，走 20,000 秒。
        while now < 20_000_000 {
            taken += s.take(64);
            if now % 250_000 == 0 {
                assert_eq!(s.put(1), 1);
            }
            s.advance(step);
            now += step;
            if reload {
                s = DryStore::decode(&s.encode()).unwrap();
            }
        }
        (s.warm(), taken + s.aged(), s.power())
    };
    // 共 80 件，第 k 件待了 20,000 - 250k 秒。待满 16,000 秒的是 k = 0..=16，共 17 件；
    // k = 17..=48 待满 8,000 秒，共 32 件，各 1 单位；k = 49..=79 共 31 件，各 2 单位。合计 94。
    let want = (63, 17, 94);
    assert_eq!(run(250_000, false), want);
    assert_eq!(run(1_000, false), want);
    assert_eq!(run(50_000, true), want);
}

#[test]
fn bad_saves_are_refused() {
    let mut s = DryStore::default();
    s.put(3);
    s.advance(10);
    let good = s.encode();
    assert_eq!(DryStore::decode(&good).unwrap().encode(), good);
    assert!(DryStore::decode(&good[..good.len() - 1]).is_err());
    let mut full = DryStore::default();
    full.put(64);
    full.advance(LIFE_MS);
    full.take(1);
    full.put(1);
    assert_eq!(DryStore::decode(&full.encode()), Ok(full));
}

//! 药草蒸馏器站点的契约。期望值手算：2 束药草加 100 毫升水，8 秒，每秒 8 能（每毫秒 8 毫能），断电不前进。

use mw_mod_magic::HerbDistillery;
use mw_runtime::sites::Site;

fn n(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

fn ready() -> HerbDistillery {
    let mut d = HerbDistillery::place(&[]).unwrap();
    d.edit("herbs", &["2"]).unwrap();
    d.edit("water", &["100"]).unwrap();
    d
}

#[test]
fn batch_runs_only_when_powered_and_costs_8_per_second() {
    let mut d = ready();
    d.edit("start", &[]).unwrap();
    // 没电：不醒，不前进。
    assert!(d.delay_ms(0).is_none());
    d.edit("power", &["1"]).unwrap();
    assert_eq!(d.delay_ms(0).unwrap().get(), 8000);
    // 3 秒：剩 5 秒，耗 3000 × 8 = 24000 毫能。
    d.advance(0, 3000, 0);
    let v = d.view();
    assert_eq!(
        (v.left_ms, v.used_milli, v.demand_per_s),
        (Some(5000), 24_000, 8)
    );
    // 断电 10 秒不动。
    d.edit("power", &["0"]).unwrap();
    assert!(!d.advance(3000, 13_000, 0));
    d.edit("power", &["1"]).unwrap();
    // 再走 5 秒完成：共 8000 × 8 = 64000 毫能（64 能），出 1 份。
    d.advance(13_000, 18_000, 0);
    let v = d.view();
    assert_eq!(
        (v.extract, v.left_ms, v.used_milli, v.demand_per_s),
        (1, None, 64_000, 0)
    );
    assert!(d.delay_ms(18_000).is_none());
    assert_eq!(n(d.edit("collect", &[]).unwrap()), 1);
    assert_eq!(n(d.edit("collect", &[]).unwrap()), 0);
}

#[test]
fn start_needs_stock_and_loading_is_capped() {
    let mut d = HerbDistillery::place(&[]).unwrap();
    d.edit("herbs", &["1"]).unwrap();
    d.edit("water", &["100"]).unwrap();
    let before = d.clone();
    assert!(d.edit("start", &[]).is_err()); // 药草差 1 束
    assert_eq!(d, before); // 不扣料
    assert_eq!(n(d.edit("herbs", &["20"]).unwrap()), 15); // 容量 16，已有 1
    assert_eq!(n(d.edit("water", &["5000"]).unwrap()), 900); // 容量 1000，已有 100
    d.edit("start", &[]).unwrap();
    assert!(d.edit("start", &[]).is_err()); // 正在蒸馏
    assert_eq!(d.view().herbs, 14);
    assert_eq!(d.view().water_ml, 900);
    assert!(d.edit("power", &["2"]).is_err());
}

#[test]
fn save_round_trip_mid_batch_continues_the_same() {
    let mut a = ready();
    a.edit("start", &[]).unwrap();
    a.edit("power", &["1"]).unwrap();
    a.advance(0, 2500, 0);
    let mut b = HerbDistillery::decode(&a.encode()).unwrap();
    assert_eq!(b, a);
    a.advance(2500, 9000, 0);
    b.advance(2500, 9000, 0);
    assert_eq!(b, a);
    assert_eq!(b.view().extract, 1);
    let bytes = a.encode();
    assert!(HerbDistillery::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut bad = bytes.clone();
    bad[13] = 7; // 供电标记
    assert!(HerbDistillery::decode(&bad).is_err());
}

#[test]
fn dismantle_lists_stock() {
    let mut d = ready();
    assert_eq!(
        String::from_utf8(d.dismantle(None).unwrap()).unwrap(),
        "stock:herbs=2,water=100,extract=0"
    );
}

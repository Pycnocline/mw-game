//! 仪式祭台站点的契约。期望值手算：植物评分 = Σ min(数量,6)×权重，储量上限 = 评分×100，每秒回复 = 评分。

use mw_mod_magic::{AltarView, RiteAltar, MAX_OFFERING_KINDS};
use mw_runtime::sites::world_link::WorldRequest;
use mw_runtime::sites::Site;

fn charged() -> RiteAltar {
    let mut a = RiteAltar::place(&[]).unwrap();
    // 评分 = 3×4 + min(9,6)×2 = 12 + 12 = 24：上限 2400，每秒 +24。
    a.edit("plants", &["3", "4", "9", "2"]).unwrap();
    a
}

#[test]
fn charge_follows_plant_score_and_clamps_at_cap() {
    let mut a = charged();
    let v: AltarView = a.view();
    assert_eq!((v.cap, v.regen_per_s, v.cur), (2400, 24, 0));
    assert!(a.advance(0, 2000, 0));
    assert_eq!(a.view().cur, 48);
    a.advance(2000, 1_000_000, 0);
    assert_eq!(a.view().cur, 2400);
    assert!(!a.advance(1_000_000, 1_001_000, 0));
    // 扫描请求没人答复时（这里没有宿主）不靠时间唤醒。
    assert_eq!(a.view().requests.len(), 9);
    assert!(a.delay_ms(1_001_000).is_none());
    // 刚放下就要扫一次周围植物；没扫到之前上限是 0。
    let mut b = RiteAltar::place(&[]).unwrap();
    assert!(b.delay_ms(0).is_some());
    b.edit("plants", &[]).unwrap();
    assert_eq!(b.view().cap, 0);
}

#[test]
fn preview_then_launch_spends_once_and_failures_spend_nothing() {
    let mut a = charged();
    a.advance(0, 2000, 0); // 储量 48
    a.edit("offer", &["base:herb", "3"]).unwrap();
    // 成本 50、要 5 份草药：缺储量 2、缺供奉 2。
    assert_eq!(
        a.edit("preview", &["base:ritual_calm", "50", "base:herb", "5"])
            .unwrap_err(),
        "缺储量 2；缺供奉 base:herb=2"
    );
    let before = a.clone();
    // 半径 2 的阵不够一阶；半径 3 的阵不够二阶仪式；5 座供奉台超限；未知仪式。
    for bad in [
        ["base:ritual_calm", "2", "1", "30"],
        ["base:ritual_refill", "3", "1", "30"],
        ["base:ritual_calm", "3", "5", "30"],
        ["base:ritual_nope", "3", "1", "30"],
    ] {
        assert!(a.edit("launch", &bad).is_err(), "{bad:?}");
        assert_eq!(a, before);
    }
    // 成本 30、2 份草药：储量 48 → 18，草药 3 → 1，记一次启动。
    let out = a
        .edit(
            "launch",
            &["base:ritual_calm", "3", "1", "30", "base:herb", "2"],
        )
        .unwrap();
    assert_eq!(u32::from_le_bytes(out.try_into().unwrap()), 1);
    let v = a.view();
    assert_eq!((v.cur, v.launched), (18, 1));
    assert_eq!(v.offerings.get("base:herb"), Some(&1));
    assert_eq!(v.last.as_deref(), Some("base:ritual_calm"));
}

#[test]
fn save_round_trip_keeps_milli_progress() {
    let mut a = charged();
    a.advance(0, 500, 0); // 500 毫秒 × 24 = 12 谐
    a.edit("offer", &["base:herb", "2"]).unwrap();
    a.edit(
        "launch",
        &["base:ritual_calm", "3", "1", "5", "base:herb", "1"],
    )
    .unwrap();
    let mut back = RiteAltar::decode(&a.encode()).unwrap();
    assert_eq!(back, a);
    // 读回后继续推进与不存档一致：再 500 毫秒 +12，扣 5 后 7 + 12 = 19。
    a.advance(500, 1000, 0);
    back.advance(500, 1000, 0);
    assert_eq!(back, a);
    assert_eq!(back.view().cur, 19);
    let bytes = a.encode();
    assert!(RiteAltar::decode(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn offerings_are_capped_and_dismantle_lists_them() {
    let mut a = RiteAltar::place(&[]).unwrap();
    for i in 0..MAX_OFFERING_KINDS {
        a.edit("offer", &[&format!("base:item_{i}"), "1"]).unwrap();
    }
    assert!(a.edit("offer", &["base:extra", "1"]).is_err());
    a.edit("offer", &["base:item_0", "4"]).unwrap(); // 已有种类可以继续加
    assert!(a.edit("offer", &["base:item_0", "0"]).is_err());
    let r = String::from_utf8(a.dismantle(None).unwrap()).unwrap();
    assert!(r.starts_with("offerings:base:item_0=5,base:item_1=1,"));
}

#[test]
fn unreadable_scan_keeps_charge_instead_of_counting_no_plants() {
    let mut a = charged();
    a.advance(0, 2000, 0); // 储量 48，同时发出一轮扫描
    let reads: Vec<_> = a.view().requests;
    assert_eq!(reads.len(), 9);
    for (i, r) in reads.iter().enumerate() {
        let WorldRequest::Read { id, offsets } = r else {
            panic!("应为读请求");
        };
        // 区块没载入：宿主对每格答 "?"。
        let mut words = vec![id.to_string()];
        words.extend(vec!["?".to_owned(); offsets.len()]);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        a.edit("world", &words).unwrap();
        // 扫到一半存档也要能读回来。
        if i == 0 {
            a = RiteAltar::decode(&a.encode()).unwrap();
        }
    }
    let v = a.view();
    assert_eq!((v.cap, v.cur), (2400, 48));
}

/// 按给定的方块名答复挂着的法阵读请求；植物扫描那几条不答，储量上限保持不变。
fn answer(a: &mut RiteAltar, name: impl Fn([i32; 3]) -> &'static str) {
    for r in a.view().requests {
        let WorldRequest::Read { id, offsets } = r else {
            continue;
        };
        if !offsets
            .iter()
            .all(|&o| [3.0, 5.0, 7.0].iter().any(|&r| on_ring(o, r)))
        {
            continue;
        }
        let mut words = vec![id.to_string()];
        words.extend(offsets.iter().map(|&o| name(o).to_owned()));
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        a.edit("world", &words).unwrap();
    }
}

/// 把剩下的植物扫描按“读不到”答掉，站点才会发起下一轮。
fn blind_plants(a: &mut RiteAltar) {
    for r in a.view().requests {
        if let WorldRequest::Read { id, offsets } = r {
            let mut words = vec![id.to_string()];
            words.extend(offsets.iter().map(|_| "?".to_owned()));
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            a.edit("world", &words).unwrap();
        }
    }
}

/// 半径 `r` 的一圈刻线：到中心的距离四舍五入等于 `r`。
fn on_ring([x, y, z]: [i32; 3], r: f64) -> bool {
    y == 0 && f64::from(x * x + z * z).sqrt().round() == r
}

#[test]
fn rituals_need_the_circle_laid_on_the_ground() {
    let mut a = charged();
    a.advance(0, 100_000, 0); // 满储量 2400
    a.edit("offer", &["base:herb_bundle", "4"]).unwrap();
    assert_eq!(a.view().circle, 0);
    assert!(a.edit("grow", &[]).is_err());
    assert_eq!(a.view().cur, 2400);

    answer(&mut a, |o| {
        if on_ring(o, 3.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    assert_eq!(a.view().circle, 3);
    // 三阶仪式在一阶法阵里做不了。
    assert!(a.edit("echo", &[]).is_err());
    a.edit("grow", &[]).unwrap();
    assert_eq!(a.view().cur, 900);
}

#[test]
fn a_broken_circle_is_forgotten_but_an_unloaded_one_is_kept() {
    let mut a = charged();
    a.advance(0, 1000, 0);
    answer(&mut a, |o| {
        if on_ring(o, 5.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    assert_eq!(a.view().circle, 5);
    blind_plants(&mut a);
    a.advance(1000, 10_000, 0);
    answer(&mut a, |_| "?");
    assert_eq!(a.view().circle, 5);
    blind_plants(&mut a);
    a.advance(10_000, 20_000, 0);
    answer(&mut a, |_| "base:air");
    assert_eq!(a.view().circle, 0);
}

#[test]
fn field_echo_restores_a_quarter_then_cools_down() {
    let mut a = charged();
    a.advance(0, 1000, 0); // 储量 24
    answer(&mut a, |o| {
        if on_ring(o, 7.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    let before = a.view().cur;
    a.edit("offer", &["base:herb_bundle", "4"]).unwrap();
    a.edit("echo", &[]).unwrap();
    assert_eq!(a.view().cur, before + 600);
    assert_eq!(a.view().offerings.get("base:herb_bundle"), Some(&2));
    assert!(a.edit("echo", &[]).is_err());
    let back = RiteAltar::decode(&a.encode()).unwrap();
    assert_eq!(back, a);
    a.advance(1000, 1_801_000, 0);
    assert_eq!(a.view().echo_wait_ms, 0);
    a.edit("echo", &[]).unwrap();
}

#[test]
fn calm_lasts_ten_minutes_around_the_altar() {
    let mut a = charged();
    a.advance(0, 100_000, 0); // 满储量 2400
    a.edit("offer", &["base:herb_bundle", "2"]).unwrap();
    assert!(a.edit("calm", &[]).is_err(), "没有法阵");
    answer(&mut a, |o| {
        if on_ring(o, 3.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    a.edit("calm", &[]).unwrap();
    let v = a.view();
    assert_eq!((v.cur, v.calm_left_ms, v.calm_radius), (1400, 600_000, 24));
    assert!(a.edit("calm", &[]).is_err(), "生效中不能重做");
    assert_eq!(RiteAltar::decode(&a.encode()).unwrap(), a);
    assert!(a.advance(100_000, 700_000, 0));
    assert_eq!(a.view().calm_left_ms, 0);
}

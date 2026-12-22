//! 终局结构件（后续）玩法验收的读数面板与燃料部分；分片核对与物料流量见同名主文件。

use mw_endgame::endgame_cls_structure_later::panels::*;
use mw_endgame::resolver::{Batch, Blocked, Intake, Resolver, Rings, SampleKind, Yield};
use mw_endgame::star_core::Core;
use serde_json::Value;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

#[test]
fn progress_board_counts_the_last_ten_minutes() {
    let mut b = Board::default();
    b.record(100_000, 0, 100);
    b.record(650_000, 0, 200);
    b.record(650_000, 1, 50);
    // 700 秒时窗口是 (100,700] 秒：第一笔在边界上不算，只有 200 份。
    assert_eq!(b.absorbed_10min(0, 700_000), 200);
    // 还差 1,000 份：1,000 ÷ (200 份 / 10 分钟) = 50 分钟。
    assert_eq!(b.eta_ms(0, 1_000, 700_000), Some(3_000_000));
    assert_eq!(b.eta_ms(0, 1_000, 1_300_000), None);
    assert_eq!(b.absorbed_10min(1, 700_000), 50);
    assert_eq!(progress_permille(2_500, 10_000), 250);
    assert_eq!(progress_permille(12_000, 10_000), 1_000);
}

#[test]
fn resolver_status_shows_progress_remainder_loss_and_gap() {
    let kind = SampleKind {
        item: 1,
        level: 3,
        yields: vec![Yield { item: 9, full: 1 }],
    };
    let mut r = Resolver::new(Rings::new(2, 0, 0).unwrap(), 3, kind);
    let full = Intake {
        samples: 2,
        working_ml: 100_000,
        out_space_ml: 80_000,
    };
    let short = Intake { samples: 1, ..full };
    let s = resolver_status(&r, &short);
    assert_eq!(s.gap, Some(Blocked::Samples { missing: 1 }));
    assert_eq!((s.progress_permille, s.loss_ml_per_batch), (None, 20_000));
    r.start(&full).unwrap();
    r.advance(150_000, true);
    let s = resolver_status(&r, &full);
    assert_eq!((s.progress_permille, s.gap), (Some(250), None));
    r.advance(450_000, true);
    // 满额 1 份 × 2 样本 × 70% = 1.4 份：出 1 份，余 400 千分份。
    assert_eq!(resolver_status(&r, &full).remainders, vec![400]);
}

#[test]
fn sample_archive_accumulates_and_names_missing_regions() {
    let mut a = SampleArchive::default();
    let batch = Batch {
        products: vec![(9, 7)],
        return_ml: 80_000,
    };
    a.record(5, 3, &batch);
    a.record(5, 3, &batch);
    assert_eq!((a.level(5), a.total(5, 9), a.total(5, 8)), (Some(3), 14, 0));
    assert_eq!(a.level(6), None);
    assert_eq!(a.missing(&[5, 6]), vec![6]);
}

#[test]
fn fuel_synthesis_matches_proposal_c_and_burn_time() {
    // 100 份原料加 1 份微粒得 50 份燃料。
    assert_eq!(synthesize(250, 3), (2, 100, 50, 1));
    assert_eq!(synthesize(99, 5), (0, 0, 99, 5));
    assert_eq!(synthesize(1_000, 1), (1, 50, 900, 0));
    // 一台收集器每小时 12 份微粒，得 600 份燃料，恰好够燃烧档 1（每分钟 10 份）烧一小时。
    let (_, fuel, _, _) = synthesize(1_200, 12);
    assert_eq!(fuel, 600);
    assert_eq!(depot_burn_ms(fuel, 1, 0), Some(3_600_000));
    // 燃烧档 2 每分钟 40 份：同样 600 份只够 15 分钟。
    assert_eq!(depot_burn_ms(600, 2, 0), Some(900_000));
    assert_eq!(depot_burn_ms(600, 0, 0), None);
    let e: Value = serde_json::from_str(
        &std::fs::read_to_string(format!(
            "{ROOT}/shards/endgame-cls-structure-later/shard.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let synth = e["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "base:star_fuel_synthesizer")
        .unwrap();
    let r = &synth["fields"]["recipes"][0];
    assert_eq!(r["inputs"][0][1], SYNTH_RAW);
    assert_eq!(r["inputs"][1][1], SYNTH_PARTICLES);
    assert_eq!(r["outputs"][0][1], SYNTH_FUEL);
}

#[test]
fn depot_alarm_and_feeding() {
    assert!(depot_alarm(600, 1, 0, 3_700_000));
    assert!(!depot_alarm(600, 1, 0, 3_000_000));
    assert!(!depot_alarm(600, 0, 0, 3_000_000));
    let mut depot = 500;
    let mut core = Core::new();
    core.feed(20);
    assert_eq!(feed_core(&mut depot, &mut core, 100), 80);
    assert_eq!((depot, core.stock()), (420, 100));
    assert_eq!(feed_core(&mut depot, &mut core, 100), 0);
}

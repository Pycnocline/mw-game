//! 终局结构件（一）玩法验收：读分片、驱动公开接口。期望值由登记册说明列与设计篇手工推导。

use mw_endgame::endgame_cls_structure_1::*;
use mw_endgame::resolver::{Batch, Blocked, Intake, Resolver, Rings, SampleKind, Yield};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "endgame-cls-structure-1";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn kind() -> SampleKind {
    SampleKind {
        item: 1,
        level: 3,
        yields: vec![Yield { item: 9, full: 1 }],
    }
}

const FULL: Intake = Intake {
    samples: 9,
    working_ml: 100_000,
    out_space_ml: 100_000,
};

/// 开一批并走满 `ms`，返回完工批次。
fn run_one(r: &mut Resolver, ms: u32) -> Option<Batch> {
    r.start(&FULL).unwrap();
    r.advance(ms, true).1
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 45);
    for t in 3..=7 {
        assert!(want.contains(&controller_id(t).unwrap()));
    }
    assert_eq!(controller_id(2), None);
    let prov: Vec<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["provisional"] == true)
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        prov,
        ["base:endgame_overview_screen", "base:star_forge_final_bay"]
    );
}

#[test]
fn assemble_reads_levels_from_block_ids() {
    let blocks = [
        "base:resolver_controller_t5",
        "base:resolver_shell_t5",
        "base:resolver_shell_t5",
        "base:resolver_compress_ring_t2",
        "base:resolver_lag_ring_t1",
        "base:resolver_stab_ring_t3",
        "base:resolver_sample_port",
    ];
    let a = assemble_resolver(&blocks).unwrap();
    assert_eq!(a.level, 5);
    assert_eq!(a.rings, Rings::new(2, 1, 3).unwrap());
    // 不装时滞环与稳定环即 0 级。
    let a = assemble_resolver(&blocks[..4]).unwrap();
    assert_eq!(a.rings, Rings::new(2, 0, 0).unwrap());
}

#[test]
fn assemble_rejects_bad_structures() {
    let ctl = "base:resolver_controller_t5";
    let ring = "base:resolver_compress_ring_t1";
    assert_eq!(assemble_resolver(&[ring]), Err(BuildError::NoController));
    assert_eq!(
        assemble_resolver(&[ctl, ctl, ring]),
        Err(BuildError::ManyControllers)
    );
    assert_eq!(
        assemble_resolver(&[ctl, "base:resolver_shell_t4", ring]),
        Err(BuildError::ShellTier { want: 5, have: 4 })
    );
    assert_eq!(assemble_resolver(&[ctl]), Err(BuildError::NoCompressRing));
    let lag = "base:resolver_lag_ring_t1";
    assert_eq!(
        assemble_resolver(&[ctl, ring, lag, lag]),
        Err(BuildError::DuplicateRing("lag"))
    );
}

#[test]
fn lag_ring_batch_is_600_seconds_over_one_plus_t() {
    for (t, secs) in [(0u8, 600u32), (1, 300), (2, 200), (3, 150)] {
        let a = assemble_resolver(&[
            "base:resolver_controller_t3",
            "base:resolver_compress_ring_t1",
            &format!("base:resolver_lag_ring_t{t}"),
        ]);
        let rings = match (t, a) {
            (0, _) => Rings::new(1, 0, 0).unwrap(),
            (_, Ok(a)) => a.rings,
            (_, Err(e)) => panic!("{e:?}"),
        };
        let ms = secs * 1000;
        let mut r = Resolver::new(rings, 3, kind());
        r.start(&FULL).unwrap();
        assert!(r.advance(ms - 1, true).1.is_none(), "t={t}");
        assert!(r.advance(1, true).1.is_some(), "t={t}");
        if t > 0 {
            let id = format!("base:resolver_lag_ring_t{t}");
            assert_eq!(entry(&id)["fields"]["batch_ms"], ms);
        }
    }
}

#[test]
fn stab_ring_yield_is_70_percent_plus_10_per_level() {
    // 每批满额 1 份，压缩 1：10 批的累计产量 = 10 × 产出率，余量留到下一批。
    for (s, total) in [(0u8, 7u32), (1, 8), (2, 9), (3, 10)] {
        let mut r = Resolver::new(Rings::new(1, 0, s).unwrap(), 3, kind());
        let got: u32 = (0..10)
            .map(|_| run_one(&mut r, 600_000).unwrap().products[0].1)
            .sum();
        assert_eq!(got, total, "s={s}");
        if s > 0 {
            let id = format!("base:resolver_stab_ring_t{s}");
            assert_eq!(entry(&id)["fields"]["yield_permille"], 700 + 100 * s as u32);
        }
    }
}

#[test]
fn medium_ports_move_100000_in_and_80000_back() {
    let mut r = Resolver::new(Rings::new(1, 0, 0).unwrap(), 3, kind());
    let short = Intake {
        working_ml: 99_999,
        ..FULL
    };
    assert_eq!(
        r.check(&short),
        Err(Blocked::WorkingFluid { missing_ml: 1 })
    );
    let tight = Intake {
        out_space_ml: 79_999,
        ..FULL
    };
    assert_eq!(r.check(&tight), Err(Blocked::OutputSpace { missing_ml: 1 }));
    let draw = r.start(&FULL).unwrap();
    assert_eq!(draw.working_ml, 100_000);
    assert_eq!(r.advance(600_000, true).1.unwrap().return_ml, 80_000);
    assert_eq!(
        entry("base:resolver_medium_in")["fields"]["ml_per_batch"],
        100_000
    );
    assert_eq!(
        entry("base:resolver_medium_out")["fields"]["ml_per_batch"],
        80_000
    );
}

#[test]
fn energy_port_power_is_1000_times_one_plus_ring_levels() {
    let base = entry("base:resolver_energy_port_t3")["fields"]["base_power_per_s"]
        .as_u64()
        .unwrap();
    assert_eq!(base, 1_000);
    for c in 1..=3u8 {
        for t in 0..=3u8 {
            for s in 0..=3u8 {
                let want = base * (1 + c as u64 + t as u64 + s as u64);
                assert_eq!(Rings::new(c, t, s).unwrap().power_per_s(), want);
            }
        }
    }
}

#[test]
fn output_port_refuses_the_whole_batch_when_one_product_does_not_fit() {
    let batch = Batch {
        products: vec![(9, 7), (8, 2)],
        return_ml: 80_000,
    };
    let space = |k: u32| if k == 9 { 7 } else { 1 };
    assert_eq!(
        check_output(&batch, space),
        Err(OutputShort {
            item: 8,
            missing: 1
        })
    );
    assert_eq!(check_output(&batch, |_| 7), Ok(()));
}

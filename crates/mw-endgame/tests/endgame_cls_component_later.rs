//! 终局组件后期组玩法验收：读分片，驱动 `endgame_cls_component_later` 与核心、解析炉。
//! 期望值按登记册说明列手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_endgame::endgame_cls_component_later::*;
use mw_endgame::resolver::{Intake, Resolver, Rings, SampleKind, Yield};
use mw_endgame::star_core::{Core, Perks};
use serde_json::json;

const GROUP: &str = "endgame-cls-component-later";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/endgame-cls-component-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(s: &'a Shard, id: &str) -> &'a mw_content::ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 8);
    for id in [
        "base:bulk_capsule_t5",
        "base:star_mark_crystal",
        "base:resolver_parallel_unit",
    ] {
        assert!(entry(&s, id).provisional, "{id}");
    }
    assert!(!entry(&s, "base:sample_case").provisional);
    assert_eq!(entry(&s, "base:sample_case").tier, None);
}

#[test]
fn capsule_caps_follow_register_text() {
    let s = shard();
    for (tier, cap) in [(5u8, 4_096u32), (6, 16_384), (7, 65_536)] {
        let e = entry(&s, &format!("base:bulk_capsule_t{tier}"));
        assert_eq!(e.fields["max_total"], json!(cap));
        assert_eq!(e.fields["max_kinds"], json!(32));
        assert_eq!(capsule_cap(tier), Some(cap));
    }
    assert!(Capsule::new(4).is_none() && Capsule::new(8).is_none());
}

#[test]
fn capsule_limits_kinds_and_total() {
    let mut c = Capsule::new(5).unwrap();
    // 32 种各 100 件 = 3,200 件，第 33 种被拒；清单按装入顺序。
    for k in 0..32u32 {
        assert_eq!(c.insert(k, 100), Ok(100));
    }
    assert_eq!(c.insert(99, 1), Err(CapsuleError::TooManyKinds));
    assert_eq!(c.contents().len(), 32);
    assert_eq!(c.contents()[0], (0, 100));
    assert_eq!(c.contents()[31], (31, 100));
    assert_eq!(c.total(), 3_200);
    // 已有种类可继续装，总量到 4,096 为止：只剩 896 的空间，装 1,000 只收 896。
    assert_eq!(c.insert(5, 1_000), Ok(896));
    assert_eq!(c.total(), 4_096);
    assert_eq!(c.insert(5, 1), Err(CapsuleError::Full));
    // 取空一种后清单少一项，空出新种类位。
    assert_eq!(c.take(7, 500), 100);
    assert_eq!(c.contents().len(), 31);
    assert_eq!(c.insert(99, 50), Ok(50));
    // t7 胶囊能装 65,536 件。
    let mut big = Capsule::new(7).unwrap();
    assert_eq!(big.insert(1, 70_000), Ok(65_536));
}

#[test]
fn crystal_exchange_is_one_way_and_gated() {
    let s = shard();
    let e = entry(&s, "base:star_mark_crystal");
    assert_eq!(e.fields["irreversible"], json!(true));
    // 燃烧档 5 每分钟耗 250 份：点火费 100 加 2,000 份，烧 8 分钟耗 2,000 份，得 2 点星痕（每 1,000 份 1 点）。
    let perks = Perks::default();
    let mut core = Core::new();
    core.feed(2_100);
    core.ignite(5, &perks).unwrap();
    core.burn(480_000, &perks);
    let mut points = core.points_earned(&perks);
    assert_eq!(points, 2);
    let mut cr = Crystals::default();
    assert_eq!(
        cr.exchange(false, true, &mut points, 1),
        Err(ExchangeError::NotLicensed)
    );
    assert_eq!(
        cr.exchange(true, false, &mut points, 1),
        Err(ExchangeError::NeedConfirm)
    );
    assert_eq!(
        cr.exchange(true, true, &mut points, 3),
        Err(ExchangeError::NeedPoints { missing: 1 })
    );
    assert_eq!((points, cr.held()), (2, 0));
    cr.exchange(true, true, &mut points, 2).unwrap();
    assert_eq!((points, cr.held()), (0, 2));
    // 稳定芯与汇聚芯各另耗 2 枚：2 枚只够做一件。
    assert!(cr.spend(2));
    assert!(!cr.spend(2));
    assert_eq!(cr.held(), 0);
}

fn furnace(rings: Rings) -> Resolver {
    let kind = SampleKind {
        item: 1,
        level: 1,
        yields: vec![Yield {
            item: 10,
            full: 100,
        }],
    };
    Resolver::new(rings, 3, kind)
}

#[test]
fn parallel_units_add_samples_and_power() {
    let s = shard();
    assert_eq!(
        entry(&s, "base:resolver_parallel_unit").fields["max_units"],
        json!(4)
    );
    let rings = Rings::new(1, 0, 0).unwrap();
    let r = furnace(rings);
    let mut p = Parallel::default();
    // 一级压缩环：1 份样本，功率 1,000 × (1 + 1) = 2,000 每秒。
    assert_eq!((p.samples(&rings), p.power_per_s(&rings)), (1, 2_000));
    p.install().unwrap();
    p.install().unwrap();
    // 加 2 个：3 份样本，功率 2,000 + 2 × 1,000 = 4,000，与三级压缩环 1,000 × (1 + 3) 相同。
    assert_eq!((p.samples(&rings), p.power_per_s(&rings)), (3, 4_000));
    assert_eq!(
        p.power_per_s(&rings),
        Rings::new(3, 0, 0).unwrap().power_per_s()
    );
    // 每批 600 秒：4,000 × 600 = 2,400,000 单位。
    assert_eq!(p.batch_energy(&rings), 2_400_000);
    // 至多 4 个。
    p.install().unwrap();
    p.install().unwrap();
    assert_eq!(p.install(), Err(UnitError::AtMax));
    assert_eq!(p.units(), 4);
    assert_eq!(p.remove(&r), Ok(()));
    assert_eq!(p.units(), 3);
}

#[test]
fn parallel_unit_cannot_be_removed_while_working() {
    let rings = Rings::new(1, 0, 0).unwrap();
    let mut r = furnace(rings);
    let mut p = Parallel::default();
    assert_eq!(p.remove(&r), Err(UnitError::None));
    p.install().unwrap();
    let intake = Intake {
        samples: 1,
        working_ml: 100_000,
        out_space_ml: 80_000,
    };
    r.start(&intake).unwrap();
    assert_eq!(p.remove(&r), Err(UnitError::Working));
    assert_eq!(p.units(), 1);
    // 批次完工后可取回。
    let (_, batch) = r.advance(600_000, true);
    assert!(batch.is_some());
    assert_eq!(p.remove(&r), Ok(()));
    assert_eq!(p.units(), 0);
}

#[test]
fn sample_case_keeps_regions_apart() {
    let s = shard();
    assert_eq!(
        entry(&s, "base:sample_case").fields["mix_regions"],
        json!(false)
    );
    let mut c = SampleCase::default();
    c.add(7, 3, 4).unwrap();
    c.add(2, 3, 5).unwrap();
    c.add(7, 3, 1).unwrap();
    assert_eq!((c.count(7), c.count(2)), (5, 5));
    assert_eq!(c.regions(), vec![2, 7]);
    // 同一区域的格子不能放另一个等级。
    assert_eq!(c.add(7, 4, 1), Err(CaseError::TierMismatch { held: 3 }));
    assert_eq!(c.count(7), 5);
    // 取空后该区域的格子消失。
    assert_eq!(c.take(2, 9), 5);
    assert_eq!(c.regions(), vec![7]);
    assert_eq!(c.take(2, 1), 0);
}

#[test]
fn feedstock_and_glass_follow_register_text() {
    let s = shard();
    let f = entry(&s, "base:star_fuel_feedstock");
    assert_eq!((f.tier, f.kind.as_str()), (Some(6), "item"));
    let g = entry(&s, "base:void_glass_plate");
    assert_eq!(g.tier, Some(6));
    assert_eq!(g.fields["transparent"], json!(true));
}

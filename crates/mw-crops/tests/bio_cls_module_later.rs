//! 后期模块玩法验收：读分片，驱动 `bio_cls_module_later` 公开接口。
//! 期望值取自登记册说明列，手工推导。

use mw_crops::bio_cls_module_later::*;
use mw_crops::{stage_ms, yield_percent};
use mw_genome::Climate;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const CYCLE_MS: u64 = 20_000;

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-cls-module-later/shard.json");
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

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-cls-module-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let s = shard();
    let have: BTreeSet<String> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 15);
    assert!(s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["provisional"] == true));
}

#[test]
fn ids_match_the_shard() {
    for f in [
        Frame::Humid,
        Frame::Mutate,
        Frame::Stable,
        Frame::Yield,
        Frame::Life,
        Frame::Climate,
    ] {
        assert_eq!(entry(f.id())["fields"]["durability"], 60, "{}", f.id());
    }
    for m in [
        ApiaryModule::Mutate,
        ApiaryModule::Stable,
        ApiaryModule::Pollinate,
        ApiaryModule::Sieve,
    ] {
        let e = entry(m.id());
        assert_eq!(e["fields"]["extra_power_per_s"], m.power_w(), "{}", m.id());
        assert_eq!(e["fields"]["max_count"], 1);
    }
    for m in [
        GreenhouseModule::Growth,
        GreenhouseModule::Fert,
        GreenhouseModule::Harvest,
    ] {
        let e = entry(m.id());
        assert_eq!(e["fields"]["extra_power_per_s"], m.power_w(), "{}", m.id());
        assert_eq!(e["fields"]["max_count"], m.max_count());
    }
    assert_eq!(entry(FarmModule::Crop.id())["tier"], 2);
    assert_eq!(
        entry(FarmModule::Tree.id())["fields"]["effect"]["manages"],
        "trees"
    );
    assert!(FarmModule::Tree.manages_trees() && !FarmModule::Crop.manages_trees());
}

#[test]
fn humid_frame_shifts_one_band_and_wears_one_per_cycle() {
    let e = entry("base:hive_frame_humid");
    assert_eq!(e["fields"]["wear_per_cycle"], 1);
    let c = Climate { temp: 2, humid: 0 };
    assert_eq!(
        frame_shift(Frame::Humid, c, 1),
        Climate { temp: 2, humid: 1 }
    );
    assert_eq!(frame_shift(Frame::Humid, c, -1), c, "夹在带内");
    assert_eq!(
        frame_shift(Frame::Humid, c, 5),
        Climate { temp: 2, humid: 1 },
        "只平移一档"
    );
    assert_eq!(
        frame_shift(Frame::Climate, c, -1),
        Climate { temp: 1, humid: 0 }
    );
    assert_eq!(frame_shift(Frame::Stable, c, 1), c);
    // 耐久 60：装入后 0 周期 60，10 周期 50，60 周期用尽。
    assert_eq!(frame_durability(1_000, 1_000), 60);
    assert_eq!(frame_durability(1_000, 1_000 + 10 * CYCLE_MS), 50);
    assert_eq!(frame_durability(1_000, 1_000 + 10 * CYCLE_MS - 1), 51);
    assert_eq!(frame_durability(0, 60 * CYCLE_MS), 0);
    assert!(frame_active(0, 59 * CYCLE_MS) && !frame_active(0, 60 * CYCLE_MS));
    assert_eq!(frame_durability(0, 100 * CYCLE_MS), 0);
    assert_eq!(frame_durability(5_000, 1_000), 60, "时钟回拨按零计");
}

#[test]
fn mutate_frame_scales_chance_and_cuts_life() {
    assert_eq!(frame_mutation_bp(1200, &[Frame::Mutate]), 1800);
    assert_eq!(frame_mutation_bp(901, &[Frame::Mutate]), 1351, "向下取整");
    assert_eq!(frame_mutation_bp(9000, &[Frame::Mutate]), 10_000, "上限");
    assert_eq!(frame_mutation_bp(1200, &[]), 1200);
    assert_eq!(frame_lifespan(10, &[Frame::Mutate]), 8);
    assert_eq!(frame_lifespan(10, &[Frame::Mutate, Frame::Life]), 12);
    assert_eq!(frame_lifespan(1, &[Frame::Mutate]), 0, "不低于 0");
    assert_eq!(frame_lifespan(10, &[Frame::Life]), 14);
}

#[test]
fn stable_frame_blocks_mutation_and_yield_frame_adds_twenty() {
    assert_eq!(frame_mutation_bp(1200, &[Frame::Stable]), 0);
    assert_eq!(frame_mutation_bp(1200, &[Frame::Stable, Frame::Mutate]), 0);
    assert_eq!(frame_yield_percent(&[Frame::Yield]), 120);
    assert_eq!(frame_yield_percent(&[Frame::Life]), 100);
}

#[test]
fn apiary_mutate_module_power_exclusion_and_mutagen() {
    let e = entry("base:apiary_module_mutate");
    assert_eq!(e["fields"]["extra_power_per_s"], 6);
    assert_eq!(e["fields"]["effect"]["mutagen_per"]["offspring"], 4);
    assert_eq!(apiary_install(&[], ApiaryModule::Mutate), Ok(()));
    assert_eq!(
        apiary_install(&[ApiaryModule::Mutate], ApiaryModule::Mutate),
        Err(InstallError::Duplicate)
    );
    assert_eq!(
        apiary_install(&[ApiaryModule::Mutate], ApiaryModule::Stable),
        Err(InstallError::Exclusive)
    );
    assert_eq!(
        apiary_install(
            &[ApiaryModule::Stable, ApiaryModule::Sieve],
            ApiaryModule::Mutate
        ),
        Err(InstallError::Exclusive)
    );
    assert_eq!(
        apiary_install(&[ApiaryModule::Mutate], ApiaryModule::Pollinate),
        Ok(())
    );
    let all = [
        ApiaryModule::Mutate,
        ApiaryModule::Pollinate,
        ApiaryModule::Sieve,
    ];
    assert_eq!(apiary_extra_power_w(&all), 6 + 4 + 2);
    assert_eq!(apiary_extra_power_w(&[ApiaryModule::Stable]), 2);
    assert_eq!(apiary_mutation_bp(1000, &[ApiaryModule::Mutate]), 1500);
    assert_eq!(apiary_mutation_bp(1000, &[ApiaryModule::Stable]), 0);
    // 每满 4 次后代 1 份诱变剂。
    assert_eq!(mutagen_due(0, 3), 0);
    assert_eq!(mutagen_due(0, 4), 1);
    assert_eq!(mutagen_due(3, 8), 2);
    assert_eq!(mutagen_due(4, 7), 0);
    assert_eq!(
        mutagen_due(0, 4) + mutagen_due(4, 9),
        mutagen_due(0, 9),
        "分段推进一致"
    );
}

#[test]
fn pollinate_and_sieve_modules_raise_outputs() {
    assert_eq!(pollination(&[]), (6, 800));
    assert_eq!(pollination(&[ApiaryModule::Pollinate]), (12, 1600));
    assert_eq!(pollen_output(&[]), (200, false));
    assert_eq!(pollen_output(&[ApiaryModule::Sieve]), (600, true));
}

#[test]
fn greenhouse_modules_power_pacing_fertilizer_and_harvest() {
    assert_eq!(greenhouse_extra_power_w(2, 1, 1), 16 + 4 + 12);
    assert_eq!(greenhouse_extra_power_w(5, 3, 2), 16 + 4 + 12, "按上限截断");
    assert_eq!(growth_pacing_percent(0), 100);
    assert_eq!(growth_pacing_percent(1), 75);
    // 基础 10 秒、长势 0：一个模块 7.5 秒。
    assert_eq!(stage_ms(10_000, 0, growth_pacing_percent(1)), 7_500);
    // 养分 40：缺 60，需 3 个 1/4 份；库存 2 时只补 2 个。
    assert_eq!(fert_top_up(40, 10), (100, 3));
    assert_eq!(fert_top_up(40, 2), (90, 2));
    assert_eq!(fert_top_up(100, 10), (100, 0));
    assert_eq!(fert_top_up(95, 10), (100, 1));
    assert_eq!(harvest_yield_percent(5, true), yield_percent(5) + 20);
    assert_eq!(harvest_yield_percent(5, false), 140);
}

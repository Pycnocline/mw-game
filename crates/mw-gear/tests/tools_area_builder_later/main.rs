//! 区域建造器后期组玩法验收：读分片，驱动 `tools_area_builder_later`。
//! 期望值取自说明列与设计稿验收样例（1000 块耗 50 秒 10000 能量、640 块料停在第 32 秒等），手工推导。

use mw_gear::tools_area_builder_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

fn load(name: &str) -> Value {
    let path = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    load("shards/tools-area-builder-later/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

fn rich() -> Limits {
    Limits {
        stock: u64::MAX,
        space: u64::MAX,
        energy: u64::MAX,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| {
                e.as_str()
                    .unwrap_or_else(|| e["id"].as_str().unwrap())
                    .to_owned()
            })
            .collect()
    };
    let want = ids(&load("shard-plan.json")["tools-area-builder-later"]);
    assert_eq!(want.len(), 11);
    assert_eq!(
        want,
        ids(&load("shards/tools-area-builder-later/shard.json")["entries"])
    );
}

#[test]
fn tiers_match_shard() {
    for t in Tier::ALL {
        let e = entry(t.id());
        let f = &e["fields"];
        assert_eq!(f["region_edge_limit"], t.edge_limit());
        assert_eq!(f["blocks_per_second"], t.base_rate());
        assert_eq!(f["energy_per_block"], ENERGY_PER_BLOCK);
        assert_eq!(f["line_tier"], t.unlock_line_tier());
        assert_eq!(f["provisional"], true);
    }
    // 三型满速 320 * 10 = 3200 每秒。
    assert_eq!(Builder::new(Tier::L3).power_per_s(), 3200);
    let r = Region::from_corners([0, 0, 0], [15, 15, 15]);
    assert!(r.fits(Tier::L1));
    assert!(!Region::from_corners([0, 0, 0], [16, 0, 0]).fits(Tier::L1));
    assert!(Region::from_corners([0, 0, 0], [31, 31, 31]).fits(Tier::L2));
    assert!(Region::from_corners([63, 63, 63], [0, 0, 0]).fits(Tier::L3));
}

#[test]
fn fill_1000_takes_50s_and_10000_energy() {
    let b = Builder::new(Tier::L1);
    let r = Region::from_corners([0, 0, 0], [9, 9, 9]);
    let o = advance(&b, Op::Fill, &r, rich(), 50_000);
    assert_eq!(
        (o.done, o.energy_used, o.elapsed_ms, o.stop),
        (1000, 10_000, 50_000, None)
    );
    // 时间不够只做一部分，不算停下。
    let o = advance(&b, Op::Fill, &r, rich(), 10_000);
    assert_eq!((o.done, o.stop), (200, None));
}

#[test]
fn fill_stops_when_stock_runs_out() {
    let b = Builder::new(Tier::L1);
    let r = Region::from_corners([0, 0, 0], [9, 9, 9]);
    let lim = Limits {
        stock: 640,
        ..rich()
    };
    let o = advance(&b, Op::Fill, &r, lim, 60_000);
    assert_eq!(o.done, 640);
    assert_eq!(o.elapsed_ms, 32_000);
    assert_eq!(o.stop, Some(Stop::Stock { missing: 360 }));
}

#[test]
fn clear_stops_when_space_runs_out_and_link_extends_it() {
    let r = Region::from_corners([0, 0, 0], [9, 9, 9]);
    let mut b = Builder::new(Tier::L1);
    let space = b.usable(10 * 64, 5000); // 没装接口件，只算背包
    let o = advance(&b, Op::Clear, &r, Limits { space, ..rich() }, 60_000);
    assert_eq!(
        (o.done, o.stop),
        (640, Some(Stop::Space { remaining: 360 }))
    );
    b.link = true;
    assert_eq!(b.usable(640, 5000), 5640);
    let o = advance(
        &b,
        Op::Clear,
        &r,
        Limits {
            space: b.usable(640, 5000),
            ..rich()
        },
        60_000,
    );
    assert_eq!((o.done, o.stop), (1000, None));
}

#[test]
fn replace_needs_both_and_energy_can_stop() {
    let b = Builder::new(Tier::L1);
    let r = Region::from_corners([0, 0, 0], [9, 0, 0]);
    let o = advance(
        &b,
        Op::Replace,
        &r,
        Limits {
            stock: 10,
            space: 4,
            energy: 1000,
        },
        60_000,
    );
    assert_eq!((o.done, o.stop), (4, Some(Stop::Space { remaining: 6 })));
    let o = advance(
        &b,
        Op::Fill,
        &r,
        Limits {
            energy: 55,
            ..rich()
        },
        60_000,
    );
    assert_eq!((o.done, o.energy_used, o.stop), (5, 50, Some(Stop::Energy)));
    let o = advance(
        &b,
        Op::Copy,
        &r,
        Limits {
            stock: 0,
            space: 0,
            energy: 0,
        },
        0,
    );
    assert_eq!((o.done, o.energy_used, o.stop), (10, 0, None));
}

#[test]
fn upgrades_double_rate_halve_energy_max_two() {
    let rate = entry("base:area_upgrade_rate");
    let saving = entry("base:area_upgrade_saving");
    assert_eq!(rate["fields"]["rate_multiplier"], 2);
    assert_eq!(saving["fields"]["energy_per_block_divisor"], 2);
    assert_eq!(saving["fields"]["conflicts_with_rate"], false);
    assert_eq!(
        entry("base:area_upgrade_blank")["fields"]["max_per_builder"],
        UPGRADE_SLOTS
    );

    let mut b = Builder::new(Tier::L2);
    b.install(Upgrade::Rate).unwrap();
    assert_eq!(
        (b.rate(), b.energy_per_block(), b.power_per_s()),
        (160, 10, 1600)
    );
    assert_eq!(b.install(Upgrade::Rate), Err(UpgradeError::Duplicate));
    b.install(Upgrade::Saving).unwrap();
    assert_eq!(
        (b.rate(), b.energy_per_block(), b.power_per_s()),
        (160, 5, 800)
    );
    assert_eq!(b.upgrades.len(), 2);
    let slots = Builder {
        upgrades: vec![Upgrade::Rate, Upgrade::Saving],
        ..b.clone()
    };
    let mut full = slots.clone();
    assert_eq!(full.install(Upgrade::Saving), Err(UpgradeError::Duplicate));
    // 一格 1000 块：增速后 160 每秒，用时向上取整 6250 毫秒，耗能 5000。
    let r = Region::from_corners([0, 0, 0], [9, 9, 9]);
    let o = advance(&b, Op::Fill, &r, rich(), 60_000);
    assert_eq!((o.elapsed_ms, o.energy_used), (6250, 5000));
}

mod modes_undo;

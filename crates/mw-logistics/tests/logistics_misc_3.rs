//! 物流零散条目 3 内容组玩法验收：读分片，驱动 `logistics_misc_3`。
//! 期望值按 Issue 说明列手工推导：陶罐 12,000、铜罐 36,000、钢罐 96,000 毫升，
//! 耐温常温、中温、高温，升级后液体保留。

use mw_logistics::logistics_misc_3::*;
use mw_logistics::store::Tank;
use mw_logistics::tier::Heat;
use mw_logistics::Blocked;
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里 `"<组>": [ ... ]` 数组内的全部字符串。
fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&data("shards/logistics-misc-3/shard.json"));
    let plan = plan_ids(&data("shard-plan.json"), "logistics-misc-3");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 12);
    assert!(std::path::Path::new(&format!(
        "{}/../mw-content/data/shards/logistics-misc-3/README.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .is_file());
}

#[test]
fn shard_records_description_numbers() {
    let t = data("shards/logistics-misc-3/shard.json");
    assert!(entry_text(&t, "base:tank_t1").contains("\"capacity_ml\": 36000"));
    assert!(entry_text(&t, "base:tank_t2").contains("\"capacity_ml\": 96000"));
    assert!(entry_text(&t, "base:tank_upgrade_t1").contains("\"to_tier\": 2"));
}

#[test]
fn capacities_and_ratings_by_tier() {
    assert_eq!(
        [0, 1, 2, 3].map(tank_capacity),
        [Some(12_000), Some(36_000), Some(96_000), None]
    );
    assert_eq!(tank_rating(0), Some(Heat::Ambient));
    assert_eq!(tank_rating(1), Some(Heat::Warm));
    assert_eq!(tank_rating(2), Some(Heat::Hot));
    assert_eq!(tank_rating(3), None);
    assert_eq!(new_tank(2).unwrap().capacity(), 96_000);
}

#[test]
fn a_hot_fluid_needs_a_better_liner() {
    let mut t0 = new_tank(0).unwrap();
    assert_eq!(
        fill_rated(&mut t0, 0, 1, Heat::Warm, 100),
        Err(Blocked::TooHot)
    );
    assert_eq!(t0.amount(), 0);
    assert_eq!(fill_rated(&mut t0, 0, 1, Heat::Ambient, 100), Ok(100));
    let mut t1 = new_tank(1).unwrap();
    assert_eq!(fill_rated(&mut t1, 1, 2, Heat::Warm, 100), Ok(100));
    assert_eq!(
        fill_rated(&mut t1, 1, 2, Heat::Hot, 100),
        Err(Blocked::TooHot)
    );
    let mut t2 = new_tank(2).unwrap();
    assert_eq!(fill_rated(&mut t2, 2, 3, Heat::Hot, 100), Ok(100));
    assert_eq!(
        fill_rated(&mut t2, 2, 3, Heat::Extreme, 100),
        Err(Blocked::TooHot)
    );
    // 单个罐只装一种液体。
    assert_eq!(
        fill_rated(&mut t2, 2, 4, Heat::Ambient, 1),
        Err(Blocked::FluidMismatch)
    );
}

#[test]
fn upgrade_goes_one_tier_up_and_keeps_the_liquid() {
    let mut clay = new_tank(0).unwrap();
    clay.fill(7, 11_000).unwrap();
    assert!(upgrade_tank(&clay, 1).is_none(), "wrong kit");
    let copper = upgrade_tank(&clay, 0).unwrap();
    assert_eq!(copper.capacity(), 36_000);
    assert_eq!(copper.contents(), Some((7, 11_000)));
    let steel = upgrade_tank(&copper, 1).unwrap();
    assert_eq!(steel.capacity(), 96_000);
    assert_eq!(steel.contents(), Some((7, 11_000)));
    assert!(upgrade_tank(&steel, 2).is_none(), "steel is the top");
    assert_eq!(clay.amount(), 11_000, "the old tank is untouched");
}

#[test]
fn chest_frame_fits_its_own_tier() {
    assert!(frame_fits(0, 0) && frame_fits(3, 3));
    assert!(!frame_fits(1, 2) && !frame_fits(4, 4));
}

#[test]
fn gauge_reads_thousandths() {
    let mut t = Tank::new(36_000);
    assert_eq!(gauge_permille(&t), 0);
    t.fill(1, 9_000).unwrap();
    assert_eq!(gauge_permille(&t), 250);
    t.fill(1, 100).unwrap();
    // 9,100 / 36,000 = 252.77…，向下取整。
    assert_eq!(gauge_permille(&t), 252);
    t.fill(1, 100_000).unwrap();
    assert_eq!(gauge_permille(&t), 1_000);
    assert_eq!(gauge_permille(&Tank::new(0)), 0);
}

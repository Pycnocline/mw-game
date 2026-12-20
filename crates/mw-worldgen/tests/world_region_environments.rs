//! 外域环境内容组玩法验收：读分片，驱动 `world_region_environments`。
//! 期望值按设计文档 region-environments.md 的验收样例手工推导，不取自被测实现。

use mw_worldgen::world_region_environments::*;
use std::collections::BTreeSet;
use std::path::Path;

/// 样例外域：炽、无、辐照 2。
const HOT: RegionEnv = RegionEnv {
    temp: Temp::Hot,
    pressure: Pressure::None,
    radiation: 2,
};

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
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
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

fn read_shard() -> String {
    std::fs::read_to_string(shard_path("shards/world-region-environments/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-region-environments");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 46);
    assert!(Path::new(&shard_path("shards/world-region-environments/README.md")).is_file());
}

fn suit(insulation: bool, seal: bool, shield: u8) -> Suit {
    Suit {
        insulation,
        seal,
        shield,
    }
}

#[test]
fn drain_is_one_plus_unprotected_levels() {
    // 隔热 + 密封 + 1 级屏蔽：缺 1 级辐照，每秒 2。
    assert_eq!(drain_per_s(&HOT, &suit(true, true, 1)), 2);
    assert_eq!(drain_per_s(&HOT, &suit(true, true, 2)), 1);
    // 没有隔热部件：温度带不匹配 1 级，每秒 3。
    assert_eq!(drain_per_s(&HOT, &suit(false, true, 1)), 3);
    assert_eq!(drain_per_s(&HOT, &suit(false, false, 0)), 1 + 1 + 1 + 2);
    // 本土没有消耗以外的等级。
    assert_eq!(drain_per_s(&HOME, &suit(false, false, 0)), 1);
    // 屏蔽超过需要不会减少基础消耗。
    assert_eq!(drain_per_s(&HOT, &suit(true, true, 3)), 1);
}

#[test]
fn outdoors_200s_then_shelter_recovers_20_per_second() {
    let s = suit(true, true, 1);
    let mut q = Quota::full();
    assert_eq!(q.units(), 600);
    assert_eq!(q.step(&HOT, &s, Place::Outdoors, 200_000), None);
    assert_eq!(q.units(), 200);
    q.step(&HOT, &s, Place::Shelter, 10_000);
    assert_eq!(q.units(), 400);
    q.step(&HOT, &s, Place::Shelter, 10_000);
    assert_eq!(q.units(), 600);
    // 回满后不超过上限。
    q.step(&HOT, &s, Place::Shelter, 60_000);
    assert_eq!(q.units(), 600);
}

#[test]
fn level_two_shield_stays_600s_and_missing_insulation_200s() {
    let mut q = Quota::full();
    assert_eq!(
        q.step(&HOT, &suit(true, true, 2), Place::Outdoors, 599_999),
        None
    );
    assert_eq!(
        q.step(&HOT, &suit(true, true, 2), Place::Outdoors, 1),
        Some(1)
    );
    assert_eq!(q.units(), 0);
    let mut q = Quota::full();
    assert_eq!(
        q.step(&HOT, &suit(false, true, 1), Place::Outdoors, 200_000),
        Some(200_000)
    );
    // 到 0 之后不重复触发，也不继续消耗。
    assert_eq!(
        q.step(&HOT, &suit(false, true, 1), Place::Outdoors, 5_000),
        None
    );
    assert_eq!(q.units(), 0);
    // 回舱后开始恢复。
    q.step(&HOT, &suit(false, true, 1), Place::Shelter, 1_000);
    assert_eq!(q.units(), 20);
}

#[test]
fn recall_time_is_offset_within_the_step() {
    let mut q = Quota::full();
    // 先走 100 秒（每秒 3，剩 300），再给 150 秒：到 100 秒处耗尽。
    let s = suit(false, true, 1);
    assert_eq!(q.step(&HOT, &s, Place::Outdoors, 100_000), None);
    assert_eq!(q.step(&HOT, &s, Place::Outdoors, 150_000), Some(100_000));
}

#[test]
fn step_size_does_not_change_the_result() {
    let s = suit(true, false, 1);
    let run = |dt: u64| {
        let mut q = Quota::full();
        let mut recalled = None;
        let mut t = 0;
        while t < 300_000 && recalled.is_none() {
            let place = if (t / 50_000) % 3 == 2 {
                Place::Shelter
            } else {
                Place::Outdoors
            };
            let step = dt.min(50_000 - t % 50_000);
            if let Some(off) = q.step(&HOT, &s, place, step) {
                recalled = Some(t + off);
            }
            t += step;
        }
        (q, recalled)
    };
    assert_eq!(run(1), run(50_000));
    assert_eq!(run(7), run(50_000));
}

#[test]
fn crusher_outdoors_reports_shield_missing_two_levels() {
    // 只装隔热套和密封壳：提示“屏蔽层缺 2 级”。
    let m = fit_check(&HOT, true, true, 0, false);
    assert_eq!(m, [Missing::Shield(2)]);
    assert_eq!(m[0].message(), "屏蔽层缺 2 级");
    assert_eq!(
        fit_check(&HOT, false, false, 0, false),
        [Missing::Insulation, Missing::Seal, Missing::Shield(2)]
    );
    // 放进密封舱后只需 2 级屏蔽层。
    assert_eq!(fit_check(&HOT, false, false, 0, true), [Missing::Shield(2)]);
    assert_eq!(fit_check(&HOT, false, false, 1, true), [Missing::Shield(1)]);
    assert!(fit_check(&HOT, false, false, 2, true).is_empty());
    assert!(fit_check(&HOT, true, true, 2, false).is_empty());
    assert!(fit_check(&HOME, false, false, 0, false).is_empty());
}

#[test]
fn gas_volume_rounds_up_to_hundreds() {
    assert_eq!(gas_per_min(1), 1);
    assert_eq!(gas_per_min(100), 1);
    assert_eq!(gas_per_min(101), 2);
    // 250 格按 300 计，每分钟 3 份。
    assert_eq!(gas_per_min(250), 3);
    assert_eq!(gas_per_min(0), 0);
}

#[test]
fn cabin_gas_matches_design_sample() {
    let min = 60_000;
    // 一小时全程密封：180 份。
    let mut full = Cabin::new(250);
    full.step(true, 60 * min);
    assert_eq!(full.consumed_units(), 180);
    // 第 30 分钟拆壁，第 40 分钟补上：0 至 60 分钟共 150 份，破损的 10 分钟不耗气。
    let mut c = Cabin::new(250);
    let mut running = vec![];
    for (sealed, mins) in [(true, 30), (false, 10), (true, 20)] {
        c.step(sealed, mins * min);
        // 舱内只适配了辐照的设备：密封时可开工，失封时回到户外规则而暂停。
        running.push(fit_check(&HOT, false, false, 2, sealed).is_empty());
    }
    assert_eq!(c.consumed_units(), 150);
    assert_eq!(running, [true, false, true]);
}

#[test]
fn cabin_remainders_survive_small_steps() {
    // 1 份/分钟的小舱：每步 1 秒，60 步正好 1 份，余数不丢。
    let mut c = Cabin::new(100);
    for _ in 0..59 {
        c.step(true, 1000);
    }
    assert_eq!(c.consumed_units(), 0);
    c.step(true, 1000);
    assert_eq!(c.consumed_units(), 1);
}

#[test]
fn region_declaration_must_differ_from_open_regions() {
    let near = RegionEnv {
        temp: Temp::Cold,
        pressure: Pressure::Thin,
        radiation: 0,
    };
    let open = [HOME, near];
    assert!(declaration_ok(&HOT, &open));
    assert!(!declaration_ok(&near, &open));
    assert!(!declaration_ok(&HOME, &open));
    // 只在辐照上不同也算不同。
    assert!(declaration_ok(
        &RegionEnv {
            radiation: 1,
            ..HOME
        },
        &[HOME]
    ));
    assert!(!declaration_ok(
        &RegionEnv {
            radiation: 4,
            ..near
        },
        &[HOME]
    ));
}

#[test]
fn shard_numbers_match_rules() {
    let t = read_shard();
    let core = entry_text(&t, "base:suit_core");
    assert!(core.contains(&format!("\"quota_cap\": {QUOTA_CAP}")));
    assert!(core.contains(&format!("\"recover_per_s_in_shelter\": {RECOVER_PER_S}")));
    assert!(entry_text(&t, "base:hab_gas_supply").contains("\"gas_per_min_per_100_cells\": 1"));
    for n in 1..=3 {
        for id in [
            format!("base:suit_shield_t{n}"),
            format!("base:adapter_shield_t{n}"),
        ] {
            let e = entry_text(&t, &id);
            assert!(
                e.contains(&format!("\"levels\": {n}")) && e.contains(&format!("\"tier\": {n}")),
                "{id}"
            );
        }
    }
    for (id, tier) in [
        ("deco_near_brick", 1),
        ("deco_far_lamp", 2),
        ("deco_deep_slab", 3),
        ("deco_hab_vent", 2),
    ] {
        assert!(
            entry_text(&t, &format!("base:{id}")).contains(&format!("\"tier\": {tier}")),
            "{id}"
        );
    }
    assert!(entry_text(&t, "base:capsule_homing").contains("\"keeps_inventory\": true"));
}

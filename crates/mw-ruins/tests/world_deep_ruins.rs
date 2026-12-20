//! 分层遗迹内容组玩法验收：读分片，驱动 `world_deep_ruins`。
//! 期望值按设计文档 deep-ruins.md 的验收样例手工推导，不取自被测实现。

use mw_ruins::world_deep_ruins::*;
use mw_ruins::{anchor_in_cell, chest_loot, plan_ruin, LootCfg, RuinConfig, SeededRolls};
use mw_worldgen::terrain::HeightSource;
use std::collections::BTreeSet;
use std::path::Path;

struct Flat;
impl HeightSource for Flat {
    fn surface(&self, _: i64, _: i64, _: i64) -> i64 {
        70
    }
}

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
    std::fs::read_to_string(shard_path("shards/world-deep-ruins/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-deep-ruins");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 16);
    assert!(Path::new(&shard_path("shards/world-deep-ruins/README.md")).is_file());
}

// 测试配方：旧电机由 2 份铜线、1 份钢、1 份磁体制成，1 份 = 120 微份。
const MOTOR: [(&str, u64); 3] = [("copper_wire", 240), ("steel", 120), ("magnet", 120)];

fn entry(name: &str, micro: u64) -> (String, u64) {
    (name.to_owned(), micro)
}

#[test]
fn three_motors_refund_three_wire_and_half_units_of_the_rest() {
    let r = dismantle(&MOTOR, 3);
    // 铜线 3 份 = 360 微份，钢 180 微份，磁体 180 微份。
    assert_eq!(
        r,
        [
            entry("copper_wire", 360),
            entry("steel", 180),
            entry("magnet", 180)
        ]
    );
    assert_eq!(r[0].1 / MICRO_PER_UNIT, 3);
}

#[test]
fn one_motor_refunds_half_not_zero() {
    let r = dismantle(&MOTOR, 1);
    assert_eq!(
        r,
        [
            entry("copper_wire", 120),
            entry("steel", 60),
            entry("magnet", 60)
        ]
    );
    assert!(dismantle(&MOTOR, 0).is_empty());
}

#[test]
fn odd_micro_totals_round_down_once_per_batch() {
    // 3 微份的材料：1 个返 1，4 个返 6，不会逐件取整丢失。
    assert_eq!(dismantle(&[("x", 3)], 1), [entry("x", 1)]);
    assert_eq!(dismantle(&[("x", 3)], 4), [entry("x", 6)]);
    assert!(dismantle(&[("x", 1)], 1).is_empty());
}

#[test]
fn level_one_tool_reaches_layer_two_but_not_three() {
    assert_eq!(open_layer(0, 1), Ok(()));
    assert_eq!(open_layer(1, 1), Ok(()));
    assert_eq!(open_layer(1, 2), Ok(()));
    let err = open_layer(1, 3).unwrap_err();
    assert_eq!(err, DoorError::NeedLevel(2));
    assert_eq!(err.message(), "需要能级 2 的切割工具");
    assert_eq!(open_layer(0, 2), Err(DoorError::NeedLevel(1)));
    assert_eq!(open_layer(2, 4), Err(DoorError::NeedLevel(3)));
    assert_eq!(open_layer(3, 4), Ok(()));
    assert_eq!(open_layer(9, 5), Err(DoorError::BadLayer));
    assert_eq!(open_layer(9, 0), Err(DoorError::BadLayer));
    assert_eq!([0, 1, 2, 3, 9].map(deepest_layer), [1, 2, 3, 4, 4]);
}

#[test]
fn shard_cut_tools_open_what_the_rules_allow() {
    let t = read_shard();
    for (id, level, layers) in [
        ("base:cut_tool_t1", 1u8, "[2]"),
        ("base:cut_tool_t2", 2, "[2,3]"),
        ("base:cut_tool_t3", 3, "[2,3,4]"),
    ] {
        assert_eq!(cut_tool_level(id), Some(level));
        // 去掉空白后再核对，不依赖缩进排版。
        let e: String = entry_text(&t, id).split_whitespace().collect();
        assert!(e.contains(&format!("\"level\":{level}")), "{id}");
        assert!(
            e.contains(&format!("\"opens_layers\":{layers}")),
            "{id}\n{e}"
        );
        // 数据里列出的层与规则一致：能进的封门层数量等于最深层减 1。
        let opened: Vec<u8> = (2..=4).filter(|l| open_layer(level, *l).is_ok()).collect();
        assert_eq!(opened.len() as u8, deepest_layer(level) - 1);
    }
    assert_eq!(cut_tool_level("base:cut_tool_t4"), None);
}

fn dep(x: i64, z: i64, main: &str) -> ArchiveDeposit {
    ArchiveDeposit {
        pos: [x, 30, z],
        main: main.to_owned(),
    }
}

#[test]
fn archive_marks_the_three_nearest_deposits() {
    let all = [
        dep(100, 0, "far"),
        dep(10, 0, "a"),
        dep(0, -20, "b"),
        dep(0, 30, "c"),
        dep(-5, 5, "d"),
    ];
    // 距原点的平方距离：50(d)、100(a)、400(b)、900(c)、10000(far)。
    let got = archive_targets([0, 64, 0], &all);
    assert_eq!(got.len(), ARCHIVE_MARKS);
    let mains: Vec<_> = got.iter().map(|d| d.main.as_str()).collect();
    assert_eq!(mains, ["d", "a", "b"]);
    assert_eq!(archive_targets([0, 0, 0], &all[..2]).len(), 2);
    assert!(archive_targets([0, 0, 0], &[]).is_empty());
}

#[test]
fn archive_ties_break_by_position_and_ignore_input_order() {
    let a = [
        dep(5, 0, "e"),
        dep(-5, 0, "w"),
        dep(0, 5, "s"),
        dep(0, -5, "n"),
    ];
    let mut b = a.clone();
    b.reverse();
    let (ra, rb) = (
        archive_targets([0, 0, 0], &a),
        archive_targets([0, 0, 0], &b),
    );
    assert_eq!(ra, rb);
    // 坐标升序：(-5,_,0)、(0,_,-5)、(0,_,5)。
    let mains: Vec<_> = ra.iter().map(|d| d.main.as_str()).collect();
    assert_eq!(mains, ["w", "n", "s"]);
}

fn plans(seed: i64) -> Vec<mw_ruins::RuinPlan> {
    let cfg = RuinConfig::default();
    let r = SeededRolls { seed };
    let mut v = vec![];
    for cx in -6..6 {
        for cz in -6..6 {
            if let Some(a) = anchor_in_cell(&cfg, &r, &Flat, seed, cx, cz) {
                v.push(plan_ruin(a, &r, cx, cz));
            }
        }
    }
    v
}

#[test]
fn same_seed_gives_identical_layer_two_chests() {
    let cfg = LootCfg::default();
    let loots = |seed| {
        let r = SeededRolls { seed };
        plans(seed)
            .iter()
            .flat_map(|p| [0u8, 1].map(|c| chest_loot(p, &r, 2, c, &cfg)))
            .collect::<Vec<_>>()
    };
    let (a, b) = (loots(42), loots(42));
    assert!(!a.is_empty());
    assert_eq!(a, b);
    assert_ne!(a, loots(43));
}

#[test]
fn chest_loot_items_are_covered_by_the_shard() {
    let ids = shard_ids(&read_shard());
    let cfg = LootCfg::default();
    let r = SeededRolls { seed: 7 };
    let mut seen = BTreeSet::new();
    for p in plans(7) {
        for layer in 1..=4 {
            for chest in 0..2 {
                for s in chest_loot(&p, &r, layer, chest, &cfg) {
                    seen.insert(s.item);
                }
            }
        }
    }
    for item in seen.iter().filter(|i| i.contains("scrap")) {
        assert!(ids.contains(*item), "{item}");
    }
    assert!(seen.iter().any(|i| i.contains("scrap")));
}

#[test]
fn shard_tiers_and_flags() {
    let t = read_shard();
    for n in ["gear", "motor", "board"] {
        let e = entry_text(&t, &format!("base:item_ruin_scrap_{n}"));
        assert!(e.contains("\"tier\": 0") && e.contains("\"dismantle_only\": true"));
    }
    for n in ["coil", "valve", "casing"] {
        assert!(entry_text(&t, &format!("base:item_ruin_scrap_{n}")).contains("\"tier\": 1"));
    }
    assert!(entry_text(&t, "base:ruin_archive").contains("\"marks_deposits\": 3"));
    let d = entry_text(&t, "base:ruin_dismantler");
    assert!(d.contains("\"provisional\": true") && d.contains("\"micro_per_unit\": 120"));
}

//! 试验地块内容组玩法验收：读分片，驱动 `world_pocket_plots`。
//! 期望值按设计文档 pocket-plots.md 的验收样例与 Issue 说明列手工推导，不取自被测实现。

use mw_ruins::world_pocket_plots::*;
use std::collections::BTreeSet;
use std::path::Path;

const MIN: [i64; 3] = [-100, 10, 200];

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
    std::fs::read_to_string(shard_path("shards/world-pocket-plots/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-pocket-plots");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 15);
    assert!(Path::new(&shard_path("shards/world-pocket-plots/README.md")).is_file());
}

#[test]
fn boundary_encloses_exactly_64_cubed_usable_space() {
    let mut usable = 0u64;
    let mut shell = 0u64;
    for dx in -2..=65 {
        for dy in -2..=65 {
            for dz in -2..=65 {
                let p = [MIN[0] + dx, MIN[1] + dy, MIN[2] + dz];
                match plot_block_at(MIN, 1, p) {
                    None => {}
                    Some(PlotBlock::Boundary) => shell += 1,
                    Some(_) => usable += 1,
                }
            }
        }
    }
    assert_eq!(usable, 64 * 64 * 64);
    // 外壳是 66³ 减去内部 64³。
    assert_eq!(shell, 66 * 66 * 66 - 64 * 64 * 64);
    // 壳外一格没有方块。
    assert_eq!(plot_block_at(MIN, 1, [MIN[0] - 2, MIN[1], MIN[2]]), None);
    assert_eq!(plot_block_at(MIN, 1, [MIN[0] + 65, MIN[1], MIN[2]]), None);
    assert_eq!(
        plot_block_at(MIN, 1, [MIN[0] + 64, MIN[1] + 5, MIN[2] + 5]),
        Some(PlotBlock::Boundary)
    );
    assert_eq!(
        plot_block_at(MIN, 1, [MIN[0] + 63, MIN[1] + 5, MIN[2] + 5]),
        Some(PlotBlock::Open)
    );
}

#[test]
fn floor_layers_are_selectable_and_empty_plot_marks_the_bottom() {
    let at = |layers, y| plot_block_at(MIN, layers, [MIN[0] + 5, MIN[1] + y, MIN[2] + 5]);
    // 1 层：只有最底下一层是平地。
    assert_eq!(at(1, 0), Some(PlotBlock::Floor));
    assert_eq!(at(1, 1), Some(PlotBlock::Open));
    // 3 层：第 0、1、2 层是平地，第 3 层起空位。
    assert_eq!(
        [0, 1, 2, 3].map(|y| at(3, y)),
        [
            Some(PlotBlock::Floor),
            Some(PlotBlock::Floor),
            Some(PlotBlock::Floor),
            Some(PlotBlock::Open)
        ]
    );
    // 空地块：底面是空域标记，其上都是空位。
    assert_eq!(at(0, 0), Some(PlotBlock::VoidFill));
    assert_eq!(at(0, 1), Some(PlotBlock::Open));
    // 层数不会越出地块：255 层按 64 层算，整个可用空间都是平地，顶上仍是边界。
    assert_eq!(at(255, 63), Some(PlotBlock::Floor));
    assert_eq!(at(255, 64), Some(PlotBlock::Boundary));
    // 同输入同结果。
    assert_eq!(at(2, 1), at(2, 1));
}

#[test]
fn door_needs_level_one() {
    assert!(!door_allows(0));
    assert!(door_allows(1));
    assert!(door_allows(7));
}

#[test]
fn report_matches_design_sample_level_two_two_stations() {
    // 二级样机、2 个工位，冲压 1,000 件，每批 100 件、常规档 10 秒。
    // 10 批分 5 轮，每轮 10 秒；2 个工位同时工作峰值 40，即每工位 20；总能耗 40 × 50 = 2,000。
    let spec = OrderSpec {
        items: 1000,
        batch: 100,
        batch_secs: 10,
        stations: 2,
        power_per_station: 20,
    };
    let r = report(&spec).unwrap();
    assert_eq!(
        r,
        Report {
            first_secs: 10,
            total_secs: 50,
            peak_power: 40,
            energy: 2000
        }
    );
    // 虚拟可用功率 80：峰值 40 足够。
    let grid = VirtualPower {
        level: 2,
        available: 80,
    };
    assert_eq!(grid.supply(r.peak_power), Ok(()));
    // 把电源调到 30：缺口 10。
    assert_eq!(
        VirtualPower {
            level: 2,
            available: 30
        }
        .supply(r.peak_power),
        Err(10)
    );
    assert_eq!(
        VirtualPower {
            level: 2,
            available: 40
        }
        .supply(40),
        Ok(())
    );
}

#[test]
fn report_handles_partial_batches_and_idle_stations() {
    // 250 件每批 100：3 批，3 个工位够用，一轮 10 秒完成，峰值 3 × 20。
    let spec = OrderSpec {
        items: 250,
        batch: 100,
        batch_secs: 10,
        stations: 4,
        power_per_station: 20,
    };
    let r = report(&spec).unwrap();
    assert_eq!(
        (r.first_secs, r.total_secs, r.peak_power, r.energy),
        (10, 10, 60, 600)
    );
    // 单工位：3 轮 30 秒，峰值 20。
    let one = OrderSpec {
        stations: 1,
        ..spec
    };
    let r = report(&one).unwrap();
    assert_eq!((r.total_secs, r.peak_power, r.energy), (30, 20, 600));
    assert_eq!(report(&OrderSpec { items: 0, ..spec }), None);
    assert_eq!(
        report(&OrderSpec {
            stations: 0,
            ..spec
        }),
        None
    );
    assert_eq!(report(&OrderSpec { batch: 0, ..spec }), None);
}

#[test]
fn exit_filter_lists_what_was_removed() {
    // 设计样例：生产 100 个虚拟齿轮后离开，被移除并提示。
    assert_eq!(
        exit_notice(&[("齿轮", 100)]).as_deref(),
        Some("已移除虚拟物品：齿轮 ×100")
    );
    assert_eq!(
        exit_notice(&[("齿轮", 100), ("铜线", 3), ("空", 0)]).as_deref(),
        Some("已移除虚拟物品：齿轮 ×100，铜线 ×3")
    );
    assert_eq!(exit_notice(&[]), None);
}

#[test]
fn blueprint_export_is_relative_sorted_and_places_anywhere() {
    let placed = [
        ([MIN[0] + 5, MIN[1] + 1, MIN[2] + 2], "base:press"),
        ([MIN[0], MIN[1] + 1, MIN[2]], "base:belt"),
        ([MIN[0] + 64, MIN[1], MIN[2]], "base:outside"),
        ([MIN[0] - 1, MIN[1], MIN[2]], "base:outside"),
    ];
    let bp = export_blueprint(MIN, &placed);
    assert_eq!(
        bp,
        [
            ([0, 1, 0], "base:belt".to_owned()),
            ([5, 1, 2], "base:press".to_owned()),
        ]
    );
    let built = place_blueprint([1000, 64, -50], &bp);
    assert_eq!(
        built,
        [
            ([1000, 65, -50], "base:belt".to_owned()),
            ([1005, 65, -48], "base:press".to_owned()),
        ]
    );
    // 顺序无关。
    let rev: Vec<_> = placed.iter().rev().copied().collect();
    assert_eq!(export_blueprint(MIN, &rev), bp);
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    assert!(entry_text(&t, "base:plot_boundary").contains("\"breakable\": false"));
    assert!(entry_text(&t, "base:plot_door").contains(&format!("\"min_level\": {DOOR_LEVEL}")));
    let size: String = entry_text(&t, "base:plot_boundary")
        .split_whitespace()
        .collect();
    assert!(size.contains(&format!("\"plot_size\":[{0},{0},{0}]", PLOT_SIZE)));
    assert!(entry_text(&t, "base:plot_virtual_bin").contains("\"limit\": \"none\""));
    assert!(entry_text(&t, "base:void_fill").contains("\"interactive\": false"));
}

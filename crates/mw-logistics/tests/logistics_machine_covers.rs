//! 面件内容组玩法验收：读分片，驱动 `logistics_machine_covers`。
//! 期望值由 Issue 说明列（4 件每秒、1,000 毫升每秒、每级加倍、每次最多 16 件、0 至 15）独立推导。

use mw_logistics::logistics_machine_covers::*;
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::Stack;
use std::collections::BTreeSet;

fn data_path(name: &str) -> String {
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

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

fn read_shard() -> String {
    std::fs::read_to_string(data_path("shards/logistics-machine-covers/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(shard, plan_ids(&plan_text, "logistics-machine-covers"));
    assert_eq!(shard.len(), 19);
    assert!(
        std::path::Path::new(&data_path("shards/logistics-machine-covers/README.md")).is_file()
    );
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    for tier in 0..4u8 {
        let push = entry_text(&t, &format!("base:cover_push_t{tier}"));
        assert!(push.contains(&format!("\"per_second\": {}", push_per_second(tier))));
        let pump = entry_text(&t, &format!("base:cover_pump_t{tier}"));
        assert!(pump.contains(&format!("\"ml_per_second\": {}", pump_ml_per_second(tier))));
    }
    assert!(entry_text(&t, "base:cover_meter").contains("\"max_per_action\": 16"));
    assert!(entry_text(&t, "base:cover_signal").contains("\"strength_max\": 15"));
    assert!(entry_text(&t, "base:tool_config_copy").contains("\"provisional\": true"));
}

#[test]
fn rates_double_per_tier() {
    let items: Vec<u32> = (0..4).map(push_per_second).collect();
    assert_eq!(items, [4, 8, 16, 32]);
    let ml: Vec<u32> = (0..4).map(pump_ml_per_second).collect();
    assert_eq!(ml, [1000, 2000, 4000, 8000]);
}

fn stocked(n: u32) -> Chest {
    let mut c = Chest::new(8, 64);
    c.give(Stack { item: 1, count: n });
    c
}

#[test]
fn push_t0_moves_4_items_per_second() {
    let mut cover = PushCover::new(0, Direction::Push);
    let (mut machine, mut chest) = (stocked(50), Chest::new(8, 64));
    assert_eq!(cover.run(999, &mut machine, &mut chest), 3, "3 ticks of 1");
    assert_eq!(cover.run(1_000, &mut machine, &mut chest), 1);
    assert_eq!(chest.total(), 4);
    cover.run(10_000, &mut machine, &mut chest);
    assert_eq!(chest.total(), 40, "10 s at 4 per second");
    assert_eq!(machine.total(), 10);
}

#[test]
fn push_tiers_move_4_8_16_32_per_second() {
    for (tier, per_s) in [(0u8, 4u32), (1, 8), (2, 16), (3, 32)] {
        let mut cover = PushCover::new(tier, Direction::Push);
        let (mut machine, mut chest) = (stocked(200), Chest::new(8, 64));
        let n = cover.run(3_000, &mut machine, &mut chest);
        assert_eq!(n, 3 * per_s, "tier {tier}");
    }
}

#[test]
fn push_result_does_not_depend_on_time_slicing() {
    let run = |steps: &[u64]| {
        let mut cover = PushCover::new(2, Direction::Pull);
        let (mut machine, mut chest) = (Chest::new(8, 64), stocked(500));
        for &t in steps {
            cover.run(t, &mut machine, &mut chest);
        }
        (machine.total(), chest.total())
    };
    let whole = run(&[7_000]);
    let sliced = run(&[1, 333, 1_000, 2_999, 3_001, 7_000]);
    assert_eq!(whole, sliced);
    assert_eq!(whole, (112, 388), "7 s at 16 per second");
}

#[test]
fn push_returns_what_the_receiver_cannot_take() {
    let mut cover = PushCover::new(3, Direction::Push);
    let mut machine = stocked(60);
    let mut small = Chest::new(1, 5);
    assert_eq!(cover.run(250, &mut machine, &mut small), 5);
    assert_eq!(small.total(), 5);
    assert_eq!(machine.total(), 55, "nothing lost");
}

#[test]
fn push_whitelist_limits_kinds() {
    let mut cover = PushCover::new(0, Direction::Push);
    cover.whitelist = vec![2];
    let mut machine = stocked(10);
    let mut chest = Chest::new(4, 64);
    assert_eq!(cover.run(5_000, &mut machine, &mut chest), 0);
    machine.give(Stack { item: 2, count: 3 });
    assert_eq!(cover.run(10_000, &mut machine, &mut chest), 3);
    assert_eq!(chest.count_of(2), 3);
}

#[test]
fn pump_t0_moves_1000_ml_per_second() {
    let mut cover = PumpCover::new(0, Direction::Push);
    let (mut machine, mut tank) = (Tank::new(20_000), Tank::new(20_000));
    machine.fill(5, 10_000).unwrap();
    assert_eq!(cover.run(1_000, &mut machine, &mut tank), 1_000);
    assert_eq!(cover.run(3_000, &mut machine, &mut tank), 2_000);
    assert_eq!(tank.contents(), Some((5, 3_000)));
    assert_eq!(machine.amount(), 7_000);
}

#[test]
fn pump_tiers_double_and_pull_works() {
    for (tier, ml) in [(0u8, 1_000u32), (1, 2_000), (2, 4_000), (3, 8_000)] {
        let mut cover = PumpCover::new(tier, Direction::Pull);
        let (mut machine, mut tank) = (Tank::new(50_000), Tank::new(50_000));
        tank.fill(1, 40_000).unwrap();
        assert_eq!(
            cover.run(2_000, &mut machine, &mut tank),
            2 * ml,
            "tier {tier}"
        );
        assert_eq!(machine.amount(), 2 * ml);
    }
}

#[test]
fn pump_never_mixes_fluids_or_overfills() {
    let mut cover = PumpCover::new(3, Direction::Push);
    let (mut machine, mut tank) = (Tank::new(10_000), Tank::new(500));
    machine.fill(1, 5_000).unwrap();
    tank.fill(2, 100).unwrap();
    assert_eq!(cover.run(1_000, &mut machine, &mut tank), 0, "other fluid");
    let mut tank = Tank::new(500);
    assert_eq!(cover.run(2_000, &mut machine, &mut tank), 500, "tank room");
    assert_eq!(machine.amount(), 4_500);
}

#[test]
fn meter_modes() {
    // 补到 10：目标有 4，来源 50，空位 100 → 6。
    assert_eq!(MeterMode::TopUp(10).plan(50, 4, 100), 6);
    assert_eq!(MeterMode::TopUp(10).plan(50, 12, 100), 0);
    assert_eq!(MeterMode::TopUp(10).plan(3, 0, 100), 3, "source runs short");
    // 每次正好 8：够就 8，不够就不动。
    assert_eq!(MeterMode::Exact(8).plan(50, 0, 100), 8);
    assert_eq!(MeterMode::Exact(8).plan(7, 0, 100), 0);
    assert_eq!(MeterMode::Exact(8).plan(50, 0, 7), 0);
    // 保留 20：来源有 25 → 5；来源有 15 → 0。
    assert_eq!(MeterMode::Keep(20).plan(25, 0, 100), 5);
    assert_eq!(MeterMode::Keep(20).plan(15, 0, 100), 0);
}

#[test]
fn meter_never_moves_more_than_16_per_action() {
    assert_eq!(MeterMode::Keep(0).plan(500, 0, 500), 16);
    assert_eq!(MeterMode::TopUp(16).plan(500, 0, 500), 16);
    assert!(MeterMode::Exact(16).valid());
    assert!(!MeterMode::Exact(17).valid());
    assert!(!MeterMode::TopUp(0).valid());
    assert!(MeterMode::Keep(0).valid());
}

#[test]
fn signal_strength_is_0_to_15() {
    let s = |value, max| SignalReading::Scaled { value, max }.strength();
    assert_eq!(s(0, 100), 0);
    assert_eq!(s(100, 100), 15);
    assert_eq!(s(50, 100), 7, "7.5 rounds down");
    assert_eq!(s(500, 100), 15, "over max is clamped");
    assert_eq!(s(5, 0), 0);
    assert_eq!(SignalReading::Flag(true).strength(), 15);
    assert_eq!(SignalReading::Flag(false).strength(), 0);
}

#[test]
fn config_copier_pastes_only_same_kind() {
    let mut c = ConfigCopier::default();
    let push_a = CoverSettings::Push(Direction::Pull, vec![1, 2]);
    let push_b = CoverSettings::Push(Direction::Push, vec![]);
    assert_eq!(c.paste(&push_b), None, "nothing held");
    c.copy(push_a.clone());
    assert_eq!(c.paste(&push_b), Some(push_a));
    assert_eq!(c.paste(&CoverSettings::Pump(Direction::Push, None)), None);
    assert_eq!(c.paste(&CoverSettings::Meter(MeterMode::Keep(1))), None);
}

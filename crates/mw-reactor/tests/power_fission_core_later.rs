//! 裂变堆芯后期内容玩法验收：读分片，驱动 `power_fission_core_later`。
//! 期望值取自 Issue 说明列并手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_reactor::power_fission_core_later::*;

const GROUP: &str = "power-fission-core-later";

fn shard() -> Shard {
    let path = format!(
        "{}/../mw-content/data/shards/{GROUP}/shard.json",
        env!("CARGO_MANIFEST_DIR")
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(s: &Shard, id: &str, key: &str) -> u64 {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].as_u64().unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    // 条数跟着清单走：名字逐个对上，且没有重复条目。
    assert_eq!(s.entries.len(), shard_plan(GROUP).unwrap().len());
}

#[test]
fn shard_numbers_and_provisional_flags() {
    let s = shard();
    assert_eq!(
        num(&s, "base:decay_generator_t1", "output_cap_units_per_s"),
        30
    );
    assert_eq!(
        num(&s, "base:fission_rod_fresh", "full_power_seconds"),
        7_200
    );
    assert_eq!(num(&s, "base:fission_heat_exchanger", "max_heat_per_s"), 6);
    assert_eq!(
        num(&s, "base:fission_coolant_cell", "absorb_heat_once"),
        600
    );
    assert_eq!(
        num(&s, "base:fission_plating", "shell_capacity_bonus_heat"),
        500
    );
    let prov: Vec<&str> = s
        .entries
        .iter()
        .filter(|e| e.provisional)
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(
        prov,
        [
            "base:decay_generator_t1",
            "base:fission_steam_port_t3",
            "base:pool_core_controller_t6",
            "base:pool_core_grid_t6",
            "base:fuel_basin_controller_t6",
            "base:fission_rod_cooled",
            "base:dry_store_controller_t6",
            "base:fission_rod_aged",
            "base:pool_rod_drive_t6",
            "base:pool_refueler_t6",
            "base:basin_cooling_pump_t6",
            "base:basin_hoist_t6",
            "base:cask_crane_t6"
        ]
    );
}

#[test]
fn pellet_strength_halves_in_steps() {
    // 强度 100、半衰期 10 秒：9.999 秒仍 100，10 秒 50，20 秒 25，30 秒 12（向下取整）。
    let p = DecayPellet {
        initial: 100,
        half_life_ms: 10_000,
    };
    assert_eq!(p.strength_at(9_999), 100);
    assert_eq!(p.strength_at(10_000), 50);
    assert_eq!(p.strength_at(20_000), 25);
    assert_eq!(p.strength_at(30_000), 12);
    assert_eq!(p.strength_at(10_000 * 64), 0);
    assert!(!p.is_spent(30_000, 12));
    assert!(p.is_spent(30_000, 13));
}

#[test]
fn decay_output_follows_steps_and_caps_at_thirty() {
    // 系数待定，这里取 1:1（1000‰）验证形状：强度 64 被上限 30 截断，32 仍截断，16 起随强度下降。
    let p = DecayPellet {
        initial: 64,
        half_life_ms: 100_000,
    };
    let out = |ms| decay_output(p.strength_at(ms), 1000);
    assert_eq!(out(0), 30);
    assert_eq!(out(100_000), 30); // 32
    assert_eq!(out(200_000), 16);
    assert_eq!(out(300_000), 8);
    assert_eq!(decay_output(64, 500), 30); // 系数 0.5 时 32 → 30
    assert_eq!(decay_output(10, 500), 5);
}

#[test]
fn heat_exchanger_moves_at_most_six_per_second_without_loss() {
    // 甲 100 热、乙 0 热，1 秒只搬 6 热。
    assert_eq!(equalize(100_000, 0, 1_000), (94_000, 6_000));
    // 反向同理。
    assert_eq!(equalize(0, 100_000, 1_000), (6_000, 94_000));
    // 差 8 热：只搬到相等（4 热），不越过平均值。
    assert_eq!(equalize(8_000, 0, 10_000), (4_000, 4_000));
    // 总量守恒。
    let (a, b) = equalize(12_345, 678, 777);
    assert_eq!(a + b, 12_345 + 678);
    // 差 100 热：每秒缩小 12 热，第 9 秒前后拉平为各 50 热；分步与一步结果一致。
    let (mut x, mut y) = (100_000, 0);
    for _ in 0..10 {
        (x, y) = equalize(x, y, 1_000);
    }
    assert_eq!((x, y), (50_000, 50_000));
    assert_eq!(equalize(100_000, 0, 10_000), (50_000, 50_000));
    assert_eq!(equalize(100_000, 0, 5_000), (70_000, 30_000)); // 5 秒 × 6 热
}

#[test]
fn coolant_cell_absorbs_600_then_spent() {
    let mut c = CoolantCell::default();
    assert_eq!(c.absorb(250), 0);
    assert!(!c.is_spent());
    assert_eq!(c.absorb(500), 150); // 只再吸 350
    assert_eq!(c.absorbed(), 600);
    assert!(c.is_spent());
    assert_eq!(c.absorb(10), 10);
}

#[test]
fn plating_adds_500_heat_each() {
    // 基础堆壳 9,600 热。
    assert_eq!(shell_capacity(0), 9_600);
    assert_eq!(shell_capacity(3), 11_100);
}

#[test]
fn signal_port_reports_temperature_and_state() {
    // 4,800 热 / 9,600 = 500‰；加 2 块加固板后容量 10,600，4,800 → 452‰。
    let s = signal_out(4_800, 0, true);
    assert_eq!((s.temperature_permille, s.running), (500, true));
    let s = signal_out(4_800, 2, false);
    assert_eq!((s.temperature_permille, s.running), (452, false));
    assert_eq!(signal_out(99_999, 0, true).temperature_permille, 1000);
}

#[test]
fn rod_port_and_cask_store_by_kind() {
    let mut cask = RodStore::new(Some(5));
    assert_eq!(cask.put_spent_rod(3), 3);
    assert_eq!(cask.put_spent_pellet(4), 2); // 只剩 2 格
    assert_eq!(cask.counts(), (0, 3, 2));
    assert_eq!(cask.take_spent_rod(10), 3);
    let mut port = RodStore::new(None);
    port.put_fresh(7);
    assert_eq!(port.take_fresh(2), 2);
    assert_eq!(port.counts(), (5, 0, 0));
}

#[test]
fn steam_port_uses_supplied_ratio() {
    assert_eq!(steam_from_heat(10, 4), 40);
    assert_eq!(steam_from_heat(10, 0), 0);
}

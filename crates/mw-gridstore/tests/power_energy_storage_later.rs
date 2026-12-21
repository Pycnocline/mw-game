//! 后期储能内容玩法验收：读分片，驱动 `power_energy_storage_later`。
//! 期望值取自 Issue 说明列并手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_gridstore::power_energy_storage_later::*;
use mw_gridstore::Cell;
use std::collections::BTreeSet;

const GROUP: &str = "power-energy-storage-later";

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn shard_text() -> String {
    data(&format!("shards/{GROUP}/shard.json"))
}

fn shard_ids() -> BTreeSet<String> {
    shard_text()
        .split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids() -> BTreeSet<String> {
    let plan = data("shard-plan.json");
    let rest = &plan[plan.find(&format!("\"{GROUP}\"")).unwrap()..];
    let list = &rest[rest.find('[').unwrap()..rest.find(']').unwrap()];
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    assert_eq!(shard_ids(), plan_ids());
    assert_eq!(shard_ids().len(), 15);
}

#[test]
fn shard_numbers_match_issue_table() {
    let text = shard_text();
    for needle in [
        "\"capacity_units\": 6000000",
        "\"capacity_units\": 60000000",
        "\"self_discharge_per_s\": 3",
        "\"self_discharge_per_s\": 10",
        "\"efficiency_permille\": 500",
        "\"efficiency_permille\": 650",
        "\"output_per_port_units\": 270",
        "\"capacity_units\": 600",
        "\"rated_units_per_s\": 30",
        "\"rated_units_per_s\": 270",
    ] {
        assert!(text.contains(needle), "{needle}");
    }
    assert!(!text.contains("provisional"));
}

#[test]
fn shell_ids_only_accept_listed_levels() {
    for t in [0, 1, 2, 4, 6] {
        assert_eq!(
            parse_shell_id(&format!("base:structure_shell_t{t}")),
            Some(t)
        );
    }
    for t in [3, 5, 7] {
        assert_eq!(parse_shell_id(&format!("structure_shell_t{t}")), None);
    }
}

#[test]
fn low_shells_hold_no_cells_and_gate_by_level() {
    for t in [0, 1, 2] {
        let mut a = SlotArray::new(t);
        assert_eq!(
            a.install("array_cell_blank"),
            Err(FitError::ShellTooLow { need: 3 })
        );
    }
    let mut a = SlotArray::new(4);
    assert!(a.install("array_cell_t4").is_ok());
    assert_eq!(
        a.install("base:array_cell_t6"),
        Err(FitError::ShellTooLow { need: 6 })
    );
    assert_eq!(a.install("array_cell_t5"), Err(FitError::UnknownCell));
}

#[test]
fn half_cells_capacity_and_leak() {
    // 6 级外壳：2 个一代半（2×6,000,000，2×3/秒）+ 1 个二代半（60,000,000，10/秒）。
    let mut a = SlotArray::new(6);
    a.install("array_cell_t4").unwrap();
    a.install("array_cell_t4").unwrap();
    a.install("array_cell_t6").unwrap();
    assert_eq!(a.capacity_units(), 72_000_000);
    assert_eq!(a.leak_units_per_s(), 16);
    a.set_stored_mu(u64::MAX);
    assert_eq!(a.stored_mu(), 72_000_000_000);
    // 10 秒漏 160 单位 = 160,000 毫单位。
    assert_eq!(a.tick_leak(10_000), 160_000);
    assert_eq!(a.stored_mu(), 72_000_000_000 - 160_000);
}

#[test]
fn blank_cells_hold_place_then_get_replaced() {
    let mut a = SlotArray::new(4);
    for _ in 0..3 {
        a.install("array_cell_blank").unwrap();
    }
    assert_eq!((a.capacity_units(), a.leak_units_per_s()), (0, 0));
    a.set_stored_mu(1_000); // 容量为 0，存不进去
    assert_eq!(a.stored_mu(), 0);
    a.replace_blank("array_cell_t4").unwrap();
    a.replace_blank("array_cell_t4").unwrap();
    assert_eq!(a.count(CellKind::Blank), 1);
    assert_eq!(a.capacity_units(), 12_000_000);
    assert_eq!(a.leak_units_per_s(), 6);
    assert_eq!(
        a.replace_blank("array_cell_t6"),
        Err(FitError::ShellTooLow { need: 6 })
    );
    a.replace_blank("array_cell_t4").unwrap();
    assert_eq!(a.replace_blank("array_cell_t4"), Err(FitError::NoBlank));
}

#[test]
fn leak_stops_at_empty_and_keeps_remainder() {
    let mut a = SlotArray::new(4);
    a.install("array_cell_t4").unwrap();
    a.set_stored_mu(2_500); // 2.5 单位，漏 3/秒
    assert_eq!(a.tick_leak(1_000), 2_500);
    assert_eq!(a.stored_mu(), 0);
    assert_eq!(a.tick_leak(1_000), 0);
}

#[test]
fn fuel_cell_ports_and_stack_efficiency() {
    let mut f = FuelCell::new(4, 2);
    assert_eq!(f.max_output_units(), 540); // 2 口 × 270
    assert_eq!(f.efficiency_permille(), 0);
    f.install_stack("base:fuel_cell_stack_t3").unwrap();
    assert_eq!(f.efficiency_permille(), 500);
    assert_eq!(f.output_units(400), 200); // 400 × 50%
    f.install_stack("fuel_cell_stack_t4").unwrap();
    assert_eq!(f.efficiency_permille(), 575); // (500+650)/2
    assert_eq!(f.output_units(1_000), 540); // 575 被口上限 540 截断
}

#[test]
fn second_gen_stack_needs_level_four_shell() {
    let mut f = FuelCell::new(3, 1);
    assert!(f.install_stack("fuel_cell_stack_t3").is_ok());
    assert_eq!(
        f.install_stack("fuel_cell_stack_t4"),
        Err(FitError::ShellTooLow { need: 4 })
    );
    let mut g = FuelCell::new(4, 1);
    g.install_stack("fuel_cell_stack_t4").unwrap();
    assert_eq!(g.output_units(200), 130); // 200 × 65%
}

#[test]
fn disposable_cell_drains_but_never_charges() {
    let mut c = DisposableCell::new();
    assert_eq!(c.remaining_mu(), 600_000);
    assert_eq!(c.draw(250_000), 250_000);
    assert_eq!(c.charge(1_000_000), 0);
    assert_eq!(c.remaining_mu(), 350_000);
    assert_eq!(c.draw(1_000_000), 350_000);
    assert_eq!(c.remaining_mu(), 0);
}

#[test]
fn charge_pads_rated_power() {
    assert_eq!(charge_pad_rated("base:charge_pad_t1"), Some(30));
    assert_eq!(charge_pad_rated("charge_pad_t3"), Some(270));
    assert_eq!(charge_pad_rated("charge_pad_t2"), None);
    // 一档：2 秒最多充 60 单位。
    let mut one = [Cell {
        capacity_units: 2_000,
        stored_mu: 0,
    }];
    assert_eq!(charge_pad_step(30, &mut one, 2_000), 60_000);
    assert_eq!(one[0].stored_mu, 60_000);
    // 高级档：1 秒预算 270 单位，先补满 100 的小电池，再给大电池 170。
    let mut two = [
        Cell {
            capacity_units: 100,
            stored_mu: 0,
        },
        Cell {
            capacity_units: 2_000,
            stored_mu: 0,
        },
    ];
    assert_eq!(charge_pad_step(270, &mut two, 1_000), 270_000);
    assert_eq!(two[0].stored_mu, 100_000);
    assert_eq!(two[1].stored_mu, 170_000);
}

#[test]
fn priority_defaults_and_override() {
    use SourceClass::*;
    assert_eq!(default_priority(FreeRenewable), 1);
    assert_eq!(default_priority(StorageDischarge), 2);
    assert_eq!(default_priority(Fuel), 3);
    let sources = [(10, Fuel), (11, StorageDischarge), (12, FreeRenewable)];
    let mut c = PriorityController::default();
    assert_eq!(c.order(&sources), vec![12, 11, 10]);
    // 把燃料源调到 1：与免费源同级，保持输入顺序，排在储能之前。
    c.set(10, 1);
    assert_eq!(c.order(&sources), vec![10, 12, 11]);
    c.set(10, 2); // 覆盖旧值，与储能同级
    assert_eq!(c.order(&sources), vec![12, 10, 11]);
}

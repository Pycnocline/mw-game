//! 储能内容玩法验收：读分片，驱动 `power_energy_storage`。
//! 期望值取自 Issue 说明列并手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_gridstore::power_energy_storage::*;
use mw_gridstore::ArrayError;
use std::collections::BTreeSet;

const GROUP: &str = "power-energy-storage";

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
    assert_eq!(shard_ids().len(), 16 + 3); // 3 为空电池一至三级
}

#[test]
fn shard_numbers_match_issue_table() {
    let text = shard_text();
    for needle in [
        "\"capacity_units\": 2000000",
        "\"capacity_units\": 20000000",
        "\"capacity_units\": 200000000",
        "\"self_discharge_per_s\": 20",
        "\"capacity_units\": 400000",
        "\"capacity_units\": 3000000",
        "\"capacity_units\": 120000",
    ] {
        assert!(text.contains(needle), "{needle}");
    }
}

#[test]
fn shell_gates_cells() {
    // 单元最低外壳等级 3/5/7。
    assert!(shell_accepts(3, "base:array_cell_t3"));
    assert!(!shell_accepts(3, "base:array_cell_t5"));
    assert!(shell_accepts(5, "array_cell_t5"));
    assert!(!shell_accepts(5, "array_cell_t7"));
    assert!(shell_accepts(7, "array_cell_t7"));
    let mut a = new_array("base:structure_shell_t3").unwrap();
    assert!(install_cell(&mut a, "array_cell_t3").is_ok());
    assert_eq!(
        install_cell(&mut a, "array_cell_t5"),
        Err(ArrayError::ShellTooLow { need: 5 })
    );
    assert!(new_array("base:structure_shell_t4").is_none());
}

#[test]
fn array_cells_share_one_pool_and_leak_per_second() {
    // 7 级外壳装三种单元各一：容量 222,000,000 单位 = 222,000,000,000 毫单位，自放电 1+5+20=26/秒。
    let mut a = new_array("structure_shell_t7").unwrap();
    for id in ["array_cell_t3", "array_cell_t5", "array_cell_t7"] {
        install_cell(&mut a, id).unwrap();
    }
    assert_eq!(a.capacity_mu(), 222_000_000_000);
    a.set_stored_mu(u64::MAX);
    let step = a.advance(10_000, 0, 0); // 10 秒，无进出
    assert_eq!(step.leaked_mu, 26 * 10_000);
    assert_eq!(a.stored_mu(), 222_000_000_000 - 260_000);
}

#[test]
fn single_cell_leak_rates() {
    for (id, shell, leak) in [
        ("array_cell_t3", 3, 1),
        ("array_cell_t5", 5, 5),
        ("array_cell_t7", 7, 20),
    ] {
        let mut a = new_array(&format!("structure_shell_t{shell}")).unwrap();
        install_cell(&mut a, id).unwrap();
        a.set_stored_mu(u64::MAX);
        assert_eq!(a.advance(1_000, 0, 0).leaked_mu, leak * 1_000, "{id}");
    }
}

#[test]
fn cabinets_capacity_and_port_width() {
    let mut c2 = new_cabinet("base:battery_t2").unwrap();
    let mut c3 = new_cabinet("battery_t3").unwrap();
    assert!(new_cabinet("battery_t4").is_none());
    // 2 级额定 90 × 宽 1；3 级额定 270 × 宽 2。
    assert_eq!((c2.port_cap(), c3.port_cap()), (90, 540));
    c2.set_stored_mu(u64::MAX);
    c3.set_stored_mu(u64::MAX);
    assert_eq!(c2.stored_mu(), 400_000_000);
    assert_eq!(c3.stored_mu(), 3_000_000_000);
}

#[test]
fn handheld_cells_and_charge_slot() {
    assert_eq!(handheld_capacity("base:cell_t1"), Some(2_000));
    assert_eq!(handheld_capacity("cell_t2"), Some(16_000));
    assert_eq!(handheld_capacity("cell_t3"), Some(120_000));
    assert_eq!(handheld_capacity("cell_t4"), None);
    assert_eq!(handheld_capacity("cell_t0"), None);
    let mut cab = new_cabinet("battery_t2").unwrap();
    cab.set_stored_mu(5_000_000); // 5,000 单位
    let mut cell = new_handheld("cell_t1").unwrap(); // 容量 2,000 单位
    assert_eq!(charge_slot(&mut cab, &mut cell), 2_000_000);
    assert_eq!(cab.stored_mu(), 3_000_000);
    // 柜内不足时只充到柜内剩余。
    let mut big = new_handheld("cell_t3").unwrap();
    assert_eq!(charge_slot(&mut cab, &mut big), 3_000_000);
    assert_eq!(cab.stored_mu(), 0);
}

#[test]
fn pack_counts_per_cabinet() {
    assert_eq!(pack_requirement(1), Some(("battery_pack_t1", 4)));
    assert_eq!(pack_requirement(2), Some(("battery_pack_t2", 8)));
    assert_eq!(pack_requirement(3), Some(("capacitor_pack_t3", 8)));
    assert_eq!(pack_requirement(4), None);
}

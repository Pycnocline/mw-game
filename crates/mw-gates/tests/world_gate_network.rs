//! 跃迁门网络内容组玩法验收：读分片，驱动 `world_gate_network`。
//! 期望值按设计文档 gate-network.md 的验收样例与 Issue 说明列手工推导，不取自被测实现。

use mw_gates::world_gate_network::*;
use mw_gates::{
    address_text, parse_address, Address, AddressBook, DialError, Ends, LinkPhase, Rules,
};
use std::collections::BTreeSet;
use std::path::Path;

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
    std::fs::read_to_string(shard_path("shards/world-gate-network/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-gate-network");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 13);
    assert!(Path::new(&shard_path("shards/world-gate-network/README.md")).is_file());
}

fn book_with(a: Address) -> AddressBook {
    let mut b = AddressBook::default();
    b.add(a, "远端").unwrap();
    b
}

#[test]
fn open_cost_is_2000_plus_1000_per_segment() {
    let r = Rules::default();
    assert_eq!(open_cost(&r, 0), Some(2000));
    assert_eq!(open_cost(&r, 1), Some(3000));
    assert_eq!(open_cost(&r, 2), Some(4000));
    assert_eq!(open_cost(&r, 5), Some(7000));
    let huge = Rules {
        per_segment: u64::MAX,
        ..r
    };
    assert_eq!(open_cost(&huge, 2), None);
}

#[test]
fn design_sample_full_run_105_seconds() {
    let target = Address(0x1234);
    let book = book_with(target);
    let rules = Rules::default();
    let mut energy = 5000;
    let mut link = dial_from_pad(&rules, &mut energy, &book, &address_text(target), 2, 0).unwrap();
    // 第 0 秒扣 2,000 + 2 × 1,000 = 4,000，余 1,000。
    assert_eq!(energy, 1000);
    assert_eq!(link.phase(), LinkPhase::Dialing);
    let mut ends = Ends {
        sender_stock: 3000,
        receiver_free: u64::MAX / 2,
        ..Default::default()
    };
    // 拨号 5 秒：第 4,999 毫秒仍在拨号，第 5 秒打开。
    link.advance_to(&rules, &mut energy, &mut ends, 4999);
    assert_eq!(link.phase(), LinkPhase::Dialing);
    link.advance_to(&rules, &mut energy, &mut ends, 5000);
    assert_eq!(link.phase(), LinkPhase::Open);
    assert!(pass_zone_open(&link));
    // 每秒预留 10，余 1,000 可维持 100 秒：第 105 秒第 100 批交接后关闭。
    link.advance_to(&rules, &mut energy, &mut ends, 105_000);
    assert_eq!(link.phase(), LinkPhase::Closed);
    assert!(!pass_zone_open(&link));
    assert_eq!(ends.receiver_stock, 2000);
    assert_eq!(ends.sender_stock, 1000);
    assert_eq!(ends.in_transit, 0);
    assert_eq!(energy, 0);
    assert_eq!(link.reserved_seconds(), 100);
}

#[test]
fn power_port_reserves_ten_per_second_and_cargo_moves_20_per_batch() {
    let target = Address(7);
    let book = book_with(target);
    let rules = Rules::default();
    let mut energy = 10_000;
    let mut link = dial_from_pad(&rules, &mut energy, &book, &address_text(target), 1, 0).unwrap();
    assert_eq!(energy, 10_000 - 3000);
    let mut ends = Ends {
        sender_stock: 100,
        receiver_free: 1000,
        ..Default::default()
    };
    link.advance_to(&rules, &mut energy, &mut ends, 5000);
    // 开门瞬间预留第 1 秒：锁定 20 份在途，扣 10 能量。
    assert_eq!((energy, ends.in_transit, ends.sender_stock), (6990, 20, 80));
    // 再过 3 秒：3 批共 60 份交付，下一批 20 份在途；累计预留 4 秒共 40 能量。
    link.advance_to(&rules, &mut energy, &mut ends, 8000);
    assert_eq!(energy, 7000 - 40);
    assert_eq!(link.reserved_seconds(), 4);
    assert_eq!(link.delivered(), 60);
    assert_eq!(
        (ends.receiver_stock, ends.in_transit, ends.sender_stock),
        (60, 20, 20)
    );
}

#[test]
fn batch_is_atomic_when_receiver_cannot_hold_a_whole_batch() {
    let target = Address(9);
    let rules = Rules::default();
    let mut energy = 10_000;
    let mut link = dial_from_pad(
        &rules,
        &mut energy,
        &book_with(target),
        &address_text(target),
        0,
        0,
    )
    .unwrap();
    let mut ends = Ends {
        sender_stock: 100,
        receiver_free: 10,
        ..Default::default()
    };
    link.advance_to(&rules, &mut energy, &mut ends, 5000);
    link.advance_to(&rules, &mut energy, &mut ends, 6000);
    // 对侧只剩 10 格，装不下 20 份整批：整批退回发出侧，对侧不收零头。
    assert_eq!(ends.receiver_stock, 0);
    assert_eq!(ends.sender_stock + ends.in_transit, 100);
}

#[test]
fn unknown_address_costs_nothing_and_text_is_validated() {
    let known = Address(5);
    let book = book_with(known);
    let rules = Rules::default();
    let mut energy = 5000;
    let unknown = address_text(Address(6));
    assert_eq!(
        dial_from_pad(&rules, &mut energy, &book, &unknown, 2, 0).unwrap_err(),
        PadError::Dial(DialError::UnknownAddress)
    );
    assert_eq!(energy, 5000);
    for bad in ["", "ABC", "ILOU0000", "123456789"] {
        assert_eq!(
            dial_from_pad(&rules, &mut energy, &book, bad, 2, 0).unwrap_err(),
            PadError::Malformed,
            "{bad:?}"
        );
    }
    assert_eq!(energy, 5000);
    // 能量不够开门时同样不扣。
    let mut poor = 3999;
    let err = dial_from_pad(&rules, &mut poor, &book, &address_text(known), 2, 0).unwrap_err();
    assert_eq!(
        err,
        PadError::Dial(DialError::NotEnoughEnergy {
            need: 4000,
            have: 3999
        })
    );
    assert_eq!(poor, 3999);
    // 小写与首尾空白也能输入。
    let lower = format!(" {} ", address_text(known).to_lowercase());
    assert!(dial_from_pad(&rules, &mut energy, &book, &lower, 2, 0).is_ok());
}

#[test]
fn receive_only_switch_blocks_people_but_not_cargo() {
    let target = Address(3);
    let rules = Rules::default();
    let mut energy = 10_000;
    let mut link = dial_from_pad(
        &rules,
        &mut energy,
        &book_with(target),
        &address_text(target),
        0,
        0,
    )
    .unwrap();
    let mut ends = Ends {
        sender_stock: 40,
        receiver_free: 1000,
        ..Default::default()
    };
    link.set_accept(receive_only());
    link.advance_to(&rules, &mut energy, &mut ends, 5000);
    assert_eq!(link.phase(), LinkPhase::Open);
    assert!(!pass_zone_open(&link));
    link.advance_to(&rules, &mut energy, &mut ends, 7000);
    assert_eq!(ends.receiver_stock, 40);
}

#[test]
fn controller_address_ignores_position_and_book_is_not_derivable() {
    let (a, text) = controller_address(2024, 0);
    assert_eq!(text, address_text(a));
    assert_eq!(parse_address(&text), Some(a));
    assert_eq!(text.len(), 8);
    // 同种子不同序号、同序号不同种子都互不相同；同输入结果相同。
    let all: BTreeSet<_> = (0..64).map(|n| controller_address(2024, n).0).collect();
    assert_eq!(all.len(), 64);
    assert_ne!(controller_address(1, 0).0, controller_address(2, 0).0);
    assert_eq!(controller_address(2024, 5), controller_address(2024, 5));
}

#[test]
fn frame_needs_both_ends_built_by_players() {
    assert!(both_ends_built(true, true));
    assert!(!both_ends_built(true, false));
    assert!(!both_ends_built(false, true));
    assert!(!both_ends_built(false, false));
}

#[test]
fn shard_values_match_rules() {
    let t = read_shard();
    let r = Rules::default();
    let c = entry_text(&t, "base:gate_controller");
    assert!(c.contains(&format!("\"dial_secs\": {}", r.dial_ms / 1000)));
    assert!(c.contains(&format!("\"open_base_energy\": {}", 2000)));
    assert!(c.contains("\"open_energy_per_segment\": 1000"));
    assert!(entry_text(&t, "base:gate_power_port").contains("\"reserve_per_s\": 10"));
    assert!(entry_text(&t, "base:gate_cargo_port").contains("\"max_per_s\": 20"));
    assert!(entry_text(&t, "base:gate_dial_pad").contains("\"unknown_address_charge\": 0"));
    assert!(entry_text(&t, "base:gate_receive_only_switch").contains("\"accepts_people\": false"));
    assert!(entry_text(&t, "base:gate_frame_t5").contains("\"tier\": 5"));
}

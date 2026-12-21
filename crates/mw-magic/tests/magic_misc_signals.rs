//! 零散条目组的信号与失稳处置玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_magic::magic_misc::*;
use serde_json::Value;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-misc";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn prov(id: &str) -> bool {
    entry(id)["provisional"].as_bool().unwrap()
}

#[test]
fn comparator_hysteresis_valve() {
    // ⌊15×7÷20⌋ = 5；满量 15；空 0；容量 0 为 0；超量按满。
    assert_eq!(comparator(7, 20), 5);
    assert_eq!(
        (
            comparator(20, 20),
            comparator(0, 20),
            comparator(5, 0),
            comparator(99, 20)
        ),
        (15, 0, 0, 15)
    );
    let mut h = Hysteresis::default();
    let seq = [
        (50, false),
        (20, true),
        (50, true),
        (79, true),
        (80, false),
        (50, false),
    ];
    for (amount, want) in seq {
        assert_eq!(h.update(amount, 20, 80), want, "{amount}");
    }
    assert!(!h.update(0, 80, 20));
    assert!(!valve_open(0) && valve_open(1) && valve_open(15));
    assert!(prov("base:essence_valve"));
}

#[test]
fn instability_indicator_vent_and_brick() {
    assert_eq!(
        (
            indicator_signal(0),
            indicator_signal(2),
            indicator_signal(8)
        ),
        (0, 0, 3)
    );
    assert_eq!(
        (
            indicator_signal(39),
            indicator_signal(40),
            indicator_signal(99)
        ),
        (14, 15, 15)
    );
    let mut t = Table::default();
    let mut v = Vent::default();
    assert_eq!(v.step(5_000, false, 10, &mut t), 0);
    assert_eq!(t.count(), 0);
    // 允许后：0.5 秒不够 1 秒额度，再 0.5 秒凑够得 4 谐，计数 +4。
    assert_eq!(v.step(500, true, 10, &mut t), 0);
    assert_eq!(v.step(500, true, 10, &mut t), 4);
    assert_eq!(t.count(), 4);
    assert_eq!(v.step(2_000, true, 2, &mut t), 2);
    assert_eq!(t.count(), 6);
    assert_eq!(indicator_signal(t.count()), 2);
    t.halt();
    assert!(t.halted());
    t.add_brick();
    assert_eq!((t.count(), t.halted()), (0, false));
    for id in [
        "base:free_essence_vent",
        "base:cleansing_cloth",
        "base:essence_valve",
    ] {
        assert!(prov(id), "{id}");
    }
}

#[test]
fn cleansing_cloth_clears_marks_but_not_instability() {
    let mut m = Marks {
        relay: Some(1),
        freq: Some(2),
        core_owner: Some(3),
        instability: 7,
    };
    cleanse(&mut m);
    assert_eq!(
        m,
        Marks {
            relay: None,
            freq: None,
            core_owner: None,
            instability: 7
        }
    );
    assert_eq!(entry("base:cleansing_cloth")["fields"]["refund"], false);
}

#[test]
fn research_signal_ctrl_unlocks_five_devices() {
    let n = entry("base:research_signal_ctrl")["fields"]["unlocks"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(n, 5);
    assert_eq!(
        entry("base:research_free_essence")["fields"]["unlocks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

//! 放置规则汇总：工业研究锁住的物品带不带命名空间都挡得住。

#![cfg(feature = "research")]

use mw_packs::{LabView, PlaceRules};
use mw_runtime::action::PlaceGate;

#[test]
fn the_shared_gate_blocks_a_locked_item_with_or_without_namespace() {
    let lab = LabView {
        locked_places: vec!["new_machine_t5".into()],
        ..Default::default()
    };
    let rules = PlaceRules::new(None, Some(&lab));
    assert!(rules.blocked(1, "new_machine_t5").is_some());
    assert!(rules.blocked(1, "base:new_machine_t5").is_some());
    assert!(rules.blocked(1, "base:press_t3").is_none());
    assert!(PlaceRules::new(None, None)
        .blocked(1, "new_machine_t5")
        .is_none());
}

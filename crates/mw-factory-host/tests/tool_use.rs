//! 手持工具钩子：线缆钳只对电缆有效果，别的物品与方块都没有。

use mw_factory_host::{tool_use, ToolEffect, CABLE_CUTTER};

#[test]
fn only_the_cutter_on_a_cable_has_an_effect() {
    let hit = Some(ToolEffect::Dismantle);
    assert_eq!(tool_use(CABLE_CUTTER, "base:cable"), hit);
    for tier in 0..=7 {
        assert_eq!(tool_use(CABLE_CUTTER, &format!("base:cable_t{tier}")), hit);
    }
    for block in ["base:cable_junction", "base:cable_support", "base:stone"] {
        assert_eq!(tool_use(CABLE_CUTTER, block), None, "{block}");
    }
    assert_eq!(tool_use("labeler", "base:cable_t0"), None);
}

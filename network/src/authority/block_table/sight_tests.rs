//! 名字规则与默认资源包对得上。
use super::*;

/// 名字规则与默认资源包的连接件逐一对上，且遮挡核心不超过任何一个模型核心。
#[test]
fn conduit_rule_matches_the_default_pack() {
    let text = include_str!("../../../../assets/packs/default/blocks.json");
    let pack: serde_json::Value = serde_json::from_str(text).unwrap();
    let core = Aabb::new([11; 3], [21; 3]);
    for (name, block) in pack["blocks"].as_object().unwrap() {
        let connector = block["model"] == "connector";
        assert_eq!(unregistered_sight(name) == core, connector, "{name}");
        if connector {
            let p = &block["parts"]["params"];
            assert!(p["lo"].as_u64().unwrap() * 2 < 11, "{name}");
            assert!(p["hi"].as_u64().unwrap() * 2 > 21, "{name}");
        }
    }
}

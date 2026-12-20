//! 刃部（7 形状 × 9 材料）玩法验收：读分片，驱动公开接口。
//! 期望值取自登记册材料声明与说明列，手工推导。

use mw_gear::tools_modular_tools_2::*;
use mw_gear::{builtin, Pool, Shape, ToolState, UNITS_PER_PART_UNIT};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

/// 登记册材料声明：键名、档位、硬度、特性。
const REG: [(&str, u64, u64, &[&str]); 9] = [
    ("wood", 0, 0, &[]),
    ("flint", 1, 1, &["sharp"]),
    ("bone", 1, 1, &["light"]),
    ("bronze", 2, 2, &["conductive"]),
    ("iron", 2, 2, &[]),
    ("steel", 3, 3, &["tough"]),
    ("nickel_steel", 3, 3, &["sharp"]),
    ("titanium", 4, 4, &["self_heal"]),
    ("tungsten", 5, 4, &["tough"]),
];

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-modular-tools-2/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-modular-tools-2"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let s = shard();
    let have: BTreeSet<String> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 7 * 9);
    let made: BTreeSet<String> = all_blade_ids().into_iter().collect();
    assert_eq!(made, want);
}

#[test]
fn every_blade_matches_register_material() {
    let s = shard();
    for e in s["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        let (shape, key) = parse_blade_id(id).unwrap();
        assert_eq!(blade_id(shape, key), id);
        let &(_, tier, hard, traits) = REG.iter().find(|r| r.0 == key).unwrap();
        assert_eq!(e["tier"], tier, "{id}");
        assert_eq!(e["fields"]["hardness"], hard, "{id}");
        assert_eq!(e["fields"]["shape"], shape.key());
        assert_eq!(e["fields"]["material"], key);
        let got: Vec<&str> = e["fields"]["traits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(got, traits, "{id}");
        assert_eq!(e["fields"]["recipes"][0]["inputs"][0]["units"], 2);
        assert_eq!(e["fields"]["recipes"][0]["outputs"][0][0], id);
    }
}

#[test]
fn stated_efficiency_and_durability_only_where_register_gives_them() {
    let given = [
        ("wood", 2, 60),
        ("flint", 4, 120),
        ("bronze", 6, 400),
        ("steel", 7, 800),
    ];
    for e in shard()["entries"].as_array().unwrap() {
        let key = e["fields"]["material"].as_str().unwrap();
        match given.iter().find(|g| g.0 == key) {
            Some(&(_, ef, du)) => {
                assert_eq!(e["fields"]["efficiency"], ef);
                assert_eq!(e["fields"]["durability"], du);
            }
            None => {
                assert!(e["fields"].get("efficiency").is_none(), "{key} 未给，不编");
                assert!(e["fields"].get("durability").is_none());
            }
        }
    }
}

#[test]
fn blade_stats_follow_material_and_ignore_shape() {
    let t = builtin().unwrap();
    for s in Shape::ALL {
        let b = blade_stats(&t, &blade_id(s, "steel")).unwrap();
        assert_eq!(
            (b.tier, b.hardness, b.efficiency, b.durability),
            (3, 3, 7, 800)
        );
        assert_eq!(b.traits, vec!["tough".to_string()]);
    }
    for (k, tier, hard, _) in REG {
        let b = blade_stats(&t, &blade_id(Shape::Axe, k)).unwrap();
        assert_eq!((u64::from(b.tier), u64::from(b.hardness)), (tier, hard));
    }
    assert!(blade_stats(&t, "base:blade_axe_copper").is_none());
    assert!(parse_blade_id("base:blade_wand_wood").is_none());
}

#[test]
fn tool_from_blade_has_register_durability() {
    let t = builtin().unwrap();
    let p = parts_from_blade("base:blade_pickaxe_bronze", "wood", "steel").unwrap();
    assert_eq!(p.shape, Shape::Pickaxe);
    // 400 × 100 ÷ 100 + 100。
    let st = p.stats(&t).unwrap();
    assert_eq!((st.durability, st.hardness, st.efficiency), (500, 2, 6));
    let mut tool = ToolState::new(p);
    assert!(tool.can_mine(&st, 2));
    assert!(!tool.can_mine(&st, 3));
    assert!(tool.use_once(st.durability, 500));
    assert!(!tool.can_mine(&st, 0), "耐久归零即损坏");
    assert!(parts_from_blade("base:pickaxe", "wood", "wood").is_none());
}

#[test]
fn casting_takes_two_units_per_blade() {
    let mut pool = Pool::new();
    pool.melt("steel", 3);
    assert_eq!(
        cast_blade(&mut pool, Shape::Sword, "steel").as_deref(),
        Some("base:blade_sword_steel")
    );
    assert_eq!(pool.micro("steel"), UNITS_PER_PART_UNIT, "3 份减 2 份");
    assert_eq!(
        cast_blade(&mut pool, Shape::Sword, "steel"),
        None,
        "不足 2 份不开浇"
    );
    assert_eq!(pool.micro("steel"), UNITS_PER_PART_UNIT);
    assert_eq!(cast_blade(&mut pool, Shape::Sword, "copper"), None);
}

//! 工具材料（木、燧石、骨、青铜、钢）玩法验收：读分片，驱动公开接口。
//! 期望值取自登记册说明列，组合耐久与破坏时间手工推导。

use mw_gear::tools_modular_tools_1::*;
use mw_gear::{break_time_ms, builtin, Shape, ToolParts};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-modular-tools-1/shard.json");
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

fn parts(blade: &str, handle: &str, binding: &str) -> ToolParts {
    ToolParts {
        shape: Shape::Pickaxe,
        blade: blade.into(),
        handle: handle.into(),
        binding: binding.into(),
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-modular-tools-1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 5);
    let decl_ids: BTreeSet<String> = DECLS.iter().map(|d| d.id.to_owned()).collect();
    assert_eq!(decl_ids, want);
}

#[test]
fn declared_values_match_the_register_text() {
    let wood = entry("base:toolmat_wood");
    assert_eq!(wood["fields"]["hardness"], 0);
    assert_eq!(wood["fields"]["efficiency"], 2);
    assert_eq!(wood["fields"]["durability"], 60);
    assert_eq!(wood["fields"]["handle_coef"], 100);
    assert_eq!(wood["fields"]["traits"].as_array().unwrap().len(), 0);
    let flint = entry("base:toolmat_flint");
    assert_eq!(flint["fields"]["efficiency"], 4);
    assert_eq!(flint["fields"]["durability"], 120);
    assert_eq!(flint["fields"]["handle_allowed"], false);
    assert_eq!(flint["fields"]["traits"][0], "sharp");
    let bone = entry("base:toolmat_bone");
    assert_eq!(bone["fields"]["hardness"], 1);
    assert_eq!(bone["fields"]["hand_formed"], true);
    assert!(bone["fields"].get("efficiency").is_none(), "未给的数值不编");
    let bronze = entry("base:toolmat_bronze");
    assert_eq!(bronze["fields"]["binding_bonus"], 50);
    assert_eq!(bronze["fields"]["handle_coef"], 120);
    let steel = entry("base:toolmat_steel");
    assert_eq!(steel["fields"]["binding_bonus"], 100);
    assert_eq!(steel["fields"]["handle_coef"], 150);
    assert_eq!(steel["fields"]["traits"][0], "tough");
    for (id, tier) in [
        ("wood", 0),
        ("flint", 1),
        ("bone", 1),
        ("bronze", 2),
        ("steel", 3),
    ] {
        assert_eq!(entry(&format!("base:toolmat_{id}"))["tier"], tier);
    }
}

#[test]
fn decls_agree_with_shard_and_table() {
    for d in &DECLS {
        let f = &entry(d.id)["fields"];
        assert_eq!(f["hardness"], d.hardness);
        assert_eq!(
            f.get("efficiency")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            d.efficiency
        );
        assert_eq!(
            f.get("durability")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            d.durability
        );
        assert_eq!(
            f.get("handle_coef")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            handle_coef(d)
        );
        assert_eq!(
            f.get("binding_bonus")
                .and_then(Value::as_u64)
                .map(|v| v as u32),
            d.binding
        );
        assert_eq!(f.get("hand_formed").is_some(), d.hand_formed);
    }
    assert_eq!(check_table(&builtin().unwrap()), Vec::<String>::new());
    assert_eq!(decl("base:toolmat_bone").map(|d| d.key), Some("bone"));
    assert!(decl("base:toolmat_iron").is_none());
}

#[test]
fn combined_durability_from_declared_numbers() {
    let t = builtin().unwrap();
    // 耐久 = 刃部基础耐久 × 握柄系数 ÷ 100 + 箍件加值。
    let stats = |b, h, g| parts(b, h, g).stats(&t);
    assert_eq!(stats("wood", "wood", "wood").unwrap().durability, 60);
    assert_eq!(
        stats("flint", "steel", "bronze").unwrap().durability,
        120 * 150 / 100 + 50
    );
    assert_eq!(
        stats("bronze", "bronze", "steel").unwrap().durability,
        400 * 120 / 100 + 100
    );
    assert_eq!(stats("steel", "wood", "bronze").unwrap().durability, 850);
    assert!(stats("steel", "flint", "wood").is_none(), "燧石不可做握柄");
    let s = stats("flint", "wood", "wood").unwrap();
    assert_eq!((s.hardness, s.efficiency), (1, 4));
    assert_eq!(s.traits, vec!["sharp".to_string()]);
}

#[test]
fn break_time_follows_declared_efficiency() {
    // 方块值 3：⌈3000 ÷ 效率⌉。
    assert_eq!(break_time_ms(3, 2), 1500);
    assert_eq!(break_time_ms(3, 4), 750);
    assert_eq!(break_time_ms(3, 6), 500);
    assert_eq!(break_time_ms(3, 7), 429);
}

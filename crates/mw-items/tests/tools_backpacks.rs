//! 背囊与捡拾过滤玩法验收：读分片，驱动 `tools_backpacks` 公开接口。
//! 期望值取自说明列（9、18、36 格；最多 9 种过滤物品）。

use mw_items::tools_backpacks::*;
use mw_items::{Inventory, ItemRegistry, ItemStack, PlayerInv};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-backpacks/shard.json");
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

fn reg() -> ItemRegistry {
    let mut items = String::new();
    for p in Pack::ALL {
        items += &format!(
            r#"{{"key":"{}","name":"pack","category":"tool","max_stack":1,"expand":{{"kind":"pack","slots":{}}}}},"#,
            p.key(),
            p.slots()
        );
    }
    for k in 0..12 {
        items += &format!(r#"{{"key":"i{k}","name":"Item {k}","category":"material"}},"#);
    }
    items.pop();
    ItemRegistry::from_json(&format!(r#"{{"items":[{items}]}}"#)).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-backpacks"]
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
    assert_eq!(want.len(), 8);
}

#[test]
fn pack_slots_match_register_and_shard() {
    for (p, n, tier) in [
        (Pack::Cloth, 9, 0),
        (Pack::Leather, 18, 1),
        (Pack::Reinforced, 36, 2),
    ] {
        assert_eq!(p.slots(), n);
        assert_eq!(Pack::from_key(p.key()), Some(p));
        let e = entry(p.key());
        assert_eq!(e["fields"]["slots"], n);
        assert_eq!(e["tier"], tier);
    }
    assert_eq!(Pack::from_key("base:leather"), None);
    assert_eq!(
        entry("base:ui_pack_filter")["fields"]["max_kinds"],
        FILTER_MAX
    );
    assert_eq!(FILTER_MAX, 9);
}

#[test]
fn recipes_use_listed_materials() {
    let ins = |id: &str| entry(id)["fields"]["recipes"][0]["inputs"].clone();
    assert_eq!(
        ins("base:pack_cloth"),
        serde_json::json!(["base:cloth", "base:rope"])
    );
    assert_eq!(
        ins("base:pack_leather"),
        serde_json::json!(["base:leather", "base:clasp_copper"])
    );
    assert_eq!(
        ins("base:pack_reinforced"),
        serde_json::json!(["base:clasp_steel", "base:synthetic_cloth"])
    );
    assert_eq!(
        entry("base:synthetic_cloth")["fields"]["needs_creature_drop"],
        false
    );
}

#[test]
fn equipped_pack_gives_declared_slots() {
    let r = reg();
    for p in Pack::ALL {
        let mut pl = PlayerInv::new();
        pl.inv
            .set(0, Some(ItemStack::new(r.id(p.key()).unwrap(), 1)));
        assert!(pl.equip(&r, 0));
        assert!(pl.sync(&r).is_empty());
        assert_eq!(pl.pack_slots(&r), p.slots());
        assert_eq!(pl.pack.len(), p.slots());
        assert_eq!(r.get(r.id(p.key()).unwrap()).expand, Some(p.expand()));
    }
}

#[test]
fn filter_holds_at_most_nine_kinds() {
    let r = reg();
    let mut f = PickupFilter::new(FilterMode::Only);
    for k in 0..9 {
        assert!(f.add(r.id(&format!("i{k}")).unwrap()));
    }
    assert!(!f.add(r.id("i9").unwrap()), "第 10 种被拒");
    assert!(!f.add(r.id("i0").unwrap()), "重复加入被拒");
    assert_eq!(f.items().len(), 9);
    assert!(f.remove(r.id("i0").unwrap()));
    assert!(!f.remove(r.id("i0").unwrap()));
    assert!(f.add(r.id("i9").unwrap()));
}

#[test]
fn filter_modes_decide_pickup() {
    let r = reg();
    let (a, b) = (r.id("i0").unwrap(), r.id("i1").unwrap());
    let mut inv = Inventory::new(2);
    let mut only = PickupFilter::new(FilterMode::Only);
    assert!(only.allows(a), "空表放行");
    only.add(a);
    assert_eq!(only.pickup(&r, &mut inv, ItemStack::new(a, 5)), None);
    assert_eq!(inv.get(0), Some(ItemStack::new(a, 5)));
    let left = ItemStack::new(b, 3);
    assert_eq!(only.pickup(&r, &mut inv, left), Some(left));
    let mut except = PickupFilter::new(FilterMode::Except);
    except.add(a);
    assert!(!except.allows(a) && except.allows(b));
    assert_eq!(except.pickup(&r, &mut inv, left), None);
    assert_eq!(inv.get(1), Some(left));
    // 满了：返回放不下的部分。
    let full = ItemStack::new(r.id("i2").unwrap(), 1);
    assert_eq!(except.pickup(&r, &mut inv, full), Some(full));
}

#[test]
fn filter_round_trips_and_drops_unknown() {
    let r = reg();
    let mut f = PickupFilter::new(FilterMode::Except);
    f.add(r.id("i3").unwrap());
    f.add(r.id("i1").unwrap());
    let text = f.to_json(&r);
    assert_eq!(PickupFilter::from_json(&r, &text), Some(f));
    let back = PickupFilter::from_json(&r, r#"{"mode":"only","items":["i2","nope"]}"#).unwrap();
    assert_eq!(back.items(), &[r.id("i2").unwrap()]);
    assert_eq!(PickupFilter::from_json(&r, "{"), None);
    assert_eq!(
        PickupFilter::from_json(&r, r#"{"mode":"x","items":[]}"#),
        None
    );
}

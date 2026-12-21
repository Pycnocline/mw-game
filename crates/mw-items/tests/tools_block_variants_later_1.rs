//! 方块外观变体玩法验收：读分片，驱动 `tools_block_variants_later_1` 公开接口。
//! 期望值取自说明列（石头 8、木板 6、玄武岩 6 等；雕刻刀不耗材料与耐久）。

use mw_items::tools_block_variants_later_1::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-block-variants-later-1/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().or(e.as_str()).unwrap().to_owned())
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = ids(&plan["tools-block-variants-later-1"])
        .into_iter()
        .collect();
    let have = ids(&shard()["entries"]);
    assert_eq!(have.len(), 43);
    assert_eq!(have.into_iter().collect::<BTreeSet<_>>(), want);
}

#[test]
fn family_counts_match_register() {
    let counts = [8, 6, 6, 4, 4, 6, 5];
    for (f, n) in LookFamily::ALL.into_iter().zip(counts) {
        assert_eq!(f.count(), n);
        assert_eq!(f.look_key(n), None);
    }
    assert_eq!(
        LookFamily::Stone.look_key(0).as_deref(),
        Some("base:look_stone_brick")
    );
    assert_eq!(
        LookFamily::Planks.look_key(0).as_deref(),
        Some("base:look_planks_board")
    );
    assert_eq!(
        LookFamily::Basalt.look_key(0).as_deref(),
        Some("base:look_basalt_polished")
    );
}

#[test]
fn every_look_key_is_in_shard_with_matching_fields() {
    let s = shard();
    let entries = s["entries"].as_array().unwrap();
    for f in LookFamily::ALL {
        for i in 0..f.count() {
            let k = f.look_key(i).unwrap();
            assert_eq!(LookFamily::parse_look(&k), Some((f, i)));
            let e = entries.iter().find(|e| e["id"] == k).unwrap();
            assert_eq!(e["kind"], "data");
            assert_eq!(e["fields"]["index"], i);
            assert_eq!(e["fields"]["family_count"], f.count());
        }
    }
    assert_eq!(LookFamily::parse_look("base:look_stone_unknown"), None);
    assert_eq!(LookFamily::parse_look("base:look_ceramic_white"), None);
    for b in BASE_BLOCKS {
        assert!(entries.iter().any(|e| e["id"] == b && e["kind"] == "block"));
    }
    let c = entries.iter().find(|e| e["id"] == "base:chisel").unwrap();
    assert_eq!(c["fields"]["consumes_material"], false);
    assert_eq!(c["fields"]["consumes_durability"], false);
}

#[test]
fn scroll_wraps_in_family() {
    let mut c = Chisel::new();
    assert_eq!(c.scroll(LookFamily::Stone, -1), 7);
    assert_eq!(c.scroll(LookFamily::Stone, 1), 0);
    assert_eq!(c.scroll(LookFamily::Planks, 8), 2);
    assert_eq!(c.scroll(LookFamily::Basalt, 6), 2);
}

#[test]
fn right_click_changes_look_without_cost() {
    let mut c = Chisel::new();
    let mut b = BlockLook::default_of(LookFamily::Planks);
    assert_eq!(b.key(), "base:look_planks_board");
    assert!(!c.apply(&mut b), "same look is a no-op");
    c.scroll(LookFamily::Planks, 2);
    assert!(c.apply(&mut b));
    assert_eq!(b.key(), "base:look_planks_herringbone");
    // 无限次使用，没有耐久概念。
    for _ in 0..1000 {
        c.scroll(LookFamily::Planks, 1);
        c.apply(&mut b);
    }
    assert_eq!(c.uses(), 1001);
    // 选中序号超出该族时取末尾。
    c.scroll(LookFamily::Stone, 7);
    let mut g = BlockLook::default_of(LookFamily::Glass);
    assert!(c.apply(&mut g));
    assert_eq!(g.key(), "base:look_glass_frosted");
}

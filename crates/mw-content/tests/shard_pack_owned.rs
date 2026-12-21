//! 归属玩法包的分片键：每个键在分片里确有条目，且不进入默认物品表与物流方块表。

use std::collections::BTreeSet;

use mw_content::logistics_blocks::{later_blocks, logistics_blocks};
use mw_content::shard::load_shard;
use mw_content::shard_items::{is_pack_owned, item_key, INDUSTRY_GROUPS, PACK_OWNED};

#[test]
fn every_pack_owned_key_has_its_shard_entry() {
    assert_eq!(PACK_OWNED.len(), 7);
    let mut found = BTreeSet::new();
    for g in INDUSTRY_GROUPS {
        for e in load_shard(g.json).unwrap().entries {
            let key = item_key(&e.id);
            if matches!(e.kind.as_str(), "item" | "block") && is_pack_owned(key) {
                found.insert(format!("{}:{key}", e.kind));
            }
        }
    }
    // 五个物品条目与两个方块条目（trough、pen_fence）。
    let expected: BTreeSet<String> = [
        "item:milk",
        "item:egg",
        "item:fodder",
        "item:seed_wheat",
        "item:produce_wheat",
        "block:trough",
        "block:pen_fence",
    ]
    .map(String::from)
    .into();
    assert_eq!(found, expected);
}

#[test]
fn pack_owned_keys_stay_out_of_items_and_blocks() {
    let (items, _) = mw_content::default_items().unwrap();
    for key in PACK_OWNED {
        assert!(items.id(key).is_none(), "{key} 不应由分片登记为物品");
    }
    assert!(later_blocks().iter().all(|b| !is_pack_owned(&b.key)));
    assert!(logistics_blocks().iter().all(|b| !is_pack_owned(&b.key)));
}

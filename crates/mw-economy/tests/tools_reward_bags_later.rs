//! 奖励袋后期玩法验收：读分片，驱动 `tools_reward_bags_later` 与既有 `Issuer`。
//! 期望值取自 Issue 说明列（权重 70、25、5，强化后低档组权重减半，每袋最多强化一次，
//! 保底仍生效，预览不推进随机序列，装饰表只含装饰类与涂料）并手工推导。

use mw_economy::tools_reward_bags_later::*;
use mw_economy::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "tools-reward-bags-later";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

fn item(key: &str, count: u32, weight: u32) -> BagItem {
    BagItem {
        key: key.into(),
        count,
        weight,
    }
}

fn table(tier: u8) -> BagTable {
    BagTable {
        tier,
        groups: [
            vec![item("c1", 1, 1), item("c2", 3, 1)],
            vec![item("u1", 2, 1)],
            vec![item("r1", 1, 1), item("r2", 5, 1)],
        ],
    }
}

fn issuer() -> Issuer {
    Issuer::new(7, vec![table(1), table(2)]).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let all = read(&format!("shards/{GROUP}/shard.json"));
    let have: BTreeSet<String> = all["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 14);
    assert_eq!(want, have);
    assert_eq!(all["entries"].as_array().unwrap().len(), 14);
    // 只有强化件的“低档组”是推测，标为暂定。
    let flagged: Vec<_> = all["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["provisional"] == true)
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(flagged, ["base:reward_bag_boost"]);
}

#[test]
fn groups_weigh_70_25_5_and_tiers_one_to_four() {
    let weights: Vec<_> = LootGroup::ALL.iter().map(|g| g.weight()).collect();
    assert_eq!(weights, [70, 25, 5]);
    for (i, g) in LootGroup::ALL.into_iter().enumerate() {
        assert_eq!(g.index(), i);
        let e = entry(&format!("base:loot_group_{}", g.key()));
        assert_eq!(e["fields"]["weight"], u64::from(g.weight()));
        assert_eq!(e["fields"]["index"], i as u64);
    }
    assert_eq!(BAG_TIERS, [1, 2, 3, 4]);
    for t in BAG_TIERS {
        let b = entry(&bag_item_id(t).unwrap());
        assert_eq!(
            (b["kind"].as_str(), b["tier"].as_u64()),
            (Some("item"), Some(u64::from(t)))
        );
        assert_eq!(b["fields"]["open_rolls"], false);
        let l = entry(&bag_table_id(t).unwrap());
        assert_eq!(l["fields"]["groups"], 3);
        assert_eq!(l["fields"]["bag_tier"], u64::from(t));
    }
    assert_eq!(bag_item_id(5), None);
    assert_eq!(bag_table_id(0), None);
    let keys: Vec<_> = BagSource::ALL.iter().map(|s| s.key()).collect();
    assert_eq!(keys, ["quest", "elite", "vault"]);
}

#[test]
fn unboosted_group_pick_matches_existing_issuer() {
    // 抽签值 0..6999 常见，7000..9499 少见，9500..9999 稀有。
    for (j, g) in [
        (0, 0),
        (6999, 0),
        (7000, 1),
        (9499, 1),
        (9500, 2),
        (9999, 2),
    ] {
        assert_eq!(pick_group(false, j, 5), g, "j={j}");
        let mut i = issuer();
        let bag = i.issue_with(1, 1, 1, j, 0).unwrap();
        assert_eq!(bag.rare, g == 2);
        let want = &table(1).groups[g][0];
        assert_eq!(bag.items[0].0, want.key, "j={j}");
    }
    // 保底：距保底 1 次时必出稀有。
    assert_eq!(pick_group(false, 0, 1), 2);
}

#[test]
fn boost_halves_the_low_group_and_pity_still_applies() {
    assert_eq!(group_weights(false), [70, 25, 5]);
    assert_eq!(group_weights(true), [35, 25, 5]);
    // 总权重 65：槽位 = j * 65 / 10000。j=5384 → 350.0 之前（slot 34）常见；j=5385 → slot 35 少见。
    assert_eq!(pick_group(true, 5384, 5), 0);
    assert_eq!(pick_group(true, 5385, 5), 1);
    // 少见到 60 为止：j=9230 → slot 59；j=9231 → slot 60 稀有。
    assert_eq!(pick_group(true, 9230, 5), 1);
    assert_eq!(pick_group(true, 9231, 5), 2);
    assert_eq!(pick_group(true, 9999, 5), 2);
    // 强化后保底也照旧：距保底 1 次，抽签值再小也出稀有。
    assert_eq!(pick_group(true, 0, 1), 2);
    let e = entry("base:reward_bag_boost");
    assert_eq!(e["tier"], 2);
    assert_eq!(e["fields"]["combine_with"], "base:reward_bag_t1");
    assert_eq!(e["fields"]["pity_still_applies"], true);
}

#[test]
fn each_bag_boosts_at_most_once_and_only_tier_one() {
    let a = BagId {
        player: 1,
        tier: 1,
        seq: 0,
    };
    let b = BagId {
        player: 1,
        tier: 1,
        seq: 1,
    };
    let two = BagId {
        player: 1,
        tier: 2,
        seq: 0,
    };
    let mut l = BoostLedger::default();
    assert!(!l.is_boosted(a));
    assert_eq!(l.boost(a), Ok(()));
    assert_eq!(l.boost(a), Err(BoostError::AlreadyBoosted));
    assert!(l.is_boosted(a) && !l.is_boosted(b));
    assert_eq!(l.boost(two), Err(BoostError::NotTierOne));
    assert!(!l.is_boosted(two));
    assert_eq!(l.boost(b), Ok(()));
    assert_eq!(
        entry("base:reward_bag_boost")["fields"]["max_boosts_per_bag"],
        1
    );
}

#[test]
fn preview_is_read_only_and_does_not_advance_the_sequence() {
    let mut i = issuer();
    for e in 0..3 {
        i.issue_with(e, 1, 1, 0, 0).unwrap();
    }
    let before = i.clone();
    let p = preview(&table(1), false, &i, 1);
    let q = preview(&table(1), true, &i, 1);
    assert_eq!(i, before);
    assert_eq!(i.progress(1, 1), before.progress(1, 1));
    // 未强化：权重 70、25、5；数量范围取组内最少与最多。
    let rows: Vec<_> = p
        .groups
        .iter()
        .map(|g| (g.weight, g.min_count, g.max_count))
        .collect();
    assert_eq!(rows, [(70, 1, 3), (25, 2, 2), (5, 1, 5)]);
    // 强化后常见组减半。
    assert_eq!(q.groups[0].weight, 35);
    assert_eq!((q.groups[1].weight, q.groups[2].weight), (25, 5));
    // 已开 3 个袋，距保底还剩 7 次；周期 10。
    assert_eq!((p.pity_distance, p.pity_cycle), (7, 10));
    // 预览前后下一个袋完全相同。
    let mut with = i.clone();
    let mut without = before;
    assert_eq!(with.issue(10, 1, 1), without.issue(10, 1, 1));
    assert_eq!(
        entry("base:ui_bag_preview")["fields"]["advances_rng"],
        false
    );
}

#[test]
fn opening_only_redeems_what_was_already_decided() {
    let mut i = issuer();
    let bag = i.issue_with(1, 1, 1, 9500, 0).unwrap();
    let progress = i.progress(1, 1);
    let r1 = i.open(bag.id, true).unwrap();
    let r2 = i.open(bag.id, true).unwrap();
    assert_eq!(r1, r2);
    assert_eq!(r1.items, bag.items);
    assert_eq!(i.progress(1, 1), progress);
}

#[test]
fn table_checks_cover_tiers_registry_mainline_and_decor() {
    let known = |k: &str| matches!(k, "c1" | "c2" | "u1" | "r1" | "r2");
    let tables: Vec<_> = BAG_TIERS.iter().map(|t| table(*t)).collect();
    assert!(check_bag_tables(&tables, &known, &|_| false).is_empty());
    // 缺三级：报一个错。
    let missing: Vec<_> = tables.iter().filter(|t| t.tier != 3).cloned().collect();
    assert_eq!(check_bag_tables(&missing, &known, &|_| false).len(), 1);
    // 主线必需首件 r2 出现在四张表里，各报 1 个错。
    assert_eq!(check_bag_tables(&tables, &known, &|k| k == "r2").len(), 4);
    // 未注册物品 u1 同理。
    assert_eq!(
        check_bag_tables(&tables, &|k| k != "u1", &|_| false).len(),
        4
    );
    for t in BAG_TIERS {
        let e = entry(&bag_table_id(t).unwrap());
        assert_eq!(e["fields"]["registered_items_only"], true);
        assert_eq!(e["fields"]["mainline_firsts"], false);
    }

    // 装饰表：只含装饰类与涂料。
    let decor = |k: &str| k.starts_with("decor_") || k.starts_with("dye_");
    let known2 = |k: &str| decor(k) || k == "pickaxe";
    let ok = [item("decor_rug", 1, 3), item("dye_red", 2, 1)];
    assert!(check_decor_table(&ok, &known2, &decor).is_empty());
    let bad = [
        item("pickaxe", 1, 1),
        item("ghost", 1, 1),
        item("dye_red", 0, 1),
    ];
    assert_eq!(check_decor_table(&bad, &known2, &decor).len(), 3);
    assert_eq!(check_decor_table(&[], &known2, &decor).len(), 1);
    let e = entry("base:loot_table_bag_decor");
    assert_eq!(e["fields"]["contains"][0], "decor");
    assert_eq!(e["fields"]["contains"][1], "dye");
}

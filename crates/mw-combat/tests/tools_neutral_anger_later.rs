//! 中立守护生物后期玩法验收：读分片，驱动 `tools_neutral_anger_later` 与既有 `AngerBoard`。
//! 期望值取自 Issue 说明列（保护 10 分钟、半径 16 格、60 秒、一对鹿角等）并手工推导。

use mw_combat::tools_neutral_anger_later::*;
use mw_combat::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "tools-neutral-anger-later";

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
    assert_eq!(want.len(), 8);
    assert_eq!(want, have);
    assert_eq!(all["entries"].as_array().unwrap().len(), 8);
}

#[test]
fn spawn_protection_lasts_ten_minutes_and_ends_on_first_strike() {
    assert_eq!(SPAWN_PROTECTION_MS, 600_000);
    let e = entry("base:ui_spawn_protection");
    assert_eq!(e["fields"]["duration_ms"], 600_000);
    assert_eq!(e["fields"]["damage_rules_changed"], false);

    let p = SpawnProtection::new(1_000);
    assert!(p.active(1_000) && !p.hostile_may_target(1_000));
    assert!(p.active(1_000 + 599_999));
    // 满 10 分钟整，保护结束。
    assert!(!p.active(1_000 + 600_000) && p.hostile_may_target(1_000 + 600_000));
    assert_eq!(p.damage_percent(), 100);

    // 第一击提前结束，即便才过了 1 分钟；结束后不会恢复。
    let mut q = SpawnProtection::new(0);
    q.on_player_strike(60_000);
    assert!(!q.active(60_001) && q.hostile_may_target(60_001));
    q.on_player_strike(61_000);
    assert!(!q.active(61_001));
    // 保护期结束后才出手，不改变状态。
    let mut r = SpawnProtection::new(0);
    r.on_player_strike(700_000);
    assert!(!r.active(700_000));
}

#[test]
fn guard_links_match_table_and_shard() {
    let table = MobTable::from_json(MOBS_JSON).unwrap();
    assert_eq!(guard_links(), table.guard_links);
    let facts = [
        (Guard::SnowElk, "frost_moss", "snow_elk", 1u64),
        (Guard::CrystalBeetle, "red_crystal", "crystal_beetle", 2),
        (Guard::VineSloth, "resin_vine", "vine_sloth", 2),
    ];
    for (g, block, mob, tier) in facts {
        assert_eq!(g.id(), format!("base:fauna_{mob}"));
        assert_eq!(g.guarded_block(), format!("base:specialty_{block}"));
        assert_eq!(g.link_id(), format!("base:guard_link_{block}"));
        assert_eq!(u64::from(g.tier()), tier);
        assert_eq!(Guard::of_block(g.guarded_block()), Some(g));
        let f = entry(g.id());
        assert_eq!(f["tier"], tier);
        assert_eq!(f["fields"]["temperament"], "neutral");
        assert_eq!(f["fields"]["guards"], g.guarded_block());
        let l = entry(g.link_id());
        assert_eq!(l["fields"]["radius"], u64::from(ANGER_RADIUS));
        assert_eq!(l["fields"]["hostile_ms"], ANGER_MS);
        assert_eq!(l["fields"]["block"], g.guarded_block());
        assert_eq!(l["fields"]["creature"], g.id());
    }
    assert_eq!((ANGER_RADIUS, ANGER_MS), (16, 60_000));
    // 只有藤树懒明确无爆炸反应。
    assert_eq!(Guard::VineSloth.anger_explosion(), Some(false));
    assert_eq!(Guard::SnowElk.anger_explosion(), None);
    assert_eq!(
        entry("base:guard_link_resin_vine")["fields"]["explosion"],
        false
    );
    assert!(entry("base:guard_link_frost_moss")["fields"]["explosion"].is_null());
}

#[test]
fn digging_frost_moss_angers_elk_within_16_for_60_seconds() {
    let links = guard_links();
    let at = [100, 20, 100];
    // 准星事先提示：对着霜苔丛会提示雪原驼鹿，对着石头不提示。
    assert_eq!(
        crosshair_warning("base:specialty_frost_moss"),
        Some("base:fauna_snow_elk")
    );
    assert_eq!(crosshair_warning("base:stone"), None);

    let creatures = [
        (1, "base:fauna_snow_elk", [116, 20, 100]), // 恰在 16 格
        (2, "base:fauna_snow_elk", [117, 20, 100]), // 17 格，超出
        (3, "base:fauna_crystal_beetle", [100, 20, 100]), // 近但不是守护者
        (4, "base:fauna_snow_elk", [100, 20, 84]),
    ];
    let mut board = AngerBoard::new();
    let hit = board.on_dig(&links, "base:specialty_frost_moss", at, &creatures, 5_000);
    assert_eq!(hit, [1, 4]);
    assert!(board.is_hostile(1, 5_000) && board.is_hostile(4, 64_999));
    assert!(!board.is_hostile(1, 65_000));
    assert!(!board.is_hostile(2, 5_000) && !board.is_hostile(3, 5_000));
    // 挖非守护方块没有影响。
    assert!(board
        .on_dig(&links, "base:stone", at, &creatures, 5_000)
        .is_empty());
    // 另外两种同样触发；红晶簇只让晶甲虫转敌对。
    let mut b2 = AngerBoard::new();
    let hit = b2.on_dig(&links, "base:specialty_red_crystal", at, &creatures, 0);
    assert_eq!(hit, [3]);
}

#[test]
fn antler_sheds_one_pair_per_game_day_without_killing() {
    assert_eq!(ANTLERS_PER_SHED, 2);
    assert_eq!(antlers_shed(1, 4, 5), 2);
    assert_eq!(antlers_shed(3, 4, 6), 12);
    assert_eq!(antlers_shed(3, 6, 6), 0);
    assert_eq!(antlers_shed(0, 0, 9), 0);
    let e = entry("base:antler");
    assert_eq!(e["tier"], 1);
    assert_eq!(e["fields"]["source"], "base:fauna_snow_elk");
    assert_eq!(e["fields"]["shed_pairs_per_game_day"], 1);
    assert_eq!(e["fields"]["requires_kill"], false);
    assert_eq!(e["fields"]["noncombat_sources"][0], "bone_meal_press");
    assert!(antler_replaces_bone(BoneUse::Decor));
    assert!(antler_replaces_bone(BoneUse::ToolHandle));
    assert!(!antler_replaces_bone(BoneUse::Other));
}

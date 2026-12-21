//! 后期敌对生物与野外动物玩法验收：读分片，驱动 `tools_hostile_fauna_later`。
//! 期望值由 Issue 说明列独立推导：连续 3 次油脂驯服、8 格吠叫、倒下 60 秒、不破坏方块。

use mw_combat::tools_hostile_fauna_later::*;
use mw_combat::{DataError, Hound, MobTable, MOBS_JSON};
use serde_json::Value;
use std::collections::BTreeSet;

fn data_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn shard() -> Value {
    let text = std::fs::read_to_string(data_path("shards/tools-hostile-fauna-later/shard.json"));
    serde_json::from_str(&text.unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    let e = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    e.unwrap_or_else(|| panic!("missing {id}")).clone()
}

#[test]
fn shard_ids_equal_plan() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(data_path("shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-hostile-fauna-later"]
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
    assert_eq!(have.len(), 20);
    assert!(
        std::path::Path::new(&data_path("shards/tools-hostile-fauna-later/README.md")).is_file()
    );
}

#[test]
fn hound_shard_matches_rules() {
    let f = &entry("base:fauna_work_hound")["fields"];
    assert_eq!(f["tame_feeds"], HOUND_TAME_FEEDS);
    assert_eq!(f["alert_radius"], HOUND_BARK_RADIUS);
    assert_eq!(f["down_ms"], HOUND_DOWN_MS);
    assert_eq!(f["min_stage"], HOUND_MIN_STAGE);
    assert_eq!(f["attacks"], hound_attacks());
    assert_eq!(f["can_die"], false);
    assert_eq!(f["needs_collar"], false);
    assert_eq!(
        entry("base:mob_shocker")["fields"]["breaks_blocks"],
        SHOCK_BREAKS_BLOCKS
    );
    assert_eq!(
        entry("base:mob_blinker")["fields"]["hit_damage"],
        BLINKER_HIT_DAMAGE
    );
}

#[test]
fn hound_tames_with_three_consecutive_fat_then_barks_with_direction() {
    let mut h = Hound::new();
    assert!(!h.feed("base:fat"));
    assert!(!h.feed("base:fat"));
    assert!(!h.feed("base:wool"), "喂别的会中断连续");
    for _ in 0..2 {
        assert!(!h.feed("base:fat"));
    }
    assert!(h.feed("base:fat"));
    let me = [0, 0, 0];
    let far = [9, 0, 0];
    let near_north_east = [3, 0, -6];
    assert_eq!(hound_bark(&h, me, &[far], 0), None, "9 格不吠叫");
    let bark = hound_bark(&h, me, &[far, [8, 0, 0], near_north_east], 0).unwrap();
    assert_eq!(bark.target, near_north_east);
    assert_eq!(bark.direction, Compass::N);
    let south = hound_bark(&h, me, &[[0, 0, 8]], 0).unwrap();
    assert_eq!(south.direction, Compass::S);
    assert_eq!(compass([0, 0, 0], [5, 0, -5]), Some(Compass::NE));
    assert_eq!(compass([0, 0, 0], [-5, 0, 5]), Some(Compass::SW));
    assert_eq!(compass([0, 0, 0], [-7, 0, 1]), Some(Compass::W));
    assert_eq!(compass([1, 2, 3], [1, 9, 3]), None);
}

#[test]
fn untamed_hound_is_silent_and_still() {
    let h = Hound::new();
    assert_eq!(hound_bark(&h, [0; 3], &[[1, 0, 1]], 0), None);
    assert_eq!(hound_follow_step(&h, [0; 3], [5, 0, 5], 0), [0; 3]);
}

#[test]
fn hound_never_dies_only_goes_down_for_sixty_seconds() {
    let mut h = Hound::new();
    for _ in 0..3 {
        h.feed("base:fat");
    }
    assert!(!hound_attacks());
    assert_eq!(hound_follow_step(&h, [0; 3], [4, 0, -4], 1_000), [1, 0, -1]);
    assert_eq!(hound_hurt(&mut h, 10_000), 70_000);
    assert_eq!(hound_bark(&h, [0; 3], &[[2, 0, 0]], 69_999), None);
    assert_eq!(hound_follow_step(&h, [0; 3], [4, 0, 0], 69_999), [0; 3]);
    assert!(hound_bark(&h, [0; 3], &[[2, 0, 0]], 70_000).is_some());
    assert!(h.tamed(), "倒下不会丢失驯服");
    // 倒下期间再次受伤不会缩短恢复时间。
    hound_hurt(&mut h, 20_000);
    assert_eq!(hound_hurt(&mut h, 0), 80_000);
    assert!(!hound_appears(3) && hound_appears(4));
}

#[test]
fn blinker_pushes_without_damage_and_targets_explosives() {
    assert!(blinker_attacks(TargetClass::Explosive));
    assert!(!blinker_attacks(TargetClass::Other));
    assert!(!neutral_aggro(false) && neutral_aggro(true));
    let hit = blinker_hit([0, 5, 0], [2, 5, -3], 4);
    assert_eq!((hit.damage, hit.pushed_to), (0, [6, 5, -7]));
    let near = blink_destination([10, 7, 10], 4, 99, 123);
    assert_eq!(near, blink_destination([10, 7, 10], 4, 99, 123));
    assert_eq!(near[1], 7);
    assert!((1..=4).contains(&near[0].abs_diff(10)) && (1..=4).contains(&near[2].abs_diff(10)));
}

#[test]
fn shocker_scatters_without_damage_or_block_breaks() {
    assert!(!std::hint::black_box(SHOCK_BREAKS_BLOCKS));
    let crowd = [
        (1, [1, 0, 0]),
        (2, [-2, 0, 2]),
        (3, [30, 0, 0]),
        (4, [0, 3, 0]),
    ];
    let out = shock_scatter([0; 3], &crowd, 5, 3, 7, 40);
    assert_eq!(out, shock_scatter([0; 3], &crowd, 5, 3, 7, 40));
    assert_eq!(out.iter().map(|m| m.0).collect::<Vec<_>>(), [1, 2, 4]);
    for ((id, to), (_, from)) in out.iter().zip(crowd.iter().filter(|c| c.0 != 3)) {
        assert_eq!(to[1], from[1], "生物 {id} 不上下位移");
        assert!(to[0] != from[0] && to[2] != from[2]);
        assert!(to[0].abs_diff(from[0]) <= 3 && to[2].abs_diff(from[2]) <= 3);
    }
    assert_ne!(
        out,
        shock_scatter([0; 3], &crowd, 5, 3, 7, 41),
        "不同刻挪法不同"
    );
}

#[test]
fn neutral_fauna_and_hostile_temper() {
    for id in [
        "base:fauna_boar",
        "base:fauna_sheep",
        "base:fauna_hare",
        "base:mob_blinker",
    ] {
        assert_eq!(temper(id), Some(Temper::Neutral));
    }
    assert_eq!(temper("base:fauna_work_hound"), Some(Temper::Tameable));
    assert_eq!(temper("base:mob_shocker"), Some(Temper::Hostile));
    assert_eq!(temper("base:unknown"), None);
    let items = |id| fauna_drops(id).iter().map(|d| d.item).collect::<Vec<_>>();
    assert_eq!(items("base:fauna_boar"), ["base:hide", "base:fat"]);
    assert_eq!(items("base:fauna_sheep"), ["base:wool"]);
    assert_eq!(items("base:fauna_hare"), ["base:hide", "base:bone"]);
    assert!(fauna_drops("base:fauna_hare").iter().all(|d| d.few));
    for id in ["base:fauna_boar", "base:fauna_sheep", "base:fauna_hare"] {
        let shard_drops = entry(id)["fields"]["drops"].clone();
        assert_eq!(shard_drops, serde_json::json!(items(id)));
    }
}

#[test]
fn loot_tables_have_noncombat_sources_and_no_reward_bag() {
    let rules = MobTable::from_json(MOBS_JSON).unwrap().drops;
    for zone in [Zone::Surface, Zone::Cave] {
        assert!(check_loot_table(zone, &rules).is_empty());
        assert!(loot_table(zone)
            .iter()
            .all(|d| !d.item.contains("reward_bag")));
    }
    let names = |z| loot_table(z).iter().map(|d| d.item).collect::<Vec<_>>();
    assert_eq!(names(Zone::Surface), ["base:bone", "base:hide"]);
    assert_eq!(&names(Zone::Cave)[2..], ["base:chitin", "base:membrane"]);
    let mut stripped = rules.clone();
    stripped
        .iter_mut()
        .find(|r| r.item == "base:membrane")
        .unwrap()
        .noncombat
        .clear();
    assert_eq!(
        check_loot_table(Zone::Cave, &stripped),
        [DataError::MissingAlternative("base:membrane".into())]
    );
    assert!(check_loot_table(Zone::Surface, &stripped).is_empty());
    assert_eq!(REWARD_BAG_SOURCES, ["elite", "vault"]);
    let cave = entry("base:loot_table_mob_cave");
    assert_eq!(cave["fields"]["reward_bag"], false);
}

#[test]
fn mob_drops_follow_zone() {
    let items = |id| mob_drops(id).iter().map(|d| d.item).collect::<Vec<_>>();
    assert_eq!(items("base:mob_slinger"), ["base:bone", "base:hide"]);
    assert_eq!(
        items("base:mob_crawler"),
        ["base:bone", "base:hide", "base:chitin"]
    );
    assert_eq!(
        items("base:mob_glider"),
        ["base:bone", "base:hide", "base:membrane"]
    );
    assert_eq!(items("base:mob_lurker"), ["base:bone", "base:hide"]);
    assert!(mob_drops("base:fauna_boar").is_empty());
    // 每个有掉落的敌对生物在登记的掉落规则里要么列为来源，要么只掉骨与生皮。
    let rules = MobTable::from_json(MOBS_JSON).unwrap().drops;
    for id in ["base:mob_crawler", "base:mob_glider"] {
        for d in mob_drops(id)
            .iter()
            .filter(|d| d.item == "base:chitin" || d.item == "base:membrane")
        {
            assert!(rules
                .iter()
                .any(|r| r.item == d.item && r.from.iter().any(|f| f == id)));
        }
    }
}

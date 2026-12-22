//! 内容分片加载器与预期计划防漂移验收测试（#582）。

use mw_content::catalog::{load_dir as load_catalog_dir, Phase};
use mw_content::{coverage, load_dir, load_shard, shard_plan, Coverage, ShardError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn load_shard_preserves_fields_and_rejects_duplicates_or_bad_ids() {
    let ok_path = Path::new(ROOT).join("tests/fixtures/shard_ok/demo/shard.json");
    let shard = load_shard(&std::fs::read_to_string(ok_path).unwrap()).unwrap();
    assert_eq!(shard.group, "demo");
    assert_eq!(shard.entries.len(), 3);
    assert_eq!(shard.entries[0].fields["hardness"], 3);
    assert_eq!(
        shard.entries[2].fields["recipes"][0]["machine"],
        "base:press"
    );

    let dup_json = r#"{
        "group": "dup_test",
        "entries": [
            {"id": "base:item_a", "kind": "item"},
            {"id": "base:item_a", "kind": "item"}
        ]
    }"#;
    assert_eq!(
        load_shard(dup_json),
        Err(ShardError::DuplicateId {
            id: "base:item_a".into(),
            group: "dup_test".into(),
        })
    );

    let bad_json = r#"{
        "group": "bad_test",
        "entries": [{"id": "Bad:Name", "kind": "item"}]
    }"#;
    assert_eq!(
        load_shard(bad_json),
        Err(ShardError::BadId("Bad:Name".into()))
    );
}

#[test]
fn load_dir_detects_cross_shard_duplicates_with_both_group_names() {
    let ok_dir = Path::new(ROOT).join("tests/fixtures/shard_ok");
    let loaded = load_dir(&ok_dir).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].group, "demo");

    let dup_dir = Path::new(ROOT).join("tests/fixtures/shard_dup");
    match load_dir(&dup_dir) {
        Err(ShardError::DuplicateId { id, group }) => {
            assert_eq!(id, "base:x");
            assert!(group.contains("alpha") && group.contains("beta"), "{group}");
        }
        other => panic!("预期跨分片重复报错，实际得到 {other:?}"),
    }
}

#[test]
fn coverage_and_unknown_group() {
    let ok_path = Path::new(ROOT).join("tests/fixtures/shard_ok/demo/shard.json");
    let shard = load_shard(&std::fs::read_to_string(ok_path).unwrap()).unwrap();
    let expected = vec![
        "base:demo_gear".to_owned(),
        "base:demo_ingot".to_owned(),
        "base:demo_missing".to_owned(),
    ];
    assert_eq!(
        coverage(&shard, &expected),
        Coverage {
            missing: vec!["base:demo_missing".into()],
            extra: vec!["base:demo_ore".into()],
        }
    );
    assert_eq!(
        shard_plan("不存在"),
        Err(ShardError::UnknownGroup("不存在".into()))
    );
}

#[test]
fn shard_plan_matches_all_catalog_non_skip_owned_ids() {
    let plan_raw = std::fs::read_to_string(Path::new(ROOT).join("data/shard-plan.json")).unwrap();
    let plan: BTreeMap<String, Vec<String>> = serde_json::from_str(&plan_raw).unwrap();
    // 192 组：手摇发电机单列为 power-hand-crank。
    assert_eq!(plan.len(), 192);
    let mut plan_ids = BTreeSet::new();
    for group in plan.keys() {
        let ids = shard_plan(group).unwrap();
        for id in ids {
            assert!(plan_ids.insert(id.clone()), "shard-plan 存在重复 id: {id}");
        }
    }
    // 厂房化：加 12 个厂房方块，去掉 4 个旧控制器与 1 个洁净室蓝图。
    // 光刻只留 5 到 7 档：少 2 个设备、五代晶片和芯片各 1 个。
    // 再加池式大堆芯的控制器与格架、整机汽轮机组、乏燃料水池与干式贮存场的控制器，与冷却、陈化两种燃料棒。
    // 芯片工序：15 种设备与终端、11 种中间品与成品芯片。
    assert_eq!(plan_ids.len(), 3740 + 5 + 2 + 1 + 15 + 11);

    let catalog_dir = Path::new(ROOT).join("data/catalog");
    let mut catalog_ids = BTreeSet::new();
    for cat in [
        "industry",
        "power",
        "logistics",
        "world",
        "bio",
        "magic",
        "endgame",
        "tools",
    ] {
        for file in load_catalog_dir(&catalog_dir, cat).unwrap() {
            for e in file.entries {
                if e.phase == Phase::Skip {
                    continue;
                }
                let existing: BTreeSet<&str> = e.existing.iter().map(String::as_str).collect();
                if e.ids.iter().all(|id| existing.contains(id.as_str())) {
                    continue;
                }
                for id in &e.ids {
                    if e.owner_for(id).is_none() {
                        catalog_ids.insert(id.clone());
                    }
                }
            }
        }
    }
    // 工业分片物品已接入默认物品表，目录里标为“已存在”，但分片计划仍列出它们。
    // 机器壳方块同样登记为方块与放置物品。
    let wired: BTreeSet<String> = mw_content::shard_items::INDUSTRY_GROUPS
        .iter()
        .flat_map(|g| load_shard(g.json).unwrap().entries)
        .filter(|e| e.kind == "item")
        .map(|e| e.id)
        .chain(
            mw_content::shard_blocks::shell_blocks()
                .unwrap()
                .into_iter()
                .map(|s| s.id),
        )
        // 物流方块同样登记为方块与放置物品。
        .chain(
            mw_content::logistics_blocks::logistics_blocks()
                .into_iter()
                // 工厂控制器与线缆由代码直接登记，不在分片计划里。
                .filter(|b| b.key != "controller" && b.key != "control_cable")
                .map(|b| b.id),
        )
        // 同频箱已由代码登记方块，资源包补了它的贴图条目。
        .chain(std::iter::once("base:freq_chest".to_string()))
        // 终局与魔法分组里的物品与方块的放置物品暂无合成配方，规则模块接线时补。
        .chain(
            mw_content::shard_items::ENDGAME_GROUPS
                .iter()
                .chain(mw_content::shard_items::MAGIC_GROUPS)
                .flat_map(|g| load_shard(g.json).unwrap().entries)
                .filter(|e| e.kind == "item" || e.kind == "block")
                .map(|e| e.id),
        )
        // 世界扩展包的后期方块（地形、地貌带、露头、深层遗迹）同样登记为方块与放置物品。
        .chain(
            mw_content::shard_items::WORLDEXT_GROUPS
                .iter()
                .flat_map(|g| load_shard(g.json).unwrap().entries)
                .filter(|e| e.kind == "block")
                .map(|e| e.id),
        )
        // 同频箱、篝火、灯笼与钨矿已有方块，目录因此记为已存在，分片计划仍列出它们。
        .chain(
            [
                "base:freq_chest",
                "base:campfire",
                "base:lantern",
                "base:ore_tungsten",
            ]
            .map(str::to_owned),
        )
        .collect();
    assert!(wired.is_subset(&plan_ids));
    catalog_ids.extend(wired);
    assert_eq!(plan_ids, catalog_ids);
}

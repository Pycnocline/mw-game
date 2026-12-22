mod catalog_support;
use catalog_support::{assert_covered, files, Counts};
use mw_content::catalog::{CatalogFile, Entry, Phase};

fn find<'a>(batches: &'a [CatalogFile], key: &str) -> &'a Entry {
    batches
        .iter()
        .flat_map(|f| &f.entries)
        .find(|e| e.listed_as == key)
        .unwrap_or_else(|| panic!("清单未找到 {key}"))
}

#[test]
fn bio_catalog_is_complete() {
    assert_covered(
        "bio",
        "bio",
        Counts {
            rows: 612,
            first: 311,
            later: 299,
            skip: 0,
            refs: 2,
            entries: 612,
        },
    );
    let batches = files("bio");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [93, 83, 95, 77, 56, 93, 81, 34]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("bio");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("bio", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("bio", &batches));
    let existing = catalog_support::existing_ids();
    assert!(
        mw_content::catalog::check(&batches, &|key| existing.contains(key))
            .iter()
            .any(|e| matches!(e, mw_content::catalog::CatalogError::Duplicate { .. }))
    );
}

use mw_content::catalog::{check, parse, CatalogError, Kind};
use std::collections::BTreeSet;

#[test]
fn sample_2_wheat_and_field_equipment() {
    let f = files("bio");
    let wheat = find(&f, "base:crop_wheat");
    assert_eq!(wheat.kind, Kind::Item);
    assert_eq!(wheat.phase, Phase::First);
    assert_eq!(wheat.origin, "crop-crossing");
    assert!(wheat.role.contains("4×60,000 毫秒；基础 1,500 千分件"));
    for e in f.iter().flat_map(|f| &f.entries) {
        assert_eq!(e.phase == Phase::First, e.file == "content");
        match e.section.as_str() {
            "18" => assert_eq!(e.kind, Kind::Block),
            "19" | "28" | "41" => assert_eq!(e.kind, Kind::Data),
            _ => (),
        }
    }
}

#[test]
fn sample_3_dish_labels_match_every_source_recipe() {
    let f = files("bio");
    let berry = find(&f, "base:dish_stew_berry_meat");
    assert_eq!(berry.attrs["craft"], "炖");
    assert_eq!(berry.attrs["satiety"], "6");
    assert_eq!(berry.attrs["groups"], "蔬果、肉蛋");
    assert_eq!(find(&f, "base:dish_stew_potato_meat").attrs["satiety"], "9");
    let mut count = 0;
    for e in f
        .iter()
        .flat_map(|f| &f.entries)
        .filter(|e| e.listed_as.starts_with("base:dish_"))
    {
        assert_eq!(e.class.as_deref(), Some("dish"));
        let (craft, _) = e.role.split_once('：').unwrap();
        let (body, groups) = e.role.rsplit_once("；类别 ").unwrap();
        let (_, satiety) = body.rsplit_once("；饱足 ").unwrap();
        assert_eq!(e.attrs["craft"], craft);
        assert_eq!(e.attrs["satiety"], satiety);
        assert_eq!(e.attrs["groups"], groups);
        count += 1;
    }
    assert_eq!(count, 70 + 31 + 54);
}

#[test]
fn sample_4_tofu_keeps_source_and_class_override() {
    let f = files("bio");
    let mut affected = BTreeSet::new();
    for e in f.iter().flat_map(|f| &f.entries) {
        if let Some(class) = e.attrs.get("cd30") {
            assert_eq!(class, "植物蛋白类");
            // Jerry 2026-12-21 定：豆腐按植物蛋白，登记册不再写肉蛋。
            assert!(e.role.contains("植物蛋白") && !e.role.contains("肉蛋食材"));
            affected.insert(e.listed_as.as_str());
        }
    }
    assert_eq!(
        affected,
        BTreeSet::from([
            "base:tofu",
            "base:dish_stirfry_tofu_bean",
            "base:dish_skewer_tofu_leek",
            "base:dish_burger_tofu",
            "base:dish_fry_tofu",
            "base:dish_fry_tofu_chili"
        ])
    );
}

#[test]
fn sample_5_shared_resources() {
    let mut f = files("bio");
    for key in ["base:salt", "base:sawdust"] {
        let e = find(&f, key);
        assert_eq!(e.owner, None);
        assert_eq!(e.phase, Phase::Later);
    }
    for key in ["base:specialty_frost_moss", "base:specialty_resin_vine"] {
        assert_eq!(find(&f, key).owner.as_deref(), Some("world"));
    }
    let mut world = f[0].clone();
    world.catalog = "world".into();
    world.entries.retain(|e| e.owner.is_some());
    for e in &mut world.entries {
        e.owner = None;
    }
    f[0].entries
        .iter_mut()
        .find(|e| e.listed_as == "base:specialty_frost_moss")
        .unwrap()
        .owner = None;
    f.push(world);
    let existing = catalog_support::existing_ids();
    assert!(check(&f, &|id| existing.contains(id))
        .iter()
        .any(|e| matches!(e,CatalogError::Duplicate{id,..} if id=="base:specialty_frost_moss")));
}

#[test]
fn sample_6_apiary_modules_and_extra_bees() {
    let f = files("bio");
    let e = find(&f, "base:apiary_module_temp");
    assert_eq!(e.phase, Phase::First);
    assert_eq!(e.tier.as_deref(), Some("3"));
    assert_eq!(e.origin, "gene-industry");
    let mut count = 0;
    for e in f
        .iter()
        .flat_map(|f| &f.entries)
        .filter(|e| e.section == "36")
    {
        assert_eq!(e.phase, Phase::Later);
        count += 1;
    }
    assert_eq!(count, 17);
}

#[test]
fn sample_7_registry_intersection() {
    let f = files("bio");
    assert_eq!(
        f.iter()
            .flat_map(|f| &f.entries)
            .flat_map(|e| &e.existing)
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        expected_existing()
    );
}

#[test]
fn sample_8_batches_stand_alone() {
    let ids = catalog_support::existing_ids();
    for batch in 1..=8 {
        let path = format!(
            "{}/data/catalog/bio-{batch:02}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let f = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(check(&[f], &|id| ids.contains(id)), []);
    }
}

/// 已存在的生物类标识：三项早先登记的，加上全部生物类分组（后期 14 个与首期 14 个）接入的物品与方块条目。
/// 归属玩法包的 7 个键（milk、egg、fodder、trough、pen_fence、seed_wheat、produce_wheat）不在默认表里，不标为已存在。
fn expected_existing() -> BTreeSet<&'static str> {
    let mut out = BTreeSet::from([
        "base:fiber",
        "base:specialty_resin_vine",
        "base:specialty_frost_moss",
        // 方块由牧场包登记，外观在默认材质包里。
        "base:trough",
        "base:pen_fence",
    ]);
    for g in mw_content::shard_items::INDUSTRY_GROUPS
        .iter()
        .filter(|g| g.name.starts_with("bio-"))
    {
        let shard = mw_content::shard::load_shard(g.json).unwrap();
        for e in shard
            .entries
            .into_iter()
            .filter(|e| e.kind == "item" || e.kind == "block")
            .filter(|e| {
                !mw_content::shard_items::is_pack_owned(mw_content::shard_items::item_key(&e.id))
            })
        {
            out.insert(Box::leak(e.id.into_boxed_str()));
        }
    }
    out
}

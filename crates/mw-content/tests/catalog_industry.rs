mod catalog_support;
use catalog_support::{assert_covered, covers, existing_ids, files, rows_of, Counts};
use mw_content::catalog::{check, parse, CatalogError, CatalogFile, Entry, Kind, Phase, MAX_BATCH};
use std::collections::BTreeMap;

fn find<'a>(files: &'a [CatalogFile], key: &str) -> &'a Entry {
    files
        .iter()
        .flat_map(|f| &f.entries)
        .find(|e| e.listed_as == key)
        .unwrap()
}

#[test]
fn every_listed_row_is_covered() {
    assert_covered(
        "industry",
        "industry-core",
        Counts {
            rows: 253,
            first: 154,
            later: 63,
            skip: 3,
            refs: 33,
            entries: 253,
        },
    );
    let batches = files("industry");
    assert_eq!(
        batches.iter().map(|f| f.entries.len()).collect::<Vec<_>>(),
        [99, 64, 90]
    );
    let mut totals = BTreeMap::new();
    for r in rows_of("industry-core") {
        *totals.entry(r.file).or_insert(0) += 1;
    }
    assert_eq!(totals["content"], 97 + 15);
    assert_eq!(totals["content-materials"], 111 + 9);
    assert_eq!(totals["content-supplement"], 21);
}

#[test]
fn files_parse_and_fit() {
    let mut f = files("industry").remove(0);
    assert!(matches!(parse("{}"), Err(CatalogError::Parse(_))));
    while f.entries.len() <= MAX_BATCH {
        f.entries.push(f.entries[0].clone());
    }
    assert_eq!(
        parse(&serde_json::to_string(&f).unwrap()),
        Err(CatalogError::TooMany {
            catalog: "industry".into(),
            batch: 1,
            n: MAX_BATCH + 1,
        })
    );
}

#[test]
fn existing_matches_registry() {
    let files = files("industry");
    let e = find(&files, "base:crusher");
    assert_eq!(e.kind, Kind::Block);
    assert_eq!(e.class.as_deref(), Some("machine"));
    assert_eq!(e.phase, Phase::First);
    assert_eq!(e.tier.as_deref(), Some("t1–t5"));
    assert_eq!(e.origin, "materials");
    for key in [
        "crusher",
        "lathe_t1",
        "wire_drawer_t1",
        "former_t1",
        "still_t1",
        "electrolyzer_t1",
        "water_pump_t1",
    ] {
        let id = format!("base:{key}");
        // 档位成组的条目（压碎机等 t1–t5）在机器壳方块接入后整组存在。
        let e = find(&files, &id);
        assert!(e.existing.contains(&id));
        assert!(e.existing.iter().all(|x| e.ids.contains(x)));
    }
}

#[test]
fn ids_match_listed_as() {
    let files = files("industry");
    let entries: Vec<_> = files.iter().flat_map(|f| &f.entries).collect();
    let materials: Vec<_> = entries
        .iter()
        .filter(|e| e.kind == Kind::Material)
        .collect();
    assert_eq!(materials.len(), 31);
    assert!(materials
        .iter()
        .all(|e| e.ids == [format!("material:{}", e.listed_as)]));
    assert_eq!(
        find(&files, "copper").tier.as_deref(),
        Some("加工档 0，硬度 2，导电")
    );
    for (key, n) in [
        ("base:molten_<材料>", 24),
        ("base:blueprint_<结构>", 11),
        ("base:outcrop_<矿石>", 16),
        ("base:residue_oil_k1", 4),
        ("base:wafer_g2", 3),
    ] {
        assert_eq!(find(&files, key).ids.len(), n);
    }
    // 227 个形态中的碎晶在副产表单列。31 个材料键与 17 个跨类引用另计。
    assert_eq!(
        entries
            .iter()
            .filter(|e| e.section == "8.1")
            .map(|e| e.ids.len())
            .sum::<usize>(),
        226
    );
    assert_eq!(
        entries.iter().map(|e| e.ids.len()).sum::<usize>(),
        // 厂房化：去掉洁净室蓝图 1 个与控制器 4 个，加厂房方块 28 个；五代晶片和芯片 2 个不做。
        // 芯片工序：再加 15 种设备与终端、11 种中间品与成品芯片。
        656 + 31 + 17 + 15 + 11
    );
}

#[test]
fn phase_rules_hold() {
    let files = files("industry");
    let mut excluded = Vec::new();
    for e in files.iter().flat_map(|f| &f.entries) {
        if e.phase == Phase::Skip {
            assert_eq!(e.skip_reason.as_deref(), Some("cd12"));
            excluded.push(e.listed_as.as_str());
        } else {
            let later = e.file == "content-supplement"
                || e.origin.contains("查漏")
                || e.origin.contains("补·");
            assert_eq!(
                e.phase,
                if later { Phase::Later } else { Phase::First },
                "{}",
                e.listed_as
            );
        }
    }
    assert_eq!(
        excluded,
        ["base:oil_field", "base:oil_seep", "base:crude_oil"]
    );
    assert_eq!(
        find(&files, "base:crude_oil").alias_of.as_deref(),
        Some("base:fluid_crude")
    );
    assert_eq!(find(&files, "base:pump_rig_t1").phase, Phase::Later);
}

#[test]
fn references_resolve() {
    let industry = files("industry");
    let iron = find(&industry, "base:ore_iron");
    assert_eq!(iron.owner.as_deref(), Some("world"));
    assert_eq!(iron.phase, Phase::First);
    let world = files("world");
    if !world.is_empty() {
        assert_eq!(
            world
                .iter()
                .flat_map(|f| &f.entries)
                .filter(|e| e.ids.contains(&iron.listed_as) && e.owner.is_none())
                .count(),
            1
        );
    }
    let fluids = find(
        &industry,
        "base:fluid_crude、base:fluid_gas、base:fluid_brine、base:pump_t2 至 base:pump_t6",
    );
    assert_eq!(fluids.ids.len(), 8);
    assert_eq!(fluids.owner.as_deref(), Some("world"));
    let mixed = find(&industry, "base:wrench、base:tool_wrench");
    assert_eq!(mixed.owner_for("base:wrench"), Some("tools"));
    assert_eq!(mixed.owner_for("base:tool_wrench"), Some("logistics"));
}

#[test]
fn deleting_any_row_breaks_coverage() {
    let mut batches = files("industry");
    for i in 0..batches.len() {
        for j in 0..batches[i].entries.len() {
            let e = batches[i].entries.remove(j);
            assert!(!covers("industry-core", &batches), "{}", e.listed_as);
            batches[i].entries.insert(j, e);
        }
    }
}

#[test]
fn ids_are_well_formed_and_unique() {
    let existing = existing_ids();
    let mut batches = files("industry");
    let mut owner = batches[0].clone();
    owner.catalog = "world".into();
    let mut iron = find(&batches, "base:ore_iron").clone();
    iron.owner = None;
    owner.entries = vec![iron];
    batches.push(owner);
    // 隔离引用与对应的申明，避免把其他世界条目也带入本例。
    batches[0]
        .entries
        .retain(|e| e.listed_as == "base:ore_iron");
    batches.drain(1..3);
    assert_eq!(check(&batches, &|id| existing.contains(id)), []);
    batches[0].entries[0].owner = None;
    assert!(matches!(
        &check(&batches, &|id| existing.contains(id))[..],
        [CatalogError::Duplicate { .. }]
    ));
}

#[test]
fn check_returns_all_independent_problems() {
    use CatalogError::*;
    let mut f = files("industry").remove(0);
    f.entries.truncate(2);
    f.entries[0].phase = Phase::Skip;
    f.entries[0].existing.clear();
    f.entries[0].alias_of = Some("base:unknown".into());
    f.entries[1].skip_reason = Some("cd12".into());
    f.entries[1]
        .ids
        .extend(["base:bad__id".into(), "material:abc_2".into()]);
    f.entries[1].existing.push("base:unknown".into());
    let existing = existing_ids();
    let errors = check(&[f], &|id| existing.contains(id));
    assert_eq!(errors.len(), 7, "{errors:?}");
    assert!(errors.contains(&SkipWithoutReason {
        id: "base:workbench".into()
    }));
    assert!(errors.contains(&ReasonWithoutSkip {
        id: "base:furnace".into()
    }));
    assert!(errors.contains(&ExistingMismatch {
        id: "base:workbench".into(),
        expected: true
    }));
    assert!(errors.contains(&ExistingMismatch {
        id: "base:unknown".into(),
        expected: false
    }));
    assert!(errors.contains(&BadId {
        id: "base:bad__id".into()
    }));
    assert!(errors.contains(&BadId {
        id: "material:abc_2".into()
    }));
    assert!(errors.contains(&DanglingRef {
        id: "base:workbench".into(),
        target: "base:unknown".into()
    }));
}

#[test]
fn a_loaded_owner_must_actually_declare_the_id() {
    let registered = existing_ids();
    let mut batches = files("industry");
    let mut absent = batches[0].clone();
    absent.catalog = "power".into();
    absent.entries.clear();
    batches.push(absent);
    let errors = check(&batches, &|id| registered.contains(id));
    for id in ["base:control_board_t7", "base:cable_t0"] {
        assert!(errors.contains(&CatalogError::DanglingRef {
            id: id.into(),
            target: "power".into()
        }));
    }
    let mut one = batches[0].clone();
    one.entries.truncate(1);
    assert!(matches!(
        &check(&[one.clone(), one], &|id| registered.contains(id))[..],
        [CatalogError::Duplicate { .. }]
    ));
}

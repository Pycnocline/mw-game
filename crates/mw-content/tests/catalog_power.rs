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
fn power_catalog_is_complete() {
    assert_covered(
        "power",
        "power",
        Counts {
            rows: 298,
            first: 186,
            later: 102,
            skip: 3,
            refs: 7,
            entries: 298,
        },
    );
    let batches = files("power");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [99, 96, 67, 45]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("power");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("power", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("power", &batches));
    let existing = catalog_support::existing_ids();
    assert!(
        mw_content::catalog::check(&batches, &|key| existing.contains(key))
            .iter()
            .any(|e| matches!(e, mw_content::catalog::CatalogError::Duplicate { .. }))
    );
}

use mw_content::catalog::{check, CatalogError, Kind};
use std::collections::BTreeSet;

#[test]
fn sample_2_prefix_and_first_generator() {
    let f = files("power");
    let e = find(&f, "generator");
    assert_eq!(e.kind, Kind::Block);
    assert_eq!(e.ids, ["base:generator"]);
    assert_eq!(e.existing, e.ids);
    assert_eq!(e.phase, Phase::First);
    assert_eq!(e.tier.as_deref(), Some("1"));
    assert!(e.role.contains("上限 30"));
    let g = find(&f, "generator_t2");
    // 机器壳方块接入后，二档发电机有了占位方块与放置物品。
    assert_eq!(g.existing, ["base:generator_t2"]);
    assert!(g.role.contains("上限 90"));
}

#[test]
fn sample_3_coverage_and_implicit_entries() {
    let f = files("power");
    let steam = find(&f, "steam_engine_t1");
    assert_eq!(steam.phase, Phase::Later);
    assert_eq!(steam.origin, "核对（steam-boilers.md）");
    assert_eq!(find(&f, "geothermal_vent").phase, Phase::Later);
}

#[test]
fn sample_4_decisions_and_pending_salts() {
    let f = files("power");
    for (key, reason) in [
        ("fission_chamber_ext_t3", "cd7"),
        ("salt_reactor_controller_t4", "cd8"),
        ("salt_reactor_casing_t4", "cd8"),
    ] {
        let e = find(&f, key);
        assert_eq!(e.phase, Phase::Skip);
        assert_eq!(e.skip_reason.as_deref(), Some(reason));
    }
    for key in ["steam_superheated", "steam_superheater_t3"] {
        assert_eq!(find(&f, key).phase, Phase::Later);
    }
    let pending = f
        .iter()
        .flat_map(|f| &f.entries)
        .filter(|e| e.design_pending)
        .map(|e| {
            assert_eq!(e.phase, Phase::Later);
            e.listed_as.as_str()
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        pending,
        BTreeSet::from([
            "fuel_salt_processor_t4",
            "fuel_salt",
            "breeder_salt",
            "spent_salt"
        ])
    );
}

#[test]
fn sample_5_owner_cannot_be_replaced_with_a_second_declaration() {
    let mut f = files("power");
    for (owner, keys) in [
        (
            "industry",
            &["control_board_t1", "light_oil", "distilled_water"][..],
        ),
        ("bio", &["sawdust"]),
        ("tools", &["brick", "wrench", "indicator_lamp"]),
    ] {
        for key in keys {
            assert_eq!(find(&f, key).owner.as_deref(), Some(owner));
        }
    }
    f.iter_mut()
        .flat_map(|f| &mut f.entries)
        .find(|e| e.listed_as == "light_oil")
        .unwrap()
        .owner = None;
    f.extend(files("industry"));
    let existing = catalog_support::existing_ids();
    assert!(check(&f, &|id| existing.contains(id))
        .iter()
        .any(|e| matches!(e,CatalogError::Duplicate{id,..} if id=="base:light_oil")));
}

#[test]
fn sample_6_current_inventory() {
    let f = files("power");
    let known = f
        .iter()
        .flat_map(|f| &f.entries)
        .flat_map(|e| &e.existing)
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut expected = [
        "generator",
        "solar_panel_t1",
        "battery",
        "cable",
        "charcoal",
        "coal",
    ]
    .map(|k| format!("base:{k}"))
    .into_iter()
    .collect::<BTreeSet<_>>();
    expected.extend((0..=7).map(|n| format!("base:cable_t{n}")));
    // 工业分片接入默认物品表后，目录里列出的分片物品也已存在（见 shard_items.rs）。
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let wired: BTreeSet<String> = mw_content::shard::load_dir(&dir)
        .unwrap()
        .into_iter()
        .filter(|s| {
            ["industry-", "power-", "logistics-", "world-"]
                .iter()
                .any(|p| s.group.starts_with(p))
                // 工具类与生物类只接入后期分组。
                || mw_content::shard_items::INDUSTRY_GROUPS
                    .iter()
                    .any(|g| {
                        g.name == s.group
                            && (g.name.starts_with("tools-") || g.name.starts_with("bio-cls-"))
                    })
        })
        .flat_map(|s| s.entries)
        .filter(|e| e.kind == "item")
        .map(|e| e.id)
        .collect();
    expected.extend(
        f.iter()
            .flat_map(|f| &f.entries)
            .flat_map(|e| &e.ids)
            .filter(|id| wired.contains(*id))
            .cloned(),
    );
    // 工业与电力分片里的机器壳方块也已登记为方块与放置物品。
    let shells: BTreeSet<String> = mw_content::shard_blocks::shell_blocks()
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    expected.extend(
        f.iter()
            .flat_map(|f| &f.entries)
            .flat_map(|e| &e.ids)
            .filter(|id| shells.contains(*id))
            .cloned(),
    );
    // 工具与装备后期分组（block-variants）把砖登记为占位方块与放置物品，指示灯接了信号电路，电力清单也引用它们。
    expected.extend(["base:brick", "base:indicator_lamp"].map(str::to_owned));
    assert_eq!(known, expected);
}

#[test]
fn sample_7_line_capacity_is_left_open() {
    let f = files("power");
    let cable = find(&f, "cable_t4");
    assert!(cable.role.contains("容量待定"));
    assert_eq!(cable.phase, Phase::Later);
    assert!(cable.attrs.is_empty());
    assert_eq!(find(&f, "cable").alias_of.as_deref(), Some("base:cable_t0"));
}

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
fn endgame_catalog_is_complete() {
    assert_covered(
        "endgame",
        "endgame",
        Counts {
            rows: 258,
            first: 139,
            later: 101,
            skip: 5,
            refs: 0,
            entries: 245,
        },
    );
    let batches = files("endgame");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [72, 81, 92]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("endgame");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("endgame", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("endgame", &batches));
    let existing = catalog_support::existing_ids();
    assert!(
        mw_content::catalog::check(&batches, &|key| existing.contains(key))
            .iter()
            .any(|e| matches!(e, mw_content::catalog::CatalogError::Duplicate { .. }))
    );
}

use std::collections::BTreeSet;

#[test]
fn sample_2_ranges_and_their_counts() {
    let f = files("endgame");
    for (key, n) in [
        ("base:bulk_capsule_t5 … _t7（3 项）", 3),
        ("base:vault_layer_t1 … _t8（8 项）", 8),
        ("base:resolver_controller_t3 … _t7（5 项）", 5),
    ] {
        assert_eq!(find(&f, key).ids.len(), n);
    }
    let capsule = find(&f, "base:bulk_capsule_t5 … _t7（3 项）");
    assert_eq!(
        capsule.ids,
        [
            "base:bulk_capsule_t5",
            "base:bulk_capsule_t6",
            "base:bulk_capsule_t7"
        ]
    );
    assert_eq!(capsule.phase, Phase::Later);
    assert_eq!(
        f.iter()
            .flat_map(|f| &f.entries)
            .map(|e| e.ids.len())
            .sum::<usize>(),
        302
    );
}

#[test]
fn sample_3_merged_targets_are_counted_once() {
    let f = files("endgame");
    let iron = find(&f, "base:dense_core_iron");
    assert_eq!(iron.attrs["orig_target"], "10000");
    assert_eq!(iron.attrs["target"], "20000");
    assert_eq!(iron.phase, Phase::First);
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/design/endgame/content.md"
    ))
    .unwrap();
    let mut count = 0;
    let mut total = 0;
    for line in text
        .lines()
        .filter(|l| l.starts_with("| `base:dense_core_"))
    {
        let cells = line
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>();
        let e = find(&f, cells[0].trim_matches('`'));
        assert_eq!(e.file, "content-items");
        assert_eq!(e.merged_from, ["content"]);
        assert_eq!(e.attrs["orig_target"], cells[2].replace(',', ""));
        assert_eq!(e.attrs["target"], cells[3].replace(',', ""));
        total += e.attrs["target"].parse::<u32>().unwrap();
        count += 1;
    }
    assert_eq!((count, total), (13, 133_000));
}

fn points(e: &Entry) -> u32 {
    assert_eq!(
        e.tier.as_deref().unwrap().strip_prefix("点数 ").unwrap(),
        e.attrs["points"]
    );
    e.attrs["points"].parse().unwrap()
}

#[test]
fn sample_4_confirmed_tree_has_35_points() {
    let f = files("endgame");
    let nodes = f
        .iter()
        .flat_map(|b| &b.entries)
        .filter(|e| e.section == "2" && e.listed_as.starts_with("base:star_forge_up_"));
    let mut scores = vec![];
    for e in nodes {
        assert_eq!(e.phase, Phase::First);
        scores.push(points(e));
    }
    assert_eq!(scores, [3, 3, 4, 2, 3, 3, 2, 3, 1, 4, 2, 5]);
    assert_eq!(scores.iter().sum::<u32>(), 35);
    assert_eq!(points(find(&f, "base:star_forge_up_final_license")), 5);
}

#[test]
fn sample_5_unapproved_nodes_are_separate() {
    let f = files("endgame");
    let mut total = 0;
    let mut names = BTreeSet::new();
    for e in f
        .iter()
        .flat_map(|b| &b.entries)
        .filter(|e| e.phase == Phase::Skip)
    {
        assert_eq!(e.skip_reason.as_deref(), Some("cd34"));
        names.insert(e.listed_as.strip_prefix("base:star_forge_up_").unwrap());
        total += points(e);
    }
    assert_eq!(total, 15);
    assert_eq!(
        names,
        BTreeSet::from([
            "ring2_license",
            "ring3_license",
            "parity",
            "ledger_boost",
            "shard_export"
        ])
    );
}

#[test]
fn sample_6_confirmed_new_structures() {
    let f = files("endgame");
    for (key, tier) in [
        ("base:star_forge_final_bay", "t7"),
        ("base:catalyst_drain_valve", "t5"),
    ] {
        let e = find(&f, key);
        assert_eq!(e.phase, Phase::First);
        assert_eq!(e.tier.as_deref(), Some(tier));
    }
    assert!(find(&f, "base:catalyst_drain_valve")
        .role
        .contains("不销毁"));
}

/// 本轮接入分组（`ENDGAME_GROUPS`）里的 item 与 block 标识：这些条目在登记册里标为已存在。
fn wired_ids() -> std::collections::BTreeSet<String> {
    mw_content::shard_items::ENDGAME_GROUPS
        .iter()
        .flat_map(|g| mw_content::shard::load_shard(g.json).unwrap().entries)
        .filter(|e| e.kind == "item" || e.kind == "block")
        .map(|e| e.id)
        .collect()
}

#[test]
fn sample_7_only_wired_ids_are_existing() {
    let f = files("endgame");
    let wired = wired_ids();
    let mut supplementary = 0;
    for e in f.iter().flat_map(|f| &f.entries) {
        // 已存在的只能是接入分组里的标识，且条目里接入的标识全部列出。
        let want: Vec<_> = e
            .ids
            .iter()
            .filter(|i| wired.contains(*i))
            .cloned()
            .collect();
        assert_eq!(e.existing, want, "{}", e.listed_as);
        assert!(e.owner.is_none());
        // 交接统计把 36 条“补全”计入后续阶段。
        if e.origin == "补全" {
            supplementary += 1;
            assert_eq!(e.phase, Phase::Later);
        }
    }
    assert_eq!(supplementary, 36);
}

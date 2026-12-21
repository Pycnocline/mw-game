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
fn magic_catalog_is_complete() {
    assert_covered(
        "magic",
        "magic",
        Counts {
            rows: 386,
            first: 274,
            later: 112,
            skip: 0,
            refs: 0,
            entries: 386,
        },
    );
    let batches = files("magic");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [100, 98, 92, 96]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("magic");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("magic", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("magic", &batches));
    let existing = catalog_support::existing_ids();
    assert!(
        mw_content::catalog::check(&batches, &|key| existing.contains(key))
            .iter()
            .any(|e| matches!(e, mw_content::catalog::CatalogError::Duplicate { .. }))
    );
}

use mw_content::catalog::Kind;

/// 已接入分组（`MAGIC_GROUPS`）里的 item 与 block 标识：这些条目在登记册里标为已存在。
/// 由玩法模块声明的方块（`DECLARED_BY_MODULE`）不登记，不算已存在。
fn wired_ids() -> std::collections::BTreeSet<String> {
    mw_content::shard_items::MAGIC_GROUPS
        .iter()
        .flat_map(|g| mw_content::shard::load_shard(g.json).unwrap().entries)
        .filter(|e| e.kind == "item" || e.kind == "block")
        .filter(|e| {
            !mw_content::shard_extra::DECLARED_BY_MODULE.contains(&e.id.split_once(':').unwrap().1)
        })
        .map(|e| e.id)
        .collect()
}

#[test]
fn sample_2_facilities_and_declarations() {
    let f = files("magic");
    let wired = wired_ids();
    for e in f.iter().flat_map(|f| &f.entries) {
        assert!(e.owner.is_none());
        // 已存在的只能是接入分组里的标识，且条目里接入的标识全部列出。
        let want: Vec<_> = e
            .ids
            .iter()
            .filter(|i| wired.contains(*i))
            .cloned()
            .collect();
        assert_eq!(e.existing, want, "{}", e.listed_as);
    }
    for (key, tier, origin) in [
        ("base:node_core", "t3", "node-crafting"),
        ("base:free_essence_vent", "t2", "warp-events"),
    ] {
        let e = find(&f, key);
        assert_eq!(e.kind, Kind::Block);
        assert_eq!(e.class.as_deref(), Some("machine"));
        assert_eq!(e.tier.as_deref(), Some(tier));
        assert_eq!(e.origin, origin);
        assert_eq!(e.phase, Phase::First);
    }
}

fn number(e: &Entry, field: &str, after: &str, expected: &str) {
    let tail = if after.is_empty() {
        e.role.as_str()
    } else {
        e.role.split_once(after).unwrap().1
    };
    let digits = tail.split_whitespace().next().unwrap().replace(',', "");
    assert_eq!(digits, expected, "{}", e.listed_as);
    assert_eq!(e.attrs[field], digits);
}

#[test]
fn sample_3_storage_and_orb_capacities() {
    let f = files("magic");
    for (key, kinds, total) in [
        ("base:essence_cell_t2", "8", "8000"),
        ("base:essence_cell_t3", "11", "64000"),
    ] {
        let e = find(&f, key);
        number(e, "kinds", "", kinds);
        number(e, "total", "共 ", total);
    }
    for (tier, n) in [(1, "5000"), (2, "25000"), (3, "125000")] {
        number(
            find(&f, &format!("base:life_orb_t{tier}")),
            "cap_ml",
            "上限 ",
            n,
        );
    }
}

#[test]
fn sample_4_cleansing_does_not_reset_instability() {
    let f = files("magic");
    let e = find(&f, "base:cleansing_cloth");
    assert_eq!(e.phase, Phase::First);
    assert_eq!(e.tier.as_deref(), Some("t1"));
    assert!(e.role.contains("不清除失稳计数、不返还成本"));
}

#[test]
fn sample_5_runes() {
    let f = files("magic");
    number(
        find(&f, "base:life_altar_rune_capacity"),
        "store_ml",
        "+",
        "2000",
    );
    number(
        find(&f, "base:life_altar_rune_speed"),
        "rate_ml_s",
        "+",
        "5",
    );
    assert_eq!(find(&f, "base:life_altar_rune_orb").phase, Phase::Later);
}

#[test]
fn sample_6_banner_is_decor() {
    let f = files("magic");
    let e = find(&f, "base:deco_banner");
    assert_eq!(e.kind, Kind::Block);
    assert_eq!(e.class.as_deref(), Some("decor"));
    assert_eq!(e.phase, Phase::First);
}

#[test]
fn sample_7_only_coverage_files_are_deferred() {
    let f = files("magic");
    let mut counts = [0, 0];
    for e in f.iter().flat_map(|b| &b.entries) {
        match e.file.as_str() {
            "content-coverage-a" => counts[0] += 1,
            "content-coverage-b" => counts[1] += 1,
            _ => {
                assert_eq!(e.phase, Phase::First);
                continue;
            }
        }
        assert_eq!(e.phase, Phase::Later);
    }
    assert_eq!(counts, [58, 54]);
}

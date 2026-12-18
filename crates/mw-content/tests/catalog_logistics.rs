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
fn logistics_catalog_is_complete() {
    assert_covered(
        "logistics",
        "logistics",
        Counts {
            rows: 160,
            first: 89,
            later: 70,
            skip: 0,
            refs: 1,
            entries: 160,
        },
    );
    let batches = files("logistics");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [98, 62]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("logistics");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("logistics", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("logistics", &batches));
    let existing = catalog_support::existing_ids();
    assert!(
        mw_content::catalog::check(&batches, &|key| existing.contains(key))
            .iter()
            .any(|e| matches!(e, mw_content::catalog::CatalogError::Duplicate { .. }))
    );
}

use mw_content::catalog::{check, CatalogError, Kind};

#[test]
fn sample_2_range_endpoints() {
    let f = files("logistics");
    let chest = find(&f, "base:chest_t{1..3}");
    assert_eq!(
        chest.ids,
        ["base:chest_t1", "base:chest_t2", "base:chest_t3"]
    );
    assert_eq!(chest.tier.as_deref(), Some("t1 至 t3 二至四级"));
    assert!(chest.role.contains("36、54、72 格"));
    let mass = find(&f, "base:mass_vault_t{0..7}");
    assert_eq!(mass.ids.len(), 8);
    assert_eq!(mass.ids[7], "base:mass_vault_t7");
    assert_eq!(
        f.iter()
            .flat_map(|b| &b.entries)
            .map(|e| e.ids.len())
            .sum::<usize>(),
        284
    );
}

#[test]
fn sample_3_storage_continues_to_use_existing_ids() {
    let f = files("logistics");
    for key in ["base:chest", "base:tank", "base:warehouse"] {
        let e = find(&f, key);
        assert_eq!(e.existing, [key]);
        assert_eq!(e.phase, Phase::First);
    }
    assert!(find(&f, "base:warehouse").role.contains("不并入散货桶系"));
}

#[test]
fn sample_4_pending_designs() {
    let f = files("logistics");
    for key in [
        "base:transfer_node_fluid",
        "base:chest_display",
        "base:chest_blast",
        "base:chest_vacuum",
        "base:filter_card_tag",
    ] {
        let e = find(&f, key);
        assert!(e.design_pending);
        assert_eq!(e.phase, Phase::Later);
    }
    assert_eq!(find(&f, "base:transfer_node_fluid").kind, Kind::Block);
}

#[test]
fn sample_5_only_the_cables_are_power_references() {
    let f = files("logistics");
    let row = find(&f, "base:cable_t{0..7}");
    assert_eq!(row.owner.as_deref(), Some("power"));
    assert_eq!(row.ids.len(), 8);
    let mut power = f[0].clone();
    power.catalog = "power".into();
    let mut copy = row.clone();
    copy.owner = None;
    power.entries = vec![copy.clone()];
    let mut log = f[0].clone();
    log.entries = vec![row.clone()];
    let existing = catalog_support::existing_ids();
    let mut pair = [log, power];
    assert!(check(&pair, &|id| existing.contains(id)).is_empty());
    pair[0].entries[0] = copy;
    let errors = check(&pair, &|id| existing.contains(id));
    assert_eq!(errors.len(), 8);
    assert!(errors
        .iter()
        .all(|e| matches!(e, CatalogError::Duplicate { .. })));
}

#[test]
fn sample_6_warehouse_and_lamp_have_one_owner() {
    let f = files("logistics");
    let ind = files("industry");
    for key in [
        "base:status_lamp",
        "base:warehouse",
        "base:tank",
        "base:chest",
    ] {
        assert_eq!(find(&f, key).owner, None);
        assert_eq!(find(&ind, key).owner.as_deref(), Some("logistics"));
    }
    assert_eq!(find(&f, "base:status_lamp").phase, Phase::Later);
}

fn pending_matches(e: &Entry) -> bool {
    let later = e.phase == Phase::Later;
    e.design_pending == later && e.origin.contains("待补设计") == later
}

#[test]
fn sample_7_every_pending_marker_tracks_its_source() {
    let f = files("logistics");
    let mut pending = 0;
    for e in f.iter().flat_map(|f| &f.entries) {
        assert!(pending_matches(e), "{}", e.listed_as);
        if e.design_pending {
            pending += 1;
        }
        let mut changed = e.clone();
        changed.origin = if e.design_pending {
            String::new()
        } else {
            "待补设计".into()
        };
        assert!(!pending_matches(&changed));
    }
    assert_eq!(pending, 70);
}

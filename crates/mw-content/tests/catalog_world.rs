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
fn world_catalog_is_complete() {
    assert_covered(
        "world",
        "world",
        Counts {
            rows: 361,
            first: 253,
            later: 108,
            skip: 0,
            refs: 0,
            entries: 361,
        },
    );
    let batches = files("world");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [88, 92, 94, 87]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("world");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("world", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("world", &batches));
    let existing = catalog_support::existing_ids();
    assert!(
        mw_content::catalog::check(&batches, &|key| existing.contains(key))
            .iter()
            .any(|e| matches!(e, mw_content::catalog::CatalogError::Duplicate { .. }))
    );
}

use mw_content::catalog::Kind;

#[test]
fn sample_2_home_and_frontier_roots() {
    let f = files("world");
    let home = find(&f, "base:ore_root_{0,1,2,3,4}");
    assert_eq!(home.ids.len(), 5);
    assert_eq!(home.existing, home.ids);
    let frontier = find(&f, "base:ore_root_{5,6,7,8,9,10,11}");
    // 远外域的两种矿根已登记。
    assert_eq!(frontier.existing, ["base:ore_root_7", "base:ore_root_8"]);
    assert_eq!(frontier.ids.len(), 2 + 2 + 2 + 1);
    assert!(frontier
        .role
        .contains("近外域 2、远外域 2、深外域 2、浮礁 1"));
    assert_eq!(
        f.iter()
            .flat_map(|b| &b.entries)
            .map(|e| e.ids.len())
            .sum::<usize>(),
        612
    );
}

#[test]
fn sample_3_resources_owned_by_world() {
    let f = files("world");
    assert!(f.iter().flat_map(|f| &f.entries).all(|e| e.owner.is_none()));
    for key in ["base:ore_iron", "base:clay", "base:ore_tungsten"] {
        assert_eq!(find(&f, key).existing, [key]);
    }
    for key in ["base:ore_silver", "base:ore_titanium"] {
        assert!(find(&f, key).existing.is_empty());
    }
    let ind = files("industry");
    for key in [
        "base:specialty_frost_moss",
        "base:specialty_resin_vine",
        "base:specialty_red_crystal",
    ] {
        assert_eq!(find(&ind, key).owner.as_deref(), Some("world"));
        assert_eq!(find(&f, key).kind, Kind::Block);
    }
}

#[test]
fn sample_4_milestones_are_only_triggers() {
    let f = files("world");
    let pump = find(&f, "base:trophy_world_first_pump");
    assert!(pump.role.contains("首次从流体田连续抽取满一个衰减周期"));
    let mut total = 0;
    for e in f.iter().flat_map(|f| &f.entries) {
        assert_eq!(e.kind == Kind::Trigger, e.section == "29");
        if e.kind == Kind::Trigger {
            total += 1;
            assert_eq!(e.class.as_deref(), Some("trophy_trigger"));
            assert_eq!(e.phase, Phase::Later);
            assert!(e.existing.is_empty());
        }
    }
    assert_eq!(total, 12);
}

#[test]
fn sample_5_vent_distinguishes_text_from_confirmed_decision() {
    let f = files("world");
    let e = find(&f, "base:surface_vent_{near,far,deep}");
    assert!(e.role.contains("卤水"));
    assert_eq!(e.ids.len(), 3);
    assert_eq!(e.phase, Phase::Later);
    assert_eq!(e.attrs["conflict"], "cd24");
}

#[test]
fn sample_6_deposits() {
    let f = files("world");
    for id in ["base:fluid_crude", "base:fluid_gas", "base:fluid_brine"] {
        assert_eq!(find(&f, id).kind, Kind::Fluid);
        assert_eq!(find(&f, id).phase, Phase::First);
    }
}

#[test]
fn sample_7_landing_flag() {
    let f = files("world");
    let e = find(&f, "base:landing_flag");
    assert_eq!(e.phase, Phase::Later);
    assert_eq!(e.tier.as_deref(), Some("2"));
    assert_eq!(e.origin, "region-access");
    assert!(e.existing.is_empty());
}

#[test]
fn gate_rows_include_three_milestone_sources() {
    let f = files("world");
    let gates = f
        .iter()
        .flat_map(|b| &b.entries)
        .filter(|e| {
            ["gate-network", "gated-realm", "pocket-plots"]
                .iter()
                .any(|s| e.origin.contains(s))
        })
        .collect::<Vec<_>>();
    assert_eq!(gates.len(), 63);
    assert_eq!(
        gates
            .iter()
            .filter(|e| e.origin.contains("pocket-plots"))
            .count(),
        21
    );
    for e in gates {
        assert_eq!(
            e.class.as_deref(),
            Some(if e.kind == Kind::Trigger {
                "trophy_trigger"
            } else {
                "gates"
            })
        );
    }
}

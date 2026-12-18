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
fn tools_catalog_is_complete() {
    assert_covered(
        "tools",
        "tools",
        Counts {
            rows: 435,
            first: 76,
            later: 350,
            skip: 8,
            refs: 1,
            entries: 435,
        },
    );
    let batches = files("tools");
    assert_eq!(
        batches.iter().map(|b| b.entries.len()).collect::<Vec<_>>(),
        [91, 97, 96, 96, 55]
    );
}

#[test]
fn missing_and_duplicate_rows_fail() {
    let mut batches = files("tools");
    let first = batches[0].entries.remove(0);
    assert!(!catalog_support::covers("tools", &batches));
    batches[0].entries.push(first.clone());
    batches[0].entries.push(first);
    assert!(!catalog_support::covers("tools", &batches));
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
fn sample_2_first_wave() {
    let f = files("tools");
    assert_eq!(find(&f, "base:relic_chest").kind, Kind::Block);
    assert_eq!(find(&f, "base:quest_book").phase, Phase::First);
    let turret = find(&f, "base:guard_turret_t1");
    assert_eq!(turret.phase, Phase::Later);
    assert_eq!(turret.class.as_deref(), Some("combat"));
    let sources = [
        "modular-tools",
        "accessory-slots",
        "accessory-trinkets",
        "offhand-slot",
        "backpacks",
        "quest-guidance",
        "recipe-lookup",
        "look-at-info",
        "map-waypoints",
        "inventory-sorting",
        "night-darkness",
    ];
    for e in f
        .iter()
        .flat_map(|f| &f.entries)
        .filter(|e| e.phase != Phase::Skip)
    {
        let intended = e.listed_as == "base:relic_chest"
            || (!e.file.contains("extra") && sources.iter().any(|s| e.origin.contains(s)));
        assert_eq!(e.phase == Phase::First, intended, "{}", e.listed_as);
    }
}

#[test]
fn sample_3_deferred_extensions() {
    let f = files("tools");
    for key in [
        "base:saw_bench",
        "base:shape_{cylinder_half,arch,octagon}",
        "base:micro_chisel",
        "base:micro_tile",
        "base:banner_{color8}",
        "base:bow",
        "base:arrow_{flint,bronze,steel}",
        "base:team_banner",
    ] {
        let e = find(&f, key);
        assert_eq!(e.phase, Phase::Skip);
        assert_eq!(e.skip_reason.as_deref(), Some("cd5"));
        assert!(e.name.contains("扩展") || e.name.contains("首版不做"));
    }
    assert_eq!(find(&f, "base:banner_{color8}").ids.len(), 8);
    assert_eq!(find(&f, "base:arrow_{flint,bronze,steel}").ids.len(), 3);
}

#[test]
fn sample_4_axes_and_secondary_shapes() {
    let f = files("tools");
    for (key, n) in [
        ("base:blade_{shape}_{mat}", 63),
        ("base:handle_{hmat}", 8),
        ("base:pattern_{part}", 9),
        ("base:mold_{part}", 9),
        ("base:blade_{shape2}_{mat}", 18),
    ] {
        assert_eq!(find(&f, key).ids.len(), n);
    }
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/design/tools/content-extra-gear.md"
    ))
    .unwrap();
    let line = source
        .lines()
        .find(|l| l.starts_with("| `shape2`"))
        .unwrap();
    let shapes = line.split('|').nth(2).unwrap().trim().replace('`', "");
    let patterns = shapes
        .split('、')
        .map(|n| format!("base:pattern_{n}"))
        .collect::<BTreeSet<_>>();
    assert_eq!(
        find(&f, "base:pattern_{shape2}")
            .ids
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>(),
        patterns
    );
    assert_eq!(
        f.iter()
            .flat_map(|b| &b.entries)
            .map(|e| e.ids.len())
            .sum::<usize>(),
        835
    );
}

#[test]
fn sample_5_builder_models() {
    let f = files("tools");
    let e = find(&f, "base:area_builder_{l1,l2,l3}");
    assert_eq!(e.phase, Phase::Later);
    assert_eq!(e.ids.len(), 3);
    assert_eq!(e.tier.as_deref(), Some("t3/t4/t5"));
    assert!(e.name.contains("{一/二/三}型"));
    assert!(e
        .role
        .contains("16 / 32 / 64 立方，每秒 20 / 80 / 320 块，每块耗 10 能量"));
}

#[test]
fn sample_6_workbench_and_shared_ids() {
    let mut f = files("tools");
    let bench = find(&f, "base:workbench");
    assert_eq!(bench.owner.as_deref(), Some("industry"));
    assert_eq!(bench.existing, ["base:workbench"]);
    assert_eq!(find(&f, "base:torch").existing, ["base:torch"]);
    for key in ["base:brick", "base:wrench", "base:indicator_lamp"] {
        assert_eq!(find(&f, key).owner, None);
    }
    f.iter_mut()
        .flat_map(|b| &mut b.entries)
        .find(|e| e.listed_as == "base:workbench")
        .unwrap()
        .owner = None;
    f.extend(files("industry"));
    let existing = catalog_support::existing_ids();
    assert!(check(&f, &|id| existing.contains(id))
        .iter()
        .any(|e| matches!(e,CatalogError::Duplicate{id,..} if id=="base:workbench")));
}

#[test]
fn sample_7_guard_relationships() {
    let f = files("tools");
    let affix = find(&f, "base:affix_{sturdy,swift,heavy,regen,guard,fireproof}");
    assert_eq!(affix.kind, Kind::Data);
    assert_eq!(affix.ids.len(), 6);
    let world = files("world");
    if world.is_empty() {
        eprintln!("世界类未合入，未检查守护目标是否登记");
    }
    for tag in ["frost_moss", "red_crystal", "resin_vine"] {
        let e = find(&f, &format!("base:guard_link_{tag}"));
        assert_eq!(e.kind, Kind::Data);
        let subject = format!("base:specialty_{tag}");
        assert!(e.role.contains(&subject));
        if !world.is_empty() {
            assert!(find(&world, &subject).owner.is_none());
        }
    }
}

#[test]
fn first_matching_category_wins() {
    let f = files("tools");
    let groups=[
  ("combat","mob-variants hostile-fauna elite-mobs neutral-anger base-turrets dual-wield-combat"),
  ("economy","coin-exchange reward-bags trophies quest-guidance guide-pages"),
  ("claims","claims-and-homes"),
  ("wear","backpacks inventory-sorting expedition-pack field-bedroll night-darkness floodlights"),
  ("gear","modular-tools tool-mastery tool-material-traits modular-armor powered-suit accessory- offhand-slot tool-extra-slots"),
 ];
    let mut counts = [0; 5];
    let mut assigned = [0; 5];
    for e in f.iter().flat_map(|f| &f.entries) {
        let mut expected = None;
        for (i, (class, list)) in groups.iter().enumerate() {
            if list.split_whitespace().any(|s| e.origin.contains(s)) {
                counts[i] += 1;
                if expected.is_none() {
                    expected = Some(*class);
                    assigned[i] += 1;
                }
            }
        }
        assert_eq!(e.class.as_deref(), expected, "{}", e.listed_as);
    }
    assert_eq!(counts, [58, 51, 24, 62, 85]);
    assert_eq!(assigned, [58, 51, 22, 57, 76]);
}

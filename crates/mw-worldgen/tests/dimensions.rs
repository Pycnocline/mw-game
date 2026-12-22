//! 维度表：旧档兼容、往返、拒绝非法记录。

use mw_worldgen::dimension::{
    derive_seed, read_table, write_table, DimensionDef, DimensionId, RECORD_DIMENSIONS,
};
use mw_worldgen::versioning::{write_pin, GeneratorPin, RECORD_GENERATOR_PRESET};
use std::collections::BTreeMap;

fn def(id: &str, version: u32, preset: &str, spawn: Option<[i64; 3]>) -> DimensionDef {
    DimensionDef {
        id: DimensionId::parse(id).unwrap(),
        pin: GeneratorPin::new(version, preset).unwrap(),
        spawn,
    }
}

#[test]
fn id_rules_and_slug() {
    let id = DimensionId::parse("base:overworld").unwrap();
    assert!(id.is_main());
    assert_eq!(id.file_slug(), "base-overworld");
    assert_eq!(DimensionId::main(), id);
    for bad in [
        "", "base", "base:", ":x", "a-b:c", "a:b.c", "A:b", "a:b:c", "a:b c",
    ] {
        assert!(DimensionId::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn old_save_reads_as_single_main_dimension() {
    let mut records = BTreeMap::new();
    let t = read_table(&records, Some([1, 2, 3])).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].pin, GeneratorPin::default());
    assert_eq!(t[0].spawn, Some([1, 2, 3]));
    write_pin(&mut records, &GeneratorPin::new(2, "frontier").unwrap());
    assert_eq!(
        read_table(&records, None).unwrap()[0].pin.preset,
        "frontier"
    );
}

#[test]
fn single_dimension_write_matches_legacy_records() {
    let mut legacy = BTreeMap::new();
    write_pin(&mut legacy, &GeneratorPin::default());
    legacy.insert("other".into(), "x".into());
    let mut new = BTreeMap::new();
    new.insert("other".into(), "x".into());
    let spawn = write_table(
        &mut new,
        &[def("base:overworld", 1, "standard", Some([0, 64, 0]))],
    );
    assert_eq!(spawn, Ok(Some([0, 64, 0])));
    assert_eq!(new, legacy);
}

#[test]
fn multi_dimension_round_trip_and_shrink() {
    let defs = vec![
        def("base:overworld", 1, "standard", Some([0, 64, 0])),
        def("pack:nether", 2, "frontier", Some([-5, 70, 9])),
        def("pack:deep", 1, "standard", None),
    ];
    let mut records = BTreeMap::new();
    write_table(&mut records, &defs).unwrap();
    assert_eq!(records[RECORD_DIMENSIONS], "pack:nether pack:deep");
    assert_eq!(records["dim.pack-nether.spawn"], "-5 70 9");
    assert_eq!(read_table(&records, Some([0, 64, 0])).unwrap(), defs);
    // 回到只有主维度：额外记录全部清掉。
    write_table(&mut records, &defs[..1]).unwrap();
    assert!(!records
        .keys()
        .any(|k| k.starts_with("dim.") || k == RECORD_DIMENSIONS));
}

#[test]
fn rejects_bad_tables() {
    let main = def("base:overworld", 1, "standard", None);
    let a = def("pack:a", 1, "standard", None);
    let mut r = BTreeMap::new();
    assert!(write_table(&mut r, &[]).is_err());
    assert!(write_table(&mut r, std::slice::from_ref(&a)).is_err());
    assert!(write_table(&mut r, &[main.clone(), a.clone(), a.clone()]).is_err());
    assert!(write_table(&mut r, &[main.clone(), main.clone()]).is_err());

    write_table(&mut r, &[main, a]).unwrap();
    let mut missing = r.clone();
    missing.remove("dim.pack-a.generator.version");
    assert!(read_table(&missing, None).is_err());
    let mut blank = r.clone();
    blank.insert(format!("dim.pack-a.{RECORD_GENERATOR_PRESET}"), " ".into());
    assert!(read_table(&blank, None).is_err());
    let mut dup = r.clone();
    dup.insert(RECORD_DIMENSIONS.into(), "pack:a pack:a".into());
    assert!(read_table(&dup, None).is_err());
    let mut with_main = r.clone();
    with_main.insert(RECORD_DIMENSIONS.into(), "base:overworld".into());
    assert!(read_table(&with_main, None).is_err());
    let mut spawn = r.clone();
    spawn.insert("dim.pack-a.spawn".into(), "1 2".into());
    assert!(read_table(&spawn, None).is_err());
}

const PINNED: i64 = -5_495_879_989_594_362_307;

#[test]
fn derived_seeds_are_stable_distinct_and_leave_the_main_dimension_alone() {
    let id = |t: &str| DimensionId::parse(t).unwrap();
    assert_eq!(derive_seed(937, &DimensionId::main()), 937);
    let a = derive_seed(937, &id("pack:a"));
    assert_eq!(a, derive_seed(937, &id("pack:a")), "同输入同种子");
    assert_ne!(a, derive_seed(937, &id("pack:b")));
    assert_ne!(a, derive_seed(938, &id("pack:a")));
    assert_ne!(a, 937);
    // 固定一个值，防止派生规则被无意改动而让旧存档的额外维度换了地形。
    assert_eq!(derive_seed(0, &id("pack:a")), PINNED);
}

//! 联机读盘对额外维度记录的校验：合法表原样带出，残缺或越界的记录拒绝发布。
use anyhow::Result;
use mw_network::save_read::{load_consistent_save, PublishOptions};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

#[allow(dead_code)]
mod support;
use support::{create_dimension_save, create_save, DEEP_RECORDS, POS};

fn load(dir: &std::path::Path) -> Result<mw_network::save_read::ConsistentSave> {
    load_consistent_save(
        dir,
        &BTreeSet::from([POS as ChunkPos]),
        &PublishOptions::default(),
    )
}

fn error_of(extra: &[(&str, &str)]) -> String {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("save");
    create_dimension_save(&dir, extra).unwrap();
    format!("{:#}", load(&dir).err().expect("应当拒绝"))
}

#[test]
fn main_only_save_reports_a_single_dimension() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    create_dimension_save(&dir, &[])?;
    let save = load(&dir)?;
    assert_eq!(save.dimensions.len(), 1);
    assert!(save.dimensions[0].id.is_main());
    // 旧式平铺目录同样只有主维度。
    let legacy = home.path().join("legacy");
    create_save(&legacy)?;
    assert_eq!(load(&legacy)?.dimensions.len(), 1);
    Ok(())
}

#[test]
fn declared_extra_dimension_is_validated_and_reported() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    create_dimension_save(&dir, &DEEP_RECORDS)?;
    let save = load(&dir)?;
    let ids: Vec<_> = save.dimensions.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, ["base:overworld", "expedition:deep"]);
    assert_eq!(save.dimensions[1].spawn, Some([0, 70, 0]));
    // 额外维度不改变主维度的发布内容。
    assert!(save.chunks.contains_key(&POS));
    Ok(())
}

#[test]
fn damaged_dimension_records_are_refused() {
    let mut missing = DEEP_RECORDS.to_vec();
    missing.retain(|(k, _)| !k.ends_with("generator.preset"));
    assert!(error_of(&missing).contains("generator.preset"));

    let mut future = DEEP_RECORDS.to_vec();
    future[1] = ("dim.expedition-deep.generator.version", "9");
    assert!(error_of(&future).contains("unsupported generator.version"));

    let mut orphan = DEEP_RECORDS.to_vec();
    orphan.push(("dim.expedition-gone.spawn", "1 2 3"));
    assert!(error_of(&orphan).contains("orphan dimension record"));

    let mut stray_field = DEEP_RECORDS.to_vec();
    stray_field.push(("dim.expedition-deep.surprise", "1"));
    assert!(error_of(&stray_field).contains("orphan dimension record"));

    assert!(error_of(&[("dimensions", "Expedition:Deep")]).contains("Expedition:Deep"));
    assert!(error_of(&[("dimensions", "base:overworld")]).contains("base:overworld"));
}

#[test]
fn flat_legacy_save_cannot_carry_extra_dimensions() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("legacy");
    let mut blocks = mw_world::Registry::new();
    blocks
        .register(mw_world::BlockDef::solid("base:stone", 1))
        .unwrap();
    let records = DEEP_RECORDS
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let meta = mw_save::WorldMeta {
        records,
        ..Default::default()
    };
    mw_save::DirStore::create_legacy(&dir, &blocks, meta)?;
    let err = format!("{:#}", load(&dir).err().expect("应当拒绝"));
    assert!(err.contains("generational"), "{err}");
    Ok(())
}

//! 旧版 `husbandry_pens` 域导入：读取一次，之后只写新域，坏档不静默吞掉。

#![cfg(feature = "husbandry")]

use mw_play::{husbandry_pack, HUSBANDRY_DOMAIN};
use mw_runtime::{MemoryStore, StateStore};

fn le(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn legacy_domain_is_imported_then_replaced() {
    let mut store = MemoryStore::default();
    store.write_state("husbandry_pens", &le(&[1, 0])).unwrap();
    let mut pack = husbandry_pack();
    pack.load(0, &mut store).unwrap();
    assert!(pack.save(&mut store).is_empty());
    assert!(store.read_state(HUSBANDRY_DOMAIN).unwrap().is_some());
    // 新域存在后旧域不再参与读取，即使目录存档尚未回收它。
    store.write_state("husbandry_pens", &le(&[9, 0])).unwrap();
    let mut again = husbandry_pack();
    again.load(0, &mut store).unwrap();
}

#[test]
fn unknown_legacy_version_stops_the_import() {
    let mut store = MemoryStore::default();
    store.write_state("husbandry_pens", &le(&[9, 0])).unwrap();
    assert!(husbandry_pack().load(0, &mut store).is_err());
}

//! 单机存档第一次交给服务端：没有区块清单时扫区域文件找出含工厂方块的区块。

use super::domain_tests::{plan, registry, POS};
use super::FactoryHost;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockRegistry, Chunk, ChunkPos, AIR};

#[test]
fn a_save_without_the_chunk_list_is_scanned_for_factory_blocks() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut machine = Chunk::filled(AIR);
    machine.set(POS.local(), reg.lookup("base:crusher").unwrap());
    store.begin_batch();
    // 两个不同区域里各有一个含机器的区块，另有一个只有空气的区块。
    store.put(ChunkPos::new(0, 0, 0), &machine);
    store.put(ChunkPos::new(9, 1, -3), &machine);
    store.put(ChunkPos::new(1, 0, 0), &Chunk::filled(AIR));
    store.flush().unwrap();
    drop(store);

    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .expect("factory");
    let mut found = host.take_resume();
    found.sort();
    assert_eq!(found, vec![ChunkPos::new(0, 0, 0), ChunkPos::new(9, 1, -3)]);
}

#[test]
fn an_empty_save_has_nothing_to_scan() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .expect("factory");
    assert!(host.take_resume().is_empty());
}

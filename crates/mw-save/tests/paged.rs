//! 分页域落在代文件存档上：页与目录同代提交，页损坏时整体退回上一代（#1239）。

mod background_common;
use background_common::temp;
use mw_coord::coord;
use mw_save::paged::{is_page_directory, read_paged, write_paged, PageLedger, MAX_PAGE_BYTES};
use mw_save::paged_entries::{read_entries, read_records, write_entries, write_records};
use mw_save::{encode_entries, DirStore, StateStore, WorldMeta};
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;

struct NoBlocks;
impl BlockRegistry for NoBlocks {
    fn len(&self) -> usize {
        0
    }
    fn def(&self, _: mw_world::BlockId) -> Option<&mw_world::BlockDef> {
        None
    }
    fn lookup(&self, _: &str) -> Option<mw_world::BlockId> {
        None
    }
}

fn open(dir: &Path) -> DirStore {
    if dir.join("world.txt").exists() {
        DirStore::open(dir, &NoBlocks).unwrap()
    } else {
        DirStore::create(dir, &NoBlocks, WorldMeta::default()).unwrap()
    }
}

fn save(store: &mut DirStore, ledger: &mut PageLedger, revs: &[(u64, u64)]) -> usize {
    let opened = store.begin_group();
    let mut encode = |key| vec![revs.iter().find(|p| p.0 == key).unwrap().1 as u8; 32];
    let written = write_paged(store, "items", b"root", revs, ledger, &mut encode).unwrap();
    store.end_group(opened, true).unwrap();
    written.encoded
}

fn load(store: &mut DirStore) -> Vec<(u64, u64, Vec<u8>)> {
    let directory = store.read_state("items").unwrap().unwrap();
    assert!(is_page_directory(&directory));
    read_paged(store, "items", &directory).unwrap().pages
}

#[test]
fn one_commit_per_save_and_damage_rolls_back_the_whole_generation() {
    let dir = temp("paged-gens");
    let mut store = open(&dir);
    let mut ledger = PageLedger::default();
    let start = store.generation().unwrap();
    assert_eq!(save(&mut store, &mut ledger, &[(0, 1), (1, 1)]), 2);
    assert_eq!(save(&mut store, &mut ledger, &[(0, 1), (1, 2)]), 1);
    assert_eq!(store.generation(), Some(start + 2));
    let file = store
        .domain_file_name("pg--items--0000000000000001")
        .unwrap();
    drop(store);
    std::fs::write(dir.join(file), b"torn").unwrap();
    let mut store = open(&dir);
    let revs: Vec<u64> = load(&mut store).iter().map(|p| p.1).collect();
    assert_eq!(revs, vec![1, 1]);
    // 旧记录对不上回退后的目录，该页重写。
    assert_eq!(save(&mut store, &mut ledger, &[(0, 1), (1, 2)]), 1);
    assert_eq!(load(&mut store)[1].2, vec![2; 32]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oversized_page_is_rejected_before_anything_changes() {
    let dir = temp("paged-limit");
    let mut store = open(&dir);
    let mut ledger = PageLedger::default();
    save(&mut store, &mut ledger, &[(0, 1)]);
    let generation = store.generation();
    let mut big = |key| vec![0; if key == 1 { MAX_PAGE_BYTES } else { 8 }];
    let pages = [(0, 2), (1, 2)];
    let opened = store.begin_group();
    let result = write_paged(&mut store, "items", b"", &pages, &mut ledger, &mut big);
    assert!(result.is_err());
    store.end_group(opened, false).unwrap();
    assert_eq!(store.generation(), generation);
    assert_eq!(load(&mut store).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn block_entries_rewrite_only_the_touched_region() {
    let dir = temp("paged-entries");
    let mut store = open(&dir);
    let mut ledger = PageLedger::default();
    let mut entries: Vec<(BlockPos, Vec<u8>)> = (0..200)
        .map(|i| (BlockPos::new(i * 40 - 4000, 0, 0), vec![1; 4]))
        .collect();
    let n = write_entries(&mut store, "machines", entries.clone(), &mut ledger).unwrap();
    assert_eq!(n, 200);
    entries[7].1 = vec![2; 4];
    assert_eq!(
        write_entries(&mut store, "machines", entries.clone(), &mut ledger).unwrap(),
        1
    );
    entries.remove(9);
    assert_eq!(
        write_entries(&mut store, "machines", entries.clone(), &mut ledger).unwrap(),
        0
    );
    drop(store);
    let mut store = open(&dir);
    let mut fresh = PageLedger::default();
    let bytes = read_entries(&mut store, "machines", &mut fresh)
        .unwrap()
        .unwrap();
    assert_eq!(bytes, encode_entries(&entries));
    assert_eq!(
        write_entries(&mut store, "machines", entries, &mut fresh).unwrap(),
        0
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 一条坐标开头的记录，末字节是内容。
fn record(x: i32, value: u8) -> (BlockPos, Vec<u8>) {
    let mut bytes = Vec::new();
    mw_coord::put3(&mut bytes, [coord(x), 0, 0]);
    bytes.push(value);
    (BlockPos::new(coord(x), 0, 0), bytes)
}

#[test]
fn record_lists_rewrite_only_the_changed_page_and_read_back_whole() {
    let dir = temp("paged-records");
    let mut store = open(&dir);
    let mut ledger = PageLedger::default();
    let mut list = vec![record(-40, 1), record(0, 2), record(40, 3)];
    let mut write = |store: &mut DirStore, list: &[(BlockPos, Vec<u8>)]| {
        write_records(store, "crates", 7, list, &mut ledger).unwrap()
    };
    assert_eq!(write(&mut store, &list), 3);
    assert_eq!(write(&mut store, &list), 0);
    list[1] = record(0, 9);
    assert_eq!(write(&mut store, &list), 1);
    drop(store);

    let mut store = open(&dir);
    let whole = read_records(&mut store, "crates", &mut Default::default());
    let whole = whole.unwrap().unwrap();
    assert_eq!(whole[..5], [7, 3, 0, 0, 0]);
    let records: usize = list.iter().map(|(_, bytes)| bytes.len()).sum();
    assert_eq!(whole.len(), 5 + records);
    for (_, bytes) in &list {
        assert!(whole.windows(bytes.len()).any(|w| w == bytes));
    }
    assert_eq!(write(&mut store, &[]), 0);
    let empty = read_records(&mut store, "crates", &mut Default::default());
    assert_eq!(empty.unwrap().unwrap(), [7, 0, 0, 0, 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

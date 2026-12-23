//! 世界最远处的区块和条目存盘重开后仍在原位；坐标宽度不同的旧存档明说读不了。
use mw_save::paged_entries::{read_entries, write_entries};
use mw_save::{decode_entries, ChunkStore, DirStore, SaveError, WorldMeta, FORMAT_VERSION};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Coord, LocalPos};
use mw_world::{Registry, HORIZONTAL_LIMIT};
use std::collections::BTreeSet;

fn places() -> Vec<BlockPos> {
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() - 15;
    let mut far = vec![0, edge, 1 << 30];
    far.extend(Coord::try_from((1i64 << 31) + 5).ok());
    let both = far.into_iter().flat_map(|v| [(v, -v), (-v, v), (v, 70)]);
    let set: BTreeSet<_> = both.map(|(x, z)| BlockPos::new(x, 70, z)).collect();
    set.into_iter().collect()
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

#[test]
fn far_chunks_and_machines_reopen_in_place() {
    let dir = std::env::temp_dir().join(format!("mw-save-far-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let reg = registry();
    let mut store = DirStore::create(&dir, &reg, WorldMeta::default()).unwrap();
    let mut machines = Vec::new();
    for (i, p) in places().into_iter().enumerate() {
        let mut chunk = Chunk::default();
        chunk.set(LocalPos::from_index(i), BlockId(1));
        store.put(p.chunk(), &chunk);
        machines.push((p, vec![i as u8]));
    }
    write_entries(
        &mut store,
        "machines",
        machines.clone(),
        &mut Default::default(),
    )
    .unwrap();
    store.flush().unwrap();
    drop(store);

    let mut store = DirStore::open(&dir, &reg).unwrap();
    for (p, tag) in &machines {
        let chunk = store.get(p.chunk()).unwrap().expect("区块还在");
        let at = LocalPos::from_index(usize::from(tag[0]));
        assert_eq!(chunk.get(at), BlockId(1), "{p:?}");
    }
    assert!(store.get(ChunkPos::new(1, 1, 1)).unwrap().is_none());
    let bytes = read_entries(&mut store, "machines", &mut Default::default());
    let mut back = decode_entries(&bytes.unwrap().unwrap()).unwrap();
    back.sort();
    assert_eq!(back, machines);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_with_the_other_coordinate_width_is_refused_by_version() {
    let other = if mw_coord::WIDE { 1 } else { 4 };
    assert_ne!(FORMAT_VERSION, other);
    let text = WorldMeta::default().to_text();
    let head = format!("mw-world-save {FORMAT_VERSION}");
    let text = text.replace(&head, &format!("mw-world-save {other}"));
    assert!(matches!(WorldMeta::from_text(&text), Err(SaveError::Version(v)) if v == other));
}

//! `TerrainSystem` 增量快照、单次修订发布与放置溢出防护测试。

use super::*;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};

fn sample_names() -> NameTable {
    NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:wood".into(),
    ])
}

fn sample_chunks() -> BTreeMap<ChunkPos, Chunk> {
    let mut map = BTreeMap::new();
    for x in 0..4 {
        let mut c = Chunk::default();
        if x == 2 {
            c.set(LocalPos::new(1, 1, 1), BlockId(2));
        }
        map.insert(ChunkPos::new(x, 0, 0), c);
    }
    map
}

#[test]
fn single_place_bumps_terrain_revision_once_even_after_ticks() {
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(sample_names(), sample_chunks()));
    let mut world = set.build(WorldConfig::default()).unwrap();
    assert_eq!(world.revision(TERRAIN_ID), Some(0));

    let receipt = world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"place 3 4 5 base:stone".to_vec(),
        })
        .unwrap();
    assert_eq!(receipt.revision, 1);
    assert_eq!(world.revision(TERRAIN_ID), Some(1));

    for _ in 0..5 {
        world.step().unwrap();
    }
    assert_eq!(world.revision(TERRAIN_ID), Some(1));
}

#[test]
fn refresh_snapshot_matches_full_snapshot_byte_for_byte() {
    let mut sys = TerrainSystem {
        names: sample_names(),
        chunks: sample_chunks(),
        placements: 0,
        snapshot_dirty: BTreeSet::new(),
    };
    let mut incremental = sys.snapshot();
    assert_eq!(incremental, sys.snapshot());

    sys.place(0, 0, 0, "base:stone").unwrap();
    sys.place(17, 2, 3, "base:wood").unwrap();
    sys.place(17, 2, 4, "base:stone").unwrap();
    sys.refresh_snapshot(&mut incremental);

    let full = sys.snapshot();
    assert_eq!(incremental, full);
    assert!(sys.snapshot_dirty.is_empty());

    // 同一份存档编码应与从刷新快照恢复前完全一致。
    let via_restore = sys.restore(sys.version(), &sys.save()).unwrap();
    assert_eq!(via_restore.snapshot(), incremental);
}

#[test]
fn placement_overflow_does_not_mutate_chunk() {
    let pos = ChunkPos::new(0, 0, 0);
    let mut sys = TerrainSystem {
        names: sample_names(),
        chunks: sample_chunks(),
        placements: u64::MAX,
        snapshot_dirty: BTreeSet::new(),
    };
    let err = sys.place(1, 2, 3, "base:stone").unwrap_err();
    assert!(err.contains("溢出"), "{err}");
    assert_eq!(sys.placements, u64::MAX);
    assert_eq!(sys.chunks[&pos].get(LocalPos::new(1, 2, 3)), BlockId(0));
    assert!(sys.snapshot_dirty.is_empty());
}

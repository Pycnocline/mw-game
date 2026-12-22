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
        fresh: Vec::new(),
    };
    let mut incremental = sys.snapshot();
    assert_eq!(incremental, sys.snapshot());

    sys.place(0, 0, 0, "base:stone").unwrap();
    sys.place(17, 2, 3, "base:wood").unwrap();
    sys.place(17, 2, 4, "base:stone").unwrap();
    sys.refresh_snapshot(&mut incremental);

    let full = sys.snapshot();
    // 流水只在增量快照里，不属于地形状态。
    assert_eq!(incremental.log.end(), 3);
    incremental.log = Default::default();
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
        fresh: Vec::new(),
    };
    let err = sys.place(1, 2, 3, "base:stone").unwrap_err();
    assert!(err.contains("溢出"), "{err}");
    assert_eq!(sys.placements, u64::MAX);
    assert_eq!(sys.chunks[&pos].get(LocalPos::new(1, 2, 3)), BlockId(0));
    assert!(sys.snapshot_dirty.is_empty());
}

fn submit(
    world: &mut mw_runtime::World,
    op: u64,
    payload: &str,
) -> Result<mw_runtime::Receipt, String> {
    let expected_revision = world.revision(TERRAIN_ID).unwrap();
    world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op,
            expected_revision,
            payload: payload.as_bytes().to_vec(),
        })
        .map_err(|e| format!("{e:?}"))
}

#[test]
fn multi_line_place_is_all_or_nothing_and_one_revision() {
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(sample_names(), sample_chunks()));
    let mut world = set.build(WorldConfig::default()).unwrap();
    let ok = submit(
        &mut world,
        1,
        "place 1 1 1 base:stone\nplace 1 2 1 base:wood",
    )
    .unwrap();
    assert_eq!(ok.revision, 1);
    let (_, snap) = world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    assert_eq!(snap.placements, 2);
    let at = |y| snap.chunks[&ChunkPos::new(0, 0, 0)].get(LocalPos::new(1, y, 1));
    assert_eq!((at(1), at(2)), (BlockId(1), BlockId(2)));
    // 第二行指向未加载的区块：整条拒绝，第一行也不生效。
    assert!(submit(
        &mut world,
        2,
        "place 2 2 2 base:wood\nplace 999 0 0 base:wood"
    )
    .is_err());
    assert!(submit(
        &mut world,
        3,
        "place 2 2 2 base:wood\nplace 3 3 3 base:nope"
    )
    .is_err());
    assert!(submit(&mut world, 4, "place 2 2 2 base:wood\n").is_err());
    let (rev, snap) = world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    assert_eq!((rev, snap.placements), (1, 2));
    assert_eq!(
        snap.chunks[&ChunkPos::new(0, 0, 0)].get(LocalPos::new(2, 2, 2)),
        BlockId(0)
    );
}

/// 成批写入与逐行文本得到同样的地形，且只有宿主能用、整批要么全成要么全不成。
#[test]
fn bulk_writes_match_text_and_are_host_only() {
    use super::bulk::{encode, group, HOST_WRITER};
    let mut text = TerrainSystem {
        names: sample_names(),
        chunks: sample_chunks(),
        placements: 0,
        snapshot_dirty: BTreeSet::new(),
        fresh: Vec::new(),
    };
    let mut bulk = TerrainSystem {
        names: sample_names(),
        chunks: sample_chunks(),
        placements: 0,
        snapshot_dirty: BTreeSet::new(),
        fresh: Vec::new(),
    };
    let sets = [
        ([1, 2, 3], BlockId(1)),
        ([33, 1, 1], BlockId(0)),
        ([1, 2, 3], BlockId(2)),
        ([17, 15, 0], BlockId(1)),
    ];
    let lines: Vec<String> = sets
        .iter()
        .map(|(p, b)| {
            let name = &text.names.names()[b.0 as usize];
            format!("place {} {} {} {name}", p[0], p[1], p[2])
        })
        .collect();
    text.command(0, lines.join("\n").as_bytes()).unwrap();
    let payload = encode(&group(&sets));
    assert!(bulk.command_as(7, 0, &payload).is_err(), "玩家不能成批写入");
    assert!(bulk.command_as(0, 0, &payload).is_err());
    bulk.command_as(HOST_WRITER, 0, &payload).unwrap();
    assert_eq!(bulk.snapshot(), text.snapshot());
    assert_eq!(bulk.snapshot_dirty, text.snapshot_dirty);
    // 流水也逐条记下（成批写入按区块排，同一格的先后不变），电路才看得到。
    let by_cell = |sys: &TerrainSystem| {
        let mut log = sys.fresh.clone();
        log.sort_by_key(|e| match e {
            TerrainEvent::Edited { at, .. } => (at.x, at.y, at.z),
            other => panic!("{other:?}"),
        });
        log
    };
    assert_eq!(by_cell(&bulk), by_cell(&text));
    assert_eq!(bulk.fresh.len(), sets.len());

    let before = bulk.snapshot();
    for bad in [([999, 0, 0], BlockId(1)), ([1, 1, 1], BlockId(3))] {
        let payload = encode(&group(&[([0, 0, 0], BlockId(2)), bad]));
        assert!(bulk.command_as(HOST_WRITER, 0, &payload).is_err());
    }
    let mut long = payload.clone();
    long.push(0);
    assert!(bulk.command_as(HOST_WRITER, 0, &long).is_err());
    assert!(bulk
        .command_as(HOST_WRITER, 0, &payload[..payload.len() - 1])
        .is_err());
    assert_eq!(bulk.snapshot(), before);
}

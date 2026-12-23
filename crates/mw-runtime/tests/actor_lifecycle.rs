//! 被动生物底座台账测试：增删、确定性游走、区块停放/唤醒、名称重映射存读档与增量序列。

use mw_coord::coord;
use mw_runtime::{
    ActorBook, ActorDelta, ActorPose, ActorSpec, ChunkPos, Handle, NameRemap, NameTable, Reader,
    RegistryBuilder, Residency, Writer, ACTOR_KIND,
};
use std::collections::BTreeMap;

fn spec(residency: Residency, speed_mm_s: i32) -> ActorSpec {
    ActorSpec {
        half_width_mm: 350,
        height_mm: 900,
        speed_mm_s,
        residency,
    }
}

fn pose(x: i32, y: i32, z: i32) -> ActorPose {
    ActorPose {
        pos_mm: [coord(x), coord(y), coord(z)],
        vel_mm_s: [0, 0, 0],
        yaw_mdeg: 0,
    }
}

fn registry_with(ids: &[&str]) -> mw_runtime::Registry {
    let mut builder = RegistryBuilder::default();
    builder.kind(ACTOR_KIND);
    builder
        .ids(ACTOR_KIND, ids.iter().map(|s| (*s).to_owned()))
        .unwrap();
    builder.freeze().unwrap()
}

#[test]
fn spawn_query_and_remove() {
    let mut book = ActorBook::new();
    assert!(book.is_empty());
    assert_eq!(book.parked_len(), 0);

    let a = book.spawn(
        Handle(0),
        spec(Residency::Persistent, 800),
        pose(-1, 0, 15_999),
        0,
    );
    let b = book.spawn(
        Handle(0),
        spec(Residency::Ephemeral, 500),
        pose(16_000, 0, 0),
        0,
    );
    assert_eq!(book.len(), 2);
    assert_eq!(book.get(a).unwrap().id, a);
    assert_eq!(
        book.in_chunk(ChunkPos { x: -1, y: 0, z: 0 })
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        vec![a]
    );
    assert_eq!(
        book.in_chunk(ChunkPos { x: 1, y: 0, z: 0 })
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        vec![b]
    );

    let removed = book.remove(a).unwrap();
    assert_eq!(removed.id, a);
    assert!(book.get(a).is_none());
    assert!(book.remove(a).is_none());
    assert!(book.in_chunk(ChunkPos { x: -1, y: 0, z: 0 }).is_empty());
    assert_eq!(book.len(), 1);
}

#[test]
fn passive_step_is_deterministic_across_segmentation() {
    let sheep = Handle(0);
    let mut specs = BTreeMap::new();
    specs.insert(sheep, spec(Residency::Persistent, 1_333));

    let mut single = ActorBook::new();
    let id1 = single.spawn(sheep, specs[&sheep], pose(15_500, 0, -500), 0);
    let mut segmented = single.clone();

    let single_deltas = single.step_passive(0, 6_000, 42, &specs);
    let mut seg_deltas = Vec::new();
    for i in 0..60u64 {
        seg_deltas.extend(segmented.step_passive(i * 100, 100, 42, &specs));
    }

    assert_eq!(single, segmented);
    assert_eq!(single_deltas.len(), 1);
    assert!(!seg_deltas.is_empty());
    assert_eq!(
        single_deltas[0],
        ActorDelta::Moved {
            id: id1,
            pose: single.get(id1).unwrap().pose,
        }
    );
    assert_eq!(seg_deltas.last().copied(), Some(single_deltas[0]));
    let chunk = single.get(id1).unwrap().pose.chunk();
    assert_eq!(single.in_chunk(chunk).len(), 1);
}

#[test]
fn unload_parks_persistent_and_culls_ephemeral() {
    let mut book = ActorBook::new();
    let chunk = ChunkPos { x: 0, y: 0, z: 0 };
    let keep = book.spawn(
        Handle(0),
        spec(Residency::Persistent, 600),
        pose(1_000, 0, 1_000),
        10,
    );
    let temp = book.spawn(
        Handle(1),
        spec(Residency::Ephemeral, 600),
        pose(2_000, 0, 2_000),
        10,
    );

    let unload_deltas = book.unload_chunk(chunk);
    assert_eq!(
        unload_deltas,
        vec![
            ActorDelta::Removed { id: keep },
            ActorDelta::Removed { id: temp },
        ]
    );
    assert!(book.is_empty());
    assert_eq!(book.parked_len(), 1);
    assert!(book.get(keep).is_none());
    assert!(book.get(temp).is_none());
    assert!(book.unload_chunk(chunk).is_empty());

    let load_deltas = book.load_chunk(chunk);
    assert_eq!(load_deltas.len(), 1);
    match load_deltas[0] {
        ActorDelta::Spawned(rec) => {
            assert_eq!(rec.id, keep);
            assert_eq!(rec.residency, Residency::Persistent);
        }
        other => panic!("expected Spawned, got {other:?}"),
    }
    assert_eq!(book.len(), 1);
    assert_eq!(book.parked_len(), 0);
    assert!(book.get(keep).is_some());
    assert!(book.load_chunk(chunk).is_empty());
}

#[test]
fn encode_decode_remaps_kinds_and_rejects_missing() {
    let mut book = ActorBook::new();
    let mut specs = BTreeMap::new();
    specs.insert(Handle(0), spec(Residency::Persistent, 1_333));
    let active_id = book.spawn(Handle(0), specs[&Handle(0)], pose(8_000, 0, 8_000), 0);
    let parked_id = book.spawn(Handle(0), specs[&Handle(0)], pose(24_000, 0, 8_000), 0);
    book.step_passive(0, 250, 7, &specs);
    book.unload_chunk(ChunkPos { x: 1, y: 0, z: 0 });
    assert_eq!(book.parked_len(), 1);

    let mut w = Writer::new();
    book.encode(&mut w);
    let bytes = w.finish();

    let mut persisted = BTreeMap::new();
    persisted.insert(
        ACTOR_KIND.to_owned(),
        NameTable::from_names(vec!["base:sheep".into()]).unwrap(),
    );

    // 新版本在 base:sheep 前插入 base:cow，旧槽位 0 应重映射到 Handle(1)。
    let extended = registry_with(&["base:cow", "base:sheep"]);
    assert_eq!(extended.handle(ACTOR_KIND, "base:sheep"), Some(Handle(1)));
    let remap = NameRemap::build(&persisted, &extended);
    let mut r = Reader::new(&bytes);
    let mut restored = ActorBook::decode_mapped(&mut r, Some(&remap)).unwrap();
    assert_eq!(restored.get(active_id).unwrap().kind, Handle(1));
    assert_eq!(restored.parked_len(), 1);
    let woke = restored.load_chunk(ChunkPos { x: 1, y: 0, z: 0 });
    assert_eq!(woke.len(), 1);
    assert_eq!(restored.get(parked_id).unwrap().kind, Handle(1));

    // 原样解码（不传映射）与源台账完全相等。
    let mut r_raw = Reader::new(&bytes);
    assert_eq!(ActorBook::decode_mapped(&mut r_raw, None).unwrap(), book);

    // 缺少旧种类时必须报错，不能静默回退到槽位 0。
    let dropped = registry_with(&["base:cow"]);
    let missing_remap = NameRemap::build(&persisted, &dropped);
    let mut r_err = Reader::new(&bytes);
    assert!(ActorBook::decode_mapped(&mut r_err, Some(&missing_remap)).is_err());
}

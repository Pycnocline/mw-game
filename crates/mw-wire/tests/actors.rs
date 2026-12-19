use mw_wire::*;
use mw_world::NameTable;

#[test]
fn actor_frame_tags_roundtrip() {
    let table = ActorKindTable {
        base_len: 0,
        names: vec!["base:alpha".into(), "base:wanderer".into()],
    };
    let table_frame =
        try_seal(WIRE_VERSION, Kind::ActorTable, &encode_actor_table(&table)).unwrap();
    assert_eq!(table_frame[4], 6, "Kind::ActorTable wire tag must be 6");
    let (v, kind, payload) = open(&table_frame).unwrap();
    assert_eq!((v, kind), (WIRE_VERSION, Kind::ActorTable));
    assert_eq!(decode_actor_table(payload).unwrap(), table);

    let batch = ActorDeltaBatch {
        base_rev: 0,
        new_rev: 1,
        deltas: vec![
            WireActorDelta::Spawned {
                id: 7,
                kind_slot: 1,
                pos_mm: [-1234, 5678, -9],
                vel_mm_s: [500, 0, -500],
                yaw_mdeg: 225_000,
            },
            WireActorDelta::Moved {
                id: 7,
                pos_mm: [i32::MIN, 0, i32::MAX],
                vel_mm_s: [-1, 0, 1],
                yaw_mdeg: -45_000,
            },
            WireActorDelta::Removed { id: 7 },
        ],
    };
    let delta_frame =
        try_seal(WIRE_VERSION, Kind::ActorDelta, &encode_actor_deltas(&batch)).unwrap();
    assert_eq!(delta_frame[4], 7, "Kind::ActorDelta wire tag must be 7");
    let (v, kind, payload) = open(&delta_frame).unwrap();
    assert_eq!((v, kind), (WIRE_VERSION, Kind::ActorDelta));
    assert_eq!(decode_actor_deltas(payload, 2).unwrap(), batch);
    assert_eq!(decode_actor_deltas(payload, 1), Err(WireError::BadPalette));

    // Tag 8 is reserved for environment sync (#979) and must stay rejected here.
    let mut bad_tag = table_frame.clone();
    bad_tag[4] = 8;
    let body_len = bad_tag.len() - 4;
    let sum = crc32(&bad_tag[..body_len]).to_le_bytes();
    bad_tag[body_len..].copy_from_slice(&sum);
    assert_eq!(open(&bad_tag), Err(WireError::BadKind(8)));
}

#[test]
fn replicator_remaps_kinds_and_rejects_unknown_or_unmapped() {
    let local = NameTable::from_names(vec!["base:wanderer".into(), "base:zebra".into()]);
    let mut rep = ActorReplicator::new(&local);
    // Remote ordering places base:alpha at 0, base:wanderer at 1, base:unknown at 2.
    rep.apply_table(&ActorKindTable {
        base_len: 0,
        names: vec!["base:alpha".into(), "base:wanderer".into()],
    })
    .unwrap();
    assert_eq!(
        rep.apply_table(&ActorKindTable {
            base_len: 0,
            names: vec!["base:unknown".into()],
        }),
        Err(ActorSyncError::Wire(WireError::TableGap {
            have: 2,
            base: 0,
        }))
    );
    assert_eq!(
        rep.apply_table(&ActorKindTable {
            base_len: 2,
            names: vec!["base:wanderer".into()],
        }),
        Err(ActorSyncError::Wire(WireError::BadPalette))
    );
    rep.apply_table(&ActorKindTable {
        base_len: 2,
        names: vec!["base:unknown".into()],
    })
    .unwrap();

    // Unmapped remote kind must never fall back to local handle 0.
    let unmapped = ActorDeltaBatch {
        base_rev: 0,
        new_rev: 1,
        deltas: vec![WireActorDelta::Spawned {
            id: 1,
            kind_slot: 2,
            pos_mm: [0, 0, 0],
            vel_mm_s: [0, 0, 0],
            yaw_mdeg: 0,
        }],
    };
    assert_eq!(
        rep.apply_batch(&unmapped),
        Err(ActorSyncError::UnmappedKind("base:unknown".into()))
    );
    assert_eq!(rep.revision(), 0);
    assert!(rep.is_empty());

    // Out-of-bounds kind slot is rejected.
    assert_eq!(
        rep.apply_delta(&WireActorDelta::Spawned {
            id: 1,
            kind_slot: 9,
            pos_mm: [0, 0, 0],
            vel_mm_s: [0, 0, 0],
            yaw_mdeg: 0,
        }),
        Err(ActorSyncError::UnknownKindSlot(9))
    );

    // Valid remote slot 1 ("base:wanderer") maps to local handle 0.
    rep.apply_batch(&ActorDeltaBatch {
        base_rev: 0,
        new_rev: 1,
        deltas: vec![WireActorDelta::Spawned {
            id: 42,
            kind_slot: 1,
            pos_mm: [1_000, 64_000, -2_000],
            vel_mm_s: [250, 0, 0],
            yaw_mdeg: 90_000,
        }],
    })
    .unwrap();
    let actor = rep.get(42).unwrap();
    assert_eq!(actor.kind_name, "base:wanderer");
    assert_eq!(actor.kind_handle, 0);
    assert_eq!(rep.revision(), 1);

    // Atomic rollback: failing second delta leaves state and revision untouched.
    let bad_batch = ActorDeltaBatch {
        base_rev: 1,
        new_rev: 2,
        deltas: vec![
            WireActorDelta::Moved {
                id: 42,
                pos_mm: [9_000, 64_000, -2_000],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 0,
            },
            WireActorDelta::Removed { id: 999 },
        ],
    };
    assert_eq!(
        rep.apply_batch(&bad_batch),
        Err(ActorSyncError::UnknownActor(999))
    );
    assert_eq!(rep.revision(), 1);
    assert_eq!(rep.get(42).unwrap().pos_mm, [1_000, 64_000, -2_000]);

    // Apply valid move + remove batch.
    rep.apply_batch(&ActorDeltaBatch {
        base_rev: 1,
        new_rev: 2,
        deltas: vec![WireActorDelta::Moved {
            id: 42,
            pos_mm: [2_000, 64_000, -2_000],
            vel_mm_s: [0, 0, 0],
            yaw_mdeg: 180_000,
        }],
    })
    .unwrap();
    assert_eq!(rep.get(42).unwrap().yaw_mdeg, 180_000);
    assert_eq!(
        rep.apply_batch(&ActorDeltaBatch {
            base_rev: 1,
            new_rev: 3,
            deltas: vec![],
        }),
        Err(ActorSyncError::RevisionGap { have: 2, base: 1 })
    );
    rep.apply_batch(&ActorDeltaBatch {
        base_rev: 2,
        new_rev: 3,
        deltas: vec![WireActorDelta::Removed { id: 42 }],
    })
    .unwrap();
    assert!(rep.is_empty());
}

#[test]
fn decode_rejects_bad_rev_empty_name_and_trailing_bytes() {
    let bad_rev = ActorDeltaBatch {
        base_rev: 5,
        new_rev: 5,
        deltas: vec![],
    };
    assert_eq!(
        decode_actor_deltas(&encode_actor_deltas(&bad_rev), 1),
        Err(WireError::BadRun)
    );
    let mut trailing = encode_actor_table(&ActorKindTable {
        base_len: 0,
        names: vec!["base:wanderer".into()],
    });
    trailing.push(0);
    assert_eq!(decode_actor_table(&trailing), Err(WireError::BadRun));
    let empty_name = encode_actor_table(&ActorKindTable {
        base_len: 0,
        names: vec![String::new()],
    });
    assert_eq!(decode_actor_table(&empty_name), Err(WireError::BadPalette));
}

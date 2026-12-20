use mw_wire::*;
use mw_world::NameTable;

#[test]
fn undo_log_rolls_back_same_id_multi_mutation_and_mid_batch_failure() {
    let local = NameTable::from_names(vec!["base:wanderer".into(), "base:zebra".into()]);
    let mut rep = ActorReplicator::new(&local);
    rep.apply_table(&ActorKindTable {
        base_len: 0,
        names: vec!["base:wanderer".into(), "base:zebra".into()],
    })
    .unwrap();
    // 先放一个已有实体，验证移除→重生成→移动→失败的完整倒序回滚。
    rep.apply_batch(&ActorDeltaBatch {
        base_rev: 0,
        new_rev: 1,
        deltas: vec![WireActorDelta::Spawned {
            id: 10,
            kind_slot: 0,
            pos_mm: [100, 200, 300],
            vel_mm_s: [1, 2, 3],
            yaw_mdeg: 45_000,
        }],
    })
    .unwrap();
    let before_10 = rep.get(10).unwrap().clone();
    let state_before = rep.clone();

    // 同批内：生成 7 → 移动 7 → 删除 7，再对 10 做删除→重新生成→移动，最后触发 DuplicateActor 失败。
    let err = rep.apply_batch(&ActorDeltaBatch {
        base_rev: 1,
        new_rev: 2,
        deltas: vec![
            WireActorDelta::Spawned {
                id: 7,
                kind_slot: 1,
                pos_mm: [10, 20, 30],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 0,
            },
            WireActorDelta::Moved {
                id: 7,
                pos_mm: [40, 50, 60],
                vel_mm_s: [9, 8, 7],
                yaw_mdeg: 180_000,
            },
            WireActorDelta::Removed { id: 7 },
            WireActorDelta::Removed { id: 10 },
            WireActorDelta::Spawned {
                id: 10,
                kind_slot: 1,
                pos_mm: [999, 999, 999],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 90_000,
            },
            WireActorDelta::Moved {
                id: 10,
                pos_mm: [888, 777, 666],
                vel_mm_s: [5, 5, 5],
                yaw_mdeg: -90_000,
            },
            WireActorDelta::Spawned {
                id: 10,
                kind_slot: 0,
                pos_mm: [0, 0, 0],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 0,
            },
        ],
    });
    assert_eq!(err, Err(ActorSyncError::DuplicateActor(10)));
    assert_eq!(rep, state_before);
    assert_eq!(rep.revision(), 1);
    assert_eq!(rep.len(), 1);
    assert_eq!(rep.get(7), None);
    assert_eq!(rep.get(10), Some(&before_10));

    // 成功路径：同批同 ID 生成→移动→删除应干净提交且不留残留实体。
    rep.apply_batch(&ActorDeltaBatch {
        base_rev: 1,
        new_rev: 2,
        deltas: vec![
            WireActorDelta::Spawned {
                id: 7,
                kind_slot: 1,
                pos_mm: [1, 2, 3],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 0,
            },
            WireActorDelta::Moved {
                id: 7,
                pos_mm: [4, 5, 6],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 90_000,
            },
            WireActorDelta::Removed { id: 7 },
        ],
    })
    .unwrap();
    assert_eq!(rep.revision(), 2);
    assert_eq!(rep.get(7), None);
    assert_eq!(rep.get(10), Some(&before_10));
}

#[test]
fn undo_log_rolls_back_table_and_multiple_batches_cross_frame() {
    let local = NameTable::from_names(vec!["base:alpha".into(), "base:beta".into()]);
    let mut rep = ActorReplicator::new(&local);
    let state_before = rep.clone();
    let mut log = ActorUndoLog::default();
    rep.apply_table_logged(
        &ActorKindTable {
            base_len: 0,
            names: vec!["base:alpha".into()],
        },
        &mut log,
    )
    .unwrap();
    rep.apply_batch_logged(
        &ActorDeltaBatch {
            base_rev: 0,
            new_rev: 1,
            deltas: vec![WireActorDelta::Spawned {
                id: 1,
                kind_slot: 0,
                pos_mm: [1, 2, 3],
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 0,
            }],
        },
        &mut log,
    )
    .unwrap();
    rep.apply_table_logged(
        &ActorKindTable {
            base_len: 1,
            names: vec!["base:beta".into()],
        },
        &mut log,
    )
    .unwrap();
    rep.rollback(&mut log);
    assert_eq!(rep, state_before);
    assert!(log.is_empty());
    assert_eq!(rep.remote_table_len(), 0);
    assert_eq!(rep.revision(), 0);
    assert!(rep.is_empty());
    // 回滚后应可重新追加同名条目而不报重复。
    rep.apply_table(&ActorKindTable {
        base_len: 0,
        names: vec!["base:alpha".into(), "base:beta".into()],
    })
    .unwrap();
    assert_eq!(rep.remote_table_len(), 2);
}

#[test]
fn remote_name_does_not_require_a_local_mapping_and_follows_rollback() {
    let mut rep = ActorReplicator::default();
    let mut log = ActorUndoLog::default();
    rep.apply_table_logged(
        &ActorKindTable {
            base_len: 0,
            names: vec!["base:alpha".into()],
        },
        &mut log,
    )
    .unwrap();
    assert_eq!(rep.remote_name(0), Some("base:alpha"));
    assert!(rep.resolve_slot(0).is_err());
    assert_eq!(rep.remote_name(1), None);
    rep.rollback(&mut log);
    assert_eq!(rep.remote_name(0), None);
}

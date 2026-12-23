//! 逐点中断预写，确保已发布的分片保持可用。校验通过后仍须验证业务字段。

use super::*;
use crate::Mode;
use mw_items::PlayerInv;
use mw_save::generation::{FaultIo, Tear};

fn player(id: u64, revision: u64) -> PlayerState {
    PlayerState {
        player: PlayerId(id),
        revision,
        position: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: Mode::Survival,
        survival: PlayerInv::new(),
        creative: PlayerInv::new(),
        health: 10,
        air_ms: 30,
        diet: vec![],
        dimension: crate::MAIN_DIMENSION.into(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
    }
}

#[test]
fn every_interrupted_shard_write_preserves_the_last_checkpoint() {
    let mut base = FaultIo::new();
    let items = ItemRegistry::default();
    let published = Index::default()
        .prepare(&mut base, &items, 2, &[player(1, 10)])
        .unwrap()
        .unwrap();
    let prepare = |io: &mut FaultIo| {
        Index::decode(&published, 2)
            .unwrap()
            .prepare(io, &items, 3, &[player(1, 11), player(2, 4)])
    };
    let mut completed = base.restart(Tear::Half);
    let next = prepare(&mut completed).unwrap().unwrap();
    assert_eq!(
        completed.log(),
        &[
            "write_file",
            "fsync_file",
            "rename",
            "write_file",
            "fsync_file",
            "rename",
            "fsync_dir"
        ]
    );
    for step in 0..=completed.ops() {
        let mut io = base.restart(Tear::Half);
        io.crash_at(step);
        assert_eq!(prepare(&mut io).is_ok(), step == completed.ops());
        for tear in [Tear::Empty, Tear::Half] {
            let mut restored = io.restart(tear);
            let prior = Index::decode(&published, 2).unwrap();
            assert_eq!(
                prior
                    .get(PlayerId(1))
                    .unwrap()
                    .load(&restored, &items, PlayerId(1))
                    .unwrap(),
                player(1, 10)
            );
            assert!(prior.get(PlayerId(2)).is_none());
            // 即使目录已同步而世界清单尚未发布，复用同一代号也能完成重试。
            assert_eq!(prepare(&mut restored).unwrap().unwrap(), next);
            let result = Index::decode(&next, 3).unwrap();
            let restarted = restored.restart(tear);
            for state in [player(1, 11), player(2, 4)] {
                let entry = result.get(state.player).unwrap();
                assert_eq!(entry.load(&restarted, &items, state.player).unwrap(), state);
            }
        }
    }
}

#[test]
fn bad_index_never_decodes_to_an_empty_roster() {
    let mut io = FaultIo::new();
    let items = ItemRegistry::default();
    let bytes = Index::default()
        .prepare(&mut io, &items, 2, &[player(3, 1)])
        .unwrap()
        .unwrap();
    for n in 0..bytes.len() {
        assert!(Index::decode(&bytes[..n], 2).is_err());
    }
    assert!(Index::decode(&bytes, 1).is_err());
    let mut duplicate = bytes.clone();
    duplicate[12..16].copy_from_slice(&2_u32.to_le_bytes());
    duplicate.extend_from_slice(&bytes[16..]);
    assert!(Index::decode(&duplicate, 2).is_err());
    let mut future = bytes.clone();
    future[8] = 2;
    assert!(Index::decode(&future, 2).is_err());
    let mut oversized = bytes.clone();
    oversized[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Index::decode(&oversized, 2).is_err());
    let mut trailing = bytes;
    trailing.push(1);
    assert!(Index::decode(&trailing, 2).is_err());
}

#[test]
fn reject_swaps_wrong_generation_and_invalid_player_encodings() {
    let reg = ItemRegistry::default();
    let mut bytes = codec::encode(&reg, 3, &player(7, 99)).unwrap();
    for n in 0..bytes.len() {
        assert!(codec::decode(&reg, 3, &bytes[..n]).is_err());
    }
    assert!(codec::decode(&reg, 2, &bytes).is_err());
    let mut io = FaultIo::new();
    // 即使索引中的校验和与文件相符，也必须核对玩家号和私有修订。
    let entry = Entry {
        generation: 3,
        revision: 99,
        sum: digest(&bytes).0,
        len: bytes.len() as u32,
    };
    io.write_file(&entry.name(PlayerId(8)), &bytes).unwrap();
    assert!(entry.load(&io, &reg, PlayerId(8)).is_err());
    let wrong = Entry {
        revision: 100,
        ..entry
    };
    io.write_file(&wrong.name(PlayerId(7)), &bytes).unwrap();
    assert!(wrong.load(&io, &reg, PlayerId(7)).is_err());
    bytes.push(1);
    assert!(codec::decode(&reg, 3, &bytes).is_err());
    bytes.pop();
    bytes[8] = 9;
    assert!(codec::decode(&reg, 3, &bytes).is_err());
}

#[test]
fn dimension_round_trips_and_invalid_names_are_rejected() {
    let items = ItemRegistry::default();
    let mut state = player(3, 1);
    state.dimension = "expedition:deep".into();
    let bytes = crate::codec::encode(&items, 7, &state).unwrap();
    assert_eq!(crate::codec::decode(&items, 7, &bytes).unwrap(), state);
    for bad in ["", "a\nb", &"x".repeat(129)] {
        state.dimension = bad.into();
        assert!(crate::codec::encode(&items, 7, &state).is_err(), "{bad:?}");
    }
}

#[test]
fn remembered_positions_round_trip_and_bad_tables_are_rejected() {
    let items = ItemRegistry::default();
    let mut state = player(3, 1);
    state.at = vec![
        ("base:overworld".into(), [1.5, 64.0, -2.5]),
        ("expedition:deep".into(), [0.5, 10.0, 0.5]),
    ];
    let bytes = crate::codec::encode(&items, 7, &state).unwrap();
    assert_eq!(crate::codec::decode(&items, 7, &bytes).unwrap(), state);
    // 键必须升序且不重复，坐标必须有限，名称不得为空。
    for bad in [
        vec![("b:x".to_owned(), [0.0; 3]), ("a:x".to_owned(), [0.0; 3])],
        vec![("a:x".to_owned(), [0.0; 3]), ("a:x".to_owned(), [0.0; 3])],
        vec![("a:x".to_owned(), [f64::NAN, 0.0, 0.0])],
        vec![(String::new(), [0.0; 3])],
    ] {
        state.at = bad;
        assert!(crate::codec::encode(&items, 7, &state).is_err());
    }
}

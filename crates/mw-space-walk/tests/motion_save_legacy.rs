//! #2487 大环旧档迁移、安全脱困保护与损坏/跨维度严格拒读测试。
use glam::Vec3;
use mw_motion::{Drive, Quat, Seat};
use mw_player::{Carried, Look};
use mw_space_walk::{
    decode_ring, decode_ring_state, encode_ring, encode_ring_state, legacy_ring_recovery,
    ConstraintKind, LegacyRecoveryReason, Ring, RingDecodeError, RingSaveState, SavedRingPlayer,
    SurfaceConstraint, RING_NOTE_VERSION,
};

fn ramping_ring() -> Ring {
    Ring {
        seat: Seat {
            at: [0.5, 200.0, -10.0],
            turn: Quat::about([0.0, 1.0, 0.0], 0.3),
        },
        drive: Ring::drive_between_periods(0, 20.0, 8.0, 4000),
    }
}

#[test]
fn legacy_note_migrates_idempotently_and_triggers_safe_recovery() {
    let legacy_outer = b"seat 0 200 0 0 0 0 1\ndrive 0 1 0 0.05 0.05 0\nplayer 10 0 50 1.2 -0.3\nforge 1 2 3 whole\n";
    let first = decode_ring_state(legacy_outer).unwrap();
    assert!(first.migrated_from_legacy);
    assert_eq!(first.version, RING_NOTE_VERSION);
    assert!(
        first.extensions.is_empty(),
        "forge 行不得重复写入 extensions"
    );
    assert!(first.unrecovered_fields.contains(&"player.vel".into()));
    let p = first.player.as_ref().unwrap();
    assert_eq!(p.carried.vel, Vec3::ZERO);
    let rec = legacy_ring_recovery(&first.ring, &p.carried, 0).expect("外甲板应触发脱困保护");
    assert_eq!(rec.reason, LegacyRecoveryReason::OuterDeck);
    assert_eq!(rec.tether.kind, ConstraintKind::Tether);
    assert!(rec.tether.powered);

    let v2_once = encode_ring_state(&first);
    let second = decode_ring_state(&v2_once).unwrap();
    assert!(!second.migrated_from_legacy);
    assert!(second.unrecovered_fields.is_empty());
    assert_eq!(encode_ring_state(&second), v2_once);

    let slow_ring = Ring {
        seat: Seat {
            at: [0.0, 200.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 0.0),
    };
    let inner_player = Carried {
        pos: glam::DVec3::new(10.0, 0.0, 10.5),
        previous: glam::DVec3::new(10.0, 0.0, 10.5),
        vel: Vec3::ZERO,
        look: Look::default(),
    };
    let slow_rec = legacy_ring_recovery(&slow_ring, &inner_player, 0).unwrap();
    assert_eq!(slow_rec.reason, LegacyRecoveryReason::LowSpin);
    assert!(legacy_ring_recovery(&ramping_ring(), &inner_player, 0).is_none());
}

#[test]
fn strict_rejection_of_unknown_version_corrupt_numbers_and_wrong_dimension() {
    let valid = encode_ring_state(&RingSaveState {
        version: RING_NOTE_VERSION,
        ring: ramping_ring(),
        time_ms: Some(500),
        dim: Some("base:main".into()),
        player: Some(SavedRingPlayer {
            carried: Carried {
                pos: glam::DVec3::new(1.0, 0.0, 10.0),
                previous: glam::DVec3::new(0.9, 0.0, 10.0),
                vel: Vec3::new(2.0, 0.0, 0.0),
                look: Look::default(),
            },
            on_ground: true,
            crouching: false,
            frame: "ring".into(),
            material: Some("base:ice".into()),
            constraint: Some(SurfaceConstraint::mag_boots(20.0, 0.5)),
            external_gravity: [0.0; 3],
            substep_accum: 0.001,
        }),
        extensions: Vec::new(),
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    });
    let text = String::from_utf8(valid.clone()).unwrap();
    assert_eq!(
        decode_ring_state(text.replace("version 2", "version 99").as_bytes()).unwrap_err(),
        RingDecodeError::UnknownVersion(99)
    );
    assert_eq!(
        decode_ring_state(text.replace("player_vel 2 0 0\n", "").as_bytes()).unwrap_err(),
        RingDecodeError::MissingField("player_vel")
    );
    assert!(matches!(
        decode_ring_state(text.replace("substep 0.001", "substep nan").as_bytes()),
        Err(RingDecodeError::NonFinite("substep"))
    ));
    assert!(matches!(
        decode_ring_state(text.replace("mag_boots 1 20", "mag_boots 1 -5").as_bytes()),
        Err(RingDecodeError::InvalidConstraint)
    ));
    assert_eq!(
        decode_ring_state(&[0xff, 0xfe]).unwrap_err(),
        RingDecodeError::InvalidUtf8
    );
    let parsed = decode_ring_state(&valid).unwrap();
    assert!(matches!(
        parsed.check_dim("pack:other"),
        Err(RingDecodeError::DimensionMismatch { .. })
    ));
    let (_, who) = decode_ring(&encode_ring(
        &ramping_ring(),
        Some(&parsed.player.unwrap().carried),
    ))
    .unwrap();
    assert_eq!(who.unwrap().vel, Vec3::new(2.0, 0.0, 0.0));
}

//! 版本化移动元数据扩展段的往返编码、共享约定样例与拒收边界。
use mw_wire::{
    open, seal, Aboard, FrameStamp, Kind, MotionMode, MotionState, MoveMeta, PlayerMove,
    PlayerPose, Presence, MAX_REL_SPEED, MOTION_EXT_TAG, MOTION_META_FORMAT, WIRE_VERSION,
};

fn shared_meta() -> MoveMeta {
    MoveMeta {
        stamp: FrameStamp::new("base:overworld", Some(7), 1250, 3),
        motion: MotionState {
            mode: MotionMode::Active,
            rel_vel: [1.5, -0.25, 0.75],
            constraint_active: true,
        },
    }
}

#[test]
fn shared_stamp_and_motion_round_trip() {
    let meta = shared_meta();
    let mv = PlayerMove {
        lease: 9,
        sequence: 3,
        pose: Some(PlayerPose {
            feet: [10.0, 2.0, -4.0],
            aboard: Some(Aboard {
                space: 7,
                feet: [1.5, 1.0, 2.5],
                yaw: 1.0,
                pitch: 0.0,
            }),
            ..Default::default()
        }),
    };
    let sealed = mv.seal_with_meta(&meta).unwrap();
    let (decoded_mv, decoded_meta) = PlayerMove::open_with_meta(&sealed).unwrap();
    assert_eq!(decoded_mv, mv);
    assert_eq!(decoded_meta, Some(meta.clone()));
    assert!(
        PlayerMove::open(&sealed).is_err(),
        "严格旧解码器仍拒绝尾随扩展字节"
    );

    let snap = Presence {
        lease: 9,
        sequence: 3,
        turn: 0,
        pose: mv.pose.unwrap(),
        players: Vec::new(),
        held: None,
    };
    let snap_frame = snap.seal_with_meta(&meta).unwrap();
    let (decoded_snap, snap_meta) = Presence::open_with_meta(&snap_frame).unwrap();
    assert_eq!(decoded_snap, snap);
    assert_eq!(snap_meta, Some(meta));
    // 未带扩展段的旧帧仍可被 open_with_meta 正常读取为 None。
    let legacy = snap.seal().unwrap();
    assert_eq!(Presence::open_with_meta(&legacy).unwrap(), (snap, None));
}

#[test]
fn all_motion_modes_and_overworld_space_round_trip() {
    for mode in [
        MotionMode::Passive,
        MotionMode::Active,
        MotionMode::Seated,
        MotionMode::FreeFloat,
    ] {
        let meta = MoveMeta {
            stamp: FrameStamp::new("expedition:deep", None, 42_000, 12),
            motion: MotionState {
                mode,
                rel_vel: [0.0, 0.0, 0.0],
                constraint_active: mode == MotionMode::Seated,
            },
        };
        let frame = PlayerMove::default().seal_with_meta(&meta).unwrap();
        let (_, back) = PlayerMove::open_with_meta(&frame).unwrap();
        assert_eq!(back, Some(meta));
    }
}

#[test]
fn rejects_invalid_format_dim_speed_and_trailing_bytes() {
    let mv = PlayerMove {
        lease: 2,
        sequence: 1,
        pose: Some(PlayerPose::default()),
    };
    let mut bad_format = shared_meta();
    bad_format.stamp.format = MOTION_META_FORMAT + 1;
    assert!(mv.seal_with_meta(&bad_format).is_err());

    for bad_dim in ["", " base:overworld", "base:bad\n", &"a".repeat(65)] {
        let mut meta = shared_meta();
        meta.stamp.dim = bad_dim.to_owned();
        assert!(mv.seal_with_meta(&meta).is_err(), "{bad_dim:?}");
    }

    for bad_speed in [f32::NAN, f32::INFINITY, MAX_REL_SPEED + 1.0] {
        let mut meta = shared_meta();
        meta.motion.rel_vel[0] = bad_speed;
        assert!(mv.seal_with_meta(&meta).is_err(), "{bad_speed}");
    }

    let valid = mv.seal_with_meta(&shared_meta()).unwrap();
    let body = open(&valid).unwrap().2.to_vec();
    let mut with_trailing = body.clone();
    with_trailing.push(0);
    assert!(
        PlayerMove::open_with_meta(&seal(WIRE_VERSION, Kind::PlayerMove, &with_trailing)).is_err()
    );
    let mut truncated = body.clone();
    truncated.pop();
    assert!(PlayerMove::open_with_meta(&seal(WIRE_VERSION, Kind::PlayerMove, &truncated)).is_err());
    let mut bad_tag = mv.seal().unwrap();
    let mut legacy_body = open(&bad_tag).unwrap().2.to_vec();
    legacy_body.push(0x00);
    bad_tag = seal(WIRE_VERSION, Kind::PlayerMove, &legacy_body);
    assert!(PlayerMove::open_with_meta(&bad_tag).is_err());
    let ext_pos = body.iter().position(|&b| b == MOTION_EXT_TAG).unwrap();
    let mut bad_mode = body;
    bad_mode[body_mode_offset(ext_pos)] = 0xFF;
    assert!(PlayerMove::open_with_meta(&seal(WIRE_VERSION, Kind::PlayerMove, &bad_mode)).is_err());
}

fn body_mode_offset(ext_pos: usize) -> usize {
    // ext_tag(1) + format(1) + dim_len(1) + "base:overworld"(14) + space_tag(1) + space(1) + time_ms(2) + version(1)
    ext_pos + 1 + 1 + 1 + "base:overworld".len() + 1 + 1 + 2 + 1
}

#[test]
fn player_path_meta_round_trips_and_legacy_open_rejects_extension() {
    let path = mw_wire::PlayerPath {
        lease: 9,
        turn: 2,
        unsettled: false,
        steps: vec![mw_wire::PathStep {
            sequence: 3,
            age_ms: 15,
            pose: PlayerPose::default(),
        }],
    };
    let meta = shared_meta();
    let plain = path.seal().unwrap();
    let (decoded_plain, no_meta) = mw_wire::PlayerPath::open_with_meta(&plain).unwrap();
    assert_eq!(decoded_plain, path);
    assert_eq!(no_meta, None);

    let ext = path.seal_with_meta(&meta).unwrap();
    let (decoded_ext, got_meta) = mw_wire::PlayerPath::open_with_meta(&ext).unwrap();
    assert_eq!(decoded_ext, path);
    assert_eq!(got_meta, Some(meta));
    assert!(mw_wire::PlayerPath::open(&ext).is_err());
}

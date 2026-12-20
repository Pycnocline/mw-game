//! 玩家位姿帧的固定字节样例和拒收条件。
use mw_wire::{open, seal, Kind, PlayerMove, PlayerPose, Presence, VisiblePlayer, WIRE_VERSION};

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn fixed_frames_and_invalid_moves() {
    let acquire = bytes("4d5701000b030000006a9f2555");
    assert_eq!(PlayerMove::default().seal().unwrap(), acquire);
    assert_eq!(PlayerMove::open(&acquire).unwrap(), PlayerMove::default());
    let mut mv = PlayerMove {
        lease: 2,
        sequence: 1,
        pose: Some(PlayerPose::default()),
    };
    let frame = mv.seal().unwrap();
    assert_eq!(PlayerMove::open(&frame).unwrap(), mv);
    let mut body = open(&frame).unwrap().2.to_vec();
    for bad in [f32::NAN, f32::INFINITY, f32::MAX] {
        mv.pose.as_mut().unwrap().feet[0] = bad;
        assert!(mv.seal().is_err());
        body[3..7].copy_from_slice(&bad.to_le_bytes());
        assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &body)).is_err());
    }
    let snapshot = bytes("4d5701000c2e02010000000000000000000000000000000000000000010701410000000000000000000000000000000000000000a8fb4051");
    let expected = Presence {
        lease: 2,
        sequence: 1,
        pose: PlayerPose::default(),
        players: vec![VisiblePlayer {
            id: 7,
            name: "A".into(),
            pose: PlayerPose::default(),
        }],
    };
    assert_eq!(expected.seal().unwrap(), snapshot);
    assert_eq!(Presence::open(&snapshot).unwrap(), expected);
    assert!(Presence::open(&frame).is_err());
    let body = open(&snapshot).unwrap().2;
    let mut duplicate = body.to_vec();
    duplicate[22] = 2;
    duplicate.extend(&body[23..]);
    let mut control = body.to_vec();
    control[25] = b'\n';
    let mut trailing = body.to_vec();
    trailing.push(0);
    for bad in [duplicate, control, trailing] {
        assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &bad)).is_err());
    }
}

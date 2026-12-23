//! 玩家位姿帧的固定字节样例和拒收条件。
use mw_wire::{
    open, seal, Aboard, Kind, PlayerMove, PlayerPose, Presence, VisiblePlayer, WIRE_VERSION,
};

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
    let snapshot = bytes("4d5701000c3202010000000000000000000000000000000000000000000001070141000000000000000000000000000000000000000000004fc6ba8c");
    let expected = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: vec![VisiblePlayer {
            id: 7,
            name: "A".into(),
            pose: PlayerPose::default(),
        }],
        held: None,
    };
    assert_eq!(expected.seal().unwrap(), snapshot);
    assert_eq!(Presence::open(&snapshot).unwrap(), expected);
    assert!(Presence::open(&frame).is_err());
    let body = open(&snapshot).unwrap().2;
    let mut duplicate = body.to_vec();
    duplicate[24] = 2;
    duplicate.pop();
    duplicate.extend(&body[25..]);
    let mut control = body.to_vec();
    control[27] = b'\n';
    let mut trailing = body.to_vec();
    trailing.push(0);
    for bad in [duplicate, control, trailing] {
        assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &bad)).is_err());
    }
}

#[test]
fn riders_carry_the_deck_and_their_place_on_it() {
    let aboard = Aboard {
        space: 300,
        feet: [479.5, 1., 12.25],
        yaw: 1.5,
        pitch: -0.5,
    };
    let mut mv = PlayerMove {
        lease: 2,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [70., 40., -3.],
            aboard: Some(aboard),
            ..Default::default()
        }),
    };
    let frame = mv.seal().unwrap();
    assert_eq!(PlayerMove::open(&frame).unwrap(), mv);
    let body = open(&frame).unwrap().2.to_vec();
    // 三个字节的头之后是二十字节的主世界位姿，再是有没有结构的标记和编号。
    assert_eq!(body[23..26], [1, 0xac, 0x02]);
    let mut tag = body.clone();
    tag[23] = 2;
    let mut far = body.clone();
    far[26..30].copy_from_slice(&f32::NAN.to_le_bytes());
    let cut = body[..body.len() - 1].to_vec();
    for bad in [tag, far, cut] {
        assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &bad)).is_err());
    }
    // 标记字节：低位是结构，方向在其上两位；上行 3、下行 5（都带结构），6 起无效。
    for (lift, byte) in [(mw_wire::LiftDir::Up, 3), (mw_wire::LiftDir::Down, 5)] {
        mv.pose.as_mut().unwrap().lift = Some(lift);
        let frame = mv.seal().unwrap();
        assert_eq!(open(&frame).unwrap().2[23], byte);
        assert_eq!(PlayerMove::open(&frame).unwrap(), mv);
    }
    let mut bad = body.clone();
    bad[23] = 7;
    assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &bad)).is_err());
    // 位 3 表示潜行；单独使用为 0x08，带结构与升降台时叠加，高位非零仍拒收。
    mv.pose.as_mut().unwrap().lift = None;
    mv.pose.as_mut().unwrap().crouching = true;
    let crouched = mv.seal().unwrap();
    assert_eq!(open(&crouched).unwrap().2[23], 0x09);
    assert_eq!(PlayerMove::open(&crouched).unwrap(), mv);
    mv.pose.as_mut().unwrap().lift = Some(mw_wire::LiftDir::Up);
    let both = mv.seal().unwrap();
    assert_eq!(open(&both).unwrap().2[23], 0x0b);
    assert_eq!(PlayerMove::open(&both).unwrap(), mv);
    for invalid_tag in [0x0f, 0x10] {
        let mut bad = body.clone();
        bad[23] = invalid_tag;
        assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &bad)).is_err());
    }
    mv.pose.as_mut().unwrap().aboard.as_mut().unwrap().pitch = 2.;
    assert!(mv.seal().is_err());
}

#[test]
fn a_full_view_of_riders_fits_one_reply() {
    let far = Aboard {
        space: u32::MAX,
        ..Default::default()
    };
    let pose = PlayerPose {
        aboard: Some(far),
        ..Default::default()
    };
    let players = (1..=mw_wire::MAX_VISIBLE_PLAYERS as u64)
        .map(|n| VisiblePlayer {
            id: u64::MAX - 1000 + n,
            name: "n".repeat(64),
            pose,
        })
        .collect();
    let full = Presence {
        lease: u64::MAX,
        sequence: u64::MAX,
        turn: 0,
        pose,
        players,
        held: None,
    };
    let frame = full.seal().unwrap();
    assert!(frame.len() <= 32 << 10, "{}", frame.len());
    assert_eq!(Presence::open(&frame).unwrap(), full);
    let longest = PlayerMove {
        lease: u64::MAX,
        sequence: u64::MAX,
        pose: Some(pose),
    };
    assert!(longest.seal().unwrap().len() < 97);
}

#[test]
fn held_items_ride_along_only_when_told() {
    let mut reply = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: Vec::new(),
        held: None,
    };
    let quiet = reply.seal().unwrap();
    reply.held = Some(vec![(7, "tool_pickaxe".into()), (9, "stone".into())]);
    let told = reply.seal().unwrap();
    assert_eq!(Presence::open(&told).unwrap(), reply);
    assert!(told.len() < quiet.len() + 32);
    reply.held = Some(vec![(9, "stone".into()), (7, "stone".into())]);
    assert!(reply.seal().is_err(), "号要升序");
}

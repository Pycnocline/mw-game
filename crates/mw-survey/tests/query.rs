use mw_survey::*;

#[test]
fn look_is_pure_and_permission_first() {
    let held = Held {
        kind: "镐".into(),
        hardness: 2,
    };
    let mut ore = Look {
        name: "原矿".into(),
        need: Some(Need {
            kind: "镐".into(),
            hardness: 3,
        }),
        status: None,
        progress_ms: None,
        eta_ms: None,
        viewer_may_see_detail: true,
    };
    assert_eq!(
        look_lines(&ore, &held, false),
        ["原矿", "需要硬度 3，当前工具无法挖下"]
    );
    ore.need.as_mut().unwrap().hardness = 2;
    assert_eq!(look_lines(&ore, &held, false), ["原矿", "挖掘：镐，硬度 2"]);
    let mut press = Look {
        name: "压机".into(),
        need: None,
        status: Some(Status::Paused("过压隔离".into())),
        progress_ms: Some(4000),
        eta_ms: None,
        viewer_may_see_detail: true,
    };
    for _ in 0..100 {
        assert_eq!(look_lines(&press, &held, false), ["压机", "暂停：过压隔离"]);
        assert_eq!(
            look_lines(&press, &held, true),
            ["压机", "暂停：过压隔离", "进度 4000 毫秒", "交期未知"]
        );
    }
    press.status = Some(Status::Running);
    press.eta_ms = Some(7000);
    assert_eq!(
        look_lines(&press, &held, true),
        ["压机", "运行中", "进度 4000 毫秒", "预计完成 7000 毫秒"]
    );
    press.viewer_may_see_detail = false;
    assert_eq!(look_lines(&press, &held, true), ["压机"]);
}

#[test]
fn nearby_containers_exclude_private_and_distant() {
    let mine = Candidate {
        pos: [15, 0, 0],
        count: 12,
        allowed: true,
        network: false,
        pickup_ok: false,
    };
    let far = Candidate {
        pos: [17, 0, 0],
        ..mine
    };
    let locked = Candidate {
        pos: [2, 0, 0],
        allowed: false,
        ..mine
    };
    let found = find_item([0; 3], &[far, mine, locked]);
    assert_eq!(found.total, 12);
    assert_eq!(found.nearest, Some(mine.pos));
    assert_eq!(found.highlight, [mine.pos]);
    assert_eq!(found.expires_in_ms, 5000);
    assert_eq!(find_item([0; 3], &[far, locked]), find_item([0; 3], &[]));
    let edge = Candidate {
        pos: [16, -16, 16],
        ..mine
    };
    let opposite = Candidate {
        pos: [-15, 0, 0],
        ..mine
    };
    let forward = find_item([0; 3], &[mine, edge, opposite]);
    assert_eq!(forward.total, 36);
    assert_eq!(forward.nearest, Some(opposite.pos));
    assert_eq!(forward, find_item([0; 3], &[opposite, edge, mine]));
}

#[test]
fn network_totals_pickup_and_revocation() {
    let query = Candidate {
        pos: [1, 0, 0],
        count: 200,
        allowed: true,
        network: true,
        pickup_ok: false,
    };
    let private = Candidate {
        pos: [2, 0, 0],
        count: 80,
        allowed: false,
        pickup_ok: true,
        ..query
    };
    let pickup = Candidate {
        pos: [45, 0, 0],
        count: 0,
        pickup_ok: true,
        ..query
    };
    let other = Candidate {
        pos: [i64::MAX; 3],
        ..pickup
    };
    let mut now = [query, private, pickup, other];
    let found = find_item([0; 3], &now);
    assert_eq!(found.total, 200);
    assert_eq!(found.nearest, Some(pickup.pos));
    assert_eq!(found.highlight, [pickup.pos, other.pos]);
    now[0].allowed = false;
    assert_eq!(find_item([0; 3], &now), find_item([0; 3], &[]));
    let near = Candidate {
        pos: [i64::MIN + 1; 3],
        ..pickup
    };
    assert_eq!(
        find_item([i64::MIN; 3], &[query, other, near]).nearest,
        Some(near.pos)
    );
}

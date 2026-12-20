//! Give/Take 守恒、过期修订、编码往返与提交确定性。

mod common;
use common::*;
use mw_mod_player::*;
use mw_runtime::{Domain, Place, Reason, Reject, ResKey, Scope, ScopeKey};

fn key(k: &str) -> ResKey {
    ResKey::plain(k)
}

#[test]
fn give_take_conserve_and_match_inventory() {
    let mut st = state_with(&[1]);
    let give = Op::Give {
        key: key("log"),
        count: 100,
    };
    let c = run(&mut st, &intent(1, give)).unwrap();
    assert_eq!(c.ledger.check_conservation(&[Reason::Spawn]), Ok(()));
    assert!(c.ledger.0.contains(&(key("log"), Place::Inventory(1), 100)));
    assert_eq!(total(&st, 1, "log"), 100);

    let take = Op::Take {
        key: key("log"),
        count: 30,
    };
    let c = run(&mut st, &intent(1, take)).unwrap();
    assert_eq!(c.ledger.check_conservation(&[Reason::Consume]), Ok(()));
    assert_eq!(total(&st, 1, "log"), 70);
    // 守恒：背包增减合计等于账中背包行。
    let inv_sum: i64 = c
        .ledger
        .0
        .iter()
        .filter(|r| matches!(r.1, Place::Inventory(1)))
        .map(|r| r.2)
        .sum();
    assert_eq!(inv_sum, -30);
}

#[test]
fn give_is_all_or_nothing_and_take_checks_stock() {
    let mut st = state_with(&[1]);
    let full = Op::Give {
        key: key("stone"),
        count: 64 * 36,
    };
    run(&mut st, &intent(1, full)).unwrap();
    let before = st.core(1).unwrap().clone();
    let more = Op::Give {
        key: key("log"),
        count: 1,
    };
    assert!(matches!(
        run(&mut st, &intent(1, more)),
        Err(Reject::NoSpace { short: 1, .. })
    ));
    let over = Op::Take {
        key: key("stone"),
        count: 64 * 36 + 1,
    };
    assert_eq!(run(&mut st, &intent(1, over)).unwrap_err(), Reject::Missing);
    let zero = Op::Give {
        key: key("stone"),
        count: 0,
    };
    assert!(matches!(
        run(&mut st, &intent(1, zero)),
        Err(Reject::Invalid(_))
    ));
    let unknown = Op::Give {
        key: key("nope"),
        count: 1,
    };
    assert_eq!(
        run(&mut st, &intent(1, unknown)).unwrap_err(),
        Reject::Missing
    );
    assert_eq!(st.core(1).unwrap(), &before);
    assert_eq!(st.rev(1), 2);
}

#[test]
fn items_with_data_are_distinct_keys() {
    let mut st = state_with(&[1]);
    let tagged = ResKey::new("log", vec![("tag".into(), vec![9])]);
    run(
        &mut st,
        &intent(
            1,
            Op::Give {
                key: key("log"),
                count: 3,
            },
        ),
    )
    .unwrap();
    run(
        &mut st,
        &intent(
            1,
            Op::Give {
                key: tagged.clone(),
                count: 2,
            },
        ),
    )
    .unwrap();
    assert_eq!(
        run(
            &mut st,
            &intent(
                1,
                Op::Take {
                    key: tagged.clone(),
                    count: 3
                }
            )
        )
        .unwrap_err(),
        Reject::Missing
    );
    run(
        &mut st,
        &intent(
            1,
            Op::Take {
                key: tagged,
                count: 2,
            },
        ),
    )
    .unwrap();
    assert_eq!(total(&st, 1, "log"), 3);
}

#[test]
fn wear_ledger_balances_until_the_tool_breaks() {
    let mut st = state_with(&[1]);
    let give = Op::Give {
        key: key("pick"),
        count: 1,
    };
    run(&mut st, &intent(1, give)).unwrap();
    let wear = Op::WearHeld { amount: 1 };
    for _ in 0..2 {
        let c = run(&mut st, &intent(1, wear.clone())).unwrap();
        assert_eq!(c.ledger.check_conservation(&[Reason::ToolWear]), Ok(()));
        assert_eq!(total(&st, 1, "pick"), 1);
    }
    let c = run(&mut st, &intent(1, wear.clone())).unwrap();
    assert_eq!(c.ledger.check_conservation(&[Reason::ToolWear]), Ok(()));
    assert_eq!(total(&st, 1, "pick"), 0);
    assert_eq!(run(&mut st, &intent(1, wear)).unwrap_err(), Reject::Missing);
    let plain = Op::Give {
        key: key("log"),
        count: 1,
    };
    run(&mut st, &intent(1, plain)).unwrap();
    assert!(matches!(
        run(&mut st, &intent(1, Op::WearHeld { amount: 1 })),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn stale_expectations_are_rejected_and_pins_track_revision() {
    let mut st = state_with(&[1, 2]);
    let give = Op::Give {
        key: key("log"),
        count: 1,
    };
    let c = run(&mut st, &intent(1, give.clone())).unwrap();
    let scope = Scope {
        domain: PLAYER_ID,
        key: ScopeKey::Player(1),
    };
    assert_eq!(c.writes[0].scope, scope);
    assert_eq!((c.writes[0].rev, st.rev(1), st.rev(2)), (1, 2, 1));
    let mut stale = intent(1, give.clone());
    stale.expect_rev = Some(1);
    let view: &dyn PlayerRead = &st;
    assert_eq!(
        PlayerDomain::check(view, &stale).unwrap_err(),
        Reject::Stale {
            scope,
            expected: 1,
            actual: 2
        }
    );
    let mut fresh = intent(1, give);
    fresh.expect_rev = Some(2);
    assert!(PlayerDomain::check(view, &fresh).is_ok());
    assert!(matches!(
        PlayerDomain::check(view, &intent(9, Op::SwitchMode(Mode::Creative))),
        Err(Reject::Missing)
    ));
}

#[test]
fn mode_respawn_and_pose_updates() {
    let mut st = state_with(&[1]);
    run(&mut st, &intent(1, Op::SwitchMode(Mode::Creative))).unwrap();
    let rp = Op::BindRespawn {
        pos: [4.0, 70.0, 4.0],
        bed: Some([4, 69, 4]),
    };
    run(&mut st, &intent(1, rp)).unwrap();
    let p = Pose {
        pos: [9.0, 65.0, 9.0],
        yaw: 1.0,
        pitch: 0.5,
    };
    run(&mut st, &intent(1, Op::SetPose(p))).unwrap();
    let c = st.core(1).unwrap();
    assert_eq!((c.mode, c.pose), (Mode::Creative, p));
    assert_eq!(
        c.respawn,
        Some(Respawn {
            pos: [4.0, 70.0, 4.0],
            bed: Some([4, 69, 4])
        })
    );
    let bad = Pose {
        pos: [f64::NAN, 0.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    };
    assert!(run(&mut st, &intent(1, Op::SetPose(bad))).is_err());
    let steep = Pose { pitch: 3.0, ..p };
    assert!(run(&mut st, &intent(1, Op::SetPose(steep))).is_err());
}

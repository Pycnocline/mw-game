//! 工厂域：按空位截断、修订核对、记账方向、同组叠加与差量编码。

use mw_mod_factory::{FactoryDomain, FactoryOp, FactoryRead, FactoryStage, Intent, Kind};
use mw_runtime::action::{Domain, Place, Reject, Stage};

struct Fake {
    rev: u64,
    room: u32,
}

impl FactoryRead for Fake {
    fn rev(&self) -> u64 {
        self.rev
    }
    fn room(&self, _: Kind, pos: [i32; 3], item: &str) -> Option<u32> {
        (pos == [1, 2, 3] && item == "copper_ore").then_some(self.room)
    }
}

fn intent(kind: Kind, n: u32, expect_rev: Option<u64>) -> Intent {
    Intent {
        expect_rev,
        op: FactoryOp {
            kind,
            pos: [1, 2, 3],
            item: "copper_ore".into(),
            n,
        },
    }
}

#[test]
fn insert_is_cut_to_room_and_booked_into_the_machine() {
    let view = Fake { rev: 7, room: 4 };
    let c = FactoryDomain::check(&view, &intent(Kind::Insert, 10, Some(7))).unwrap();
    assert_eq!(c.plan.op.n, 4);
    assert_eq!(c.ledger.0.len(), 1);
    let (key, place, delta) = &c.ledger.0[0];
    assert_eq!(
        (key.item.as_str(), *place, *delta),
        ("copper_ore", Place::Machine([1, 2, 3]), 4)
    );
    assert_eq!(c.writes, c.reads);
}

#[test]
fn take_books_a_negative_delta() {
    let view = Fake { rev: 0, room: 6 };
    let c = FactoryDomain::check(&view, &intent(Kind::Take, 3, None)).unwrap();
    assert_eq!(c.ledger.0[0].2, -3);
}

#[test]
fn stale_missing_full_and_empty_requests_are_rejected() {
    let view = Fake { rev: 7, room: 4 };
    assert!(matches!(
        FactoryDomain::check(&view, &intent(Kind::Insert, 1, Some(6))),
        Err(Reject::Stale {
            expected: 6,
            actual: 7,
            ..
        })
    ));
    let mut other = intent(Kind::Insert, 1, None);
    other.op.pos = [9, 9, 9];
    assert_eq!(FactoryDomain::check(&view, &other), Err(Reject::Missing));
    assert!(matches!(
        FactoryDomain::check(&Fake { rev: 0, room: 0 }, &intent(Kind::Insert, 1, None)),
        Err(Reject::NoSpace { short: 1, .. })
    ));
    assert!(matches!(
        FactoryDomain::check(&view, &intent(Kind::Insert, 0, None)),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn a_second_step_in_the_same_group_sees_the_first() {
    let view = Fake { rev: 0, room: 5 };
    let mut stage = FactoryStage::default();
    let first = FactoryDomain::check(&view, &intent(Kind::Insert, 3, None)).unwrap();
    FactoryDomain::apply(&view, &mut stage, &first.plan).unwrap();
    // 第二步：核对时没看到暂存，叠加时只剩 2 个位，计划里的 3 件放不下。
    let second = FactoryDomain::check(&view, &intent(Kind::Insert, 3, None)).unwrap();
    assert!(FactoryDomain::apply(&view, &mut stage, &second.plan).is_err());
    assert_eq!(stage.ops().len(), 1);
    assert_eq!(stage.staged(Kind::Insert, [1, 2, 3], "copper_ore"), 3);
}

#[test]
fn stage_codec_round_trips_and_rejects_damage() {
    let view = Fake { rev: 0, room: 9 };
    let mut stage = FactoryStage::default();
    for kind in [Kind::Insert, Kind::Fuel, Kind::Take] {
        let c = FactoryDomain::check(&view, &intent(kind, 2, None)).unwrap();
        FactoryDomain::apply(&view, &mut stage, &c.plan).unwrap();
    }
    let bytes = stage.encode();
    assert_eq!(FactoryStage::decode(&bytes).unwrap(), stage);
    for n in 0..bytes.len() {
        assert!(
            FactoryStage::decode(&bytes[..n]).is_err(),
            "截断到 {n} 字节仍被接受"
        );
    }
    assert!(FactoryStage::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
    let mut bad = bytes.clone();
    bad[5] = 9;
    assert!(FactoryStage::decode(&bad).is_err());
    assert!(FactoryStage::default().is_empty() && !stage.is_empty());
}

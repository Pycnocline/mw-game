//! 工厂域：按空位截断、修订核对、记账方向、同组叠加与差量编码。

use mw_mod_factory::{FactoryDomain, FactoryOp, FactoryRead, FactoryStage, Intent, Kind};
use mw_runtime::action::{Domain, Place, Reject, Stage};
use mw_runtime::Coord;

struct Fake {
    rev: u64,
    room: u32,
}

impl FactoryRead for Fake {
    fn rev(&self) -> u64 {
        self.rev
    }
    fn room(&self, _: Kind, pos: [Coord; 3], item: &str) -> Option<u32> {
        (pos == [1, 2, 3] && item == "copper_ore").then_some(self.room)
    }
    fn offers(&self, pos: [Coord; 3], recipe: Option<u32>) -> bool {
        pos == [1, 2, 3] && recipe.is_none_or(|id| id == 5)
    }
    fn usable(&self, pos: [Coord; 3]) -> bool {
        pos == [1, 2, 3]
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

fn choose(item: &str) -> Intent {
    Intent {
        expect_rev: None,
        op: FactoryOp {
            kind: Kind::Choose,
            pos: [1, 2, 3],
            item: item.into(),
            n: 1,
        },
    }
}

#[test]
fn choosing_a_recipe_books_nothing_and_needs_the_machine_to_offer_it() {
    let view = Fake { rev: 7, room: 0 };
    let c = FactoryDomain::check(&view, &choose("recipe:5")).unwrap();
    assert!(c.ledger.0.is_empty(), "选配方不动库存");
    assert!(FactoryDomain::check(&view, &choose("recipe:auto")).is_ok());
    assert!(FactoryDomain::check(&view, &choose("recipe:6")).is_err());
    assert!(FactoryDomain::check(&view, &choose("recipe:x")).is_err());
    assert!(FactoryDomain::check(&view, &choose("iron_ingot")).is_err());
}

#[test]
fn a_choice_survives_the_stage_encoding() {
    let view = Fake { rev: 7, room: 0 };
    let c = FactoryDomain::check(&view, &choose("recipe:5")).unwrap();
    let mut stage = FactoryStage::default();
    FactoryDomain::apply(&view, &mut stage, &c.plan).unwrap();
    let back = FactoryStage::decode(&stage.encode()).unwrap();
    assert_eq!(back, stage);
    assert_eq!(back.ops()[0].op.kind, Kind::Choose);
}

#[test]
fn using_a_block_needs_a_claimed_position_moves_no_goods_and_has_wire_code_five() {
    let view = Fake { rev: 7, room: 0 };
    let mut at_crank = intent(Kind::Use, 9, Some(7));
    at_crank.op.item = "ignored".into();
    let c = FactoryDomain::check(&view, &at_crank).unwrap();
    assert_eq!((c.plan.op.n, c.plan.op.item.as_str()), (1, "use"));
    assert!(c.ledger.0.is_empty(), "使用不记账");
    let mut elsewhere = intent(Kind::Use, 1, None);
    elsewhere.op.pos = [9, 9, 9];
    assert_eq!(
        FactoryDomain::check(&view, &elsewhere).unwrap_err(),
        Reject::Missing
    );
    assert_eq!(Kind::Use.code(), 5);
    assert_eq!(Kind::from_code(5), Some(Kind::Use));
}

/// 任何位置都可用的视图，用来查远处坐标。
struct Anywhere;

impl FactoryRead for Anywhere {
    fn rev(&self) -> u64 {
        0
    }
    fn room(&self, _: Kind, _: [Coord; 3], _: &str) -> Option<u32> {
        Some(9)
    }
}

#[test]
fn stage_keeps_positions_at_the_ends_of_the_coordinate_range() {
    let mut want = intent(Kind::Insert, 2, None);
    want.op.pos = [Coord::MAX, -3, Coord::MIN];
    let c = FactoryDomain::check(&Anywhere, &want).unwrap();
    let mut stage = FactoryStage::default();
    FactoryDomain::apply(&Anywhere, &mut stage, &c.plan).unwrap();
    let back = FactoryStage::decode(&stage.encode()).unwrap();
    assert_eq!(back.ops()[0].op.pos, want.op.pos);
}

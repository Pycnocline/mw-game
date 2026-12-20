//! 域行为：转移守恒、清空、过期修订、遗物箱放入与溢出。

mod common;

use common::*;
use mw_mod_containers::{Containers, ContainersDomain, Dir, Intent, Kind};
use mw_runtime::action::{Domain, Place, Reject, ResKey, Scope, ScopeKey};

fn transfer(slot: u32, count: u32, dir: Dir, key: ResKey) -> Intent {
    Intent::Transfer {
        pos: POS,
        slot,
        count,
        dir,
        key,
        expect: None,
    }
}

#[test]
fn transfer_conserves_and_ledger_matches_container_delta() {
    let mut c = world_with(27, &[(0, plain("stone"), 40)]);
    let out = run(&mut c, &transfer(0, 15, Dir::ToPlayer, plain("stone"))).unwrap();
    assert_eq!(slot(&c, 0), Some((plain("stone"), 25)));
    assert_eq!(
        out.ledger.0,
        vec![(plain("stone"), Place::Container(POS), -15)]
    );
    let back = run(&mut c, &transfer(1, 15, Dir::FromPlayer, plain("stone"))).unwrap();
    assert_eq!(
        back.ledger.0,
        vec![(plain("stone"), Place::Container(POS), 15)]
    );
    let total: u32 = c.get(POS).unwrap().total();
    assert_eq!(total, 40);
    // 合并玩家一侧的镜像行后账本守恒。
    let mut all = out.ledger.clone();
    all.push(plain("stone"), Place::Inventory(7), 15);
    assert_eq!(all.check_conservation(&[]), Ok(()));
}

#[test]
fn transfer_is_all_or_nothing_and_checks_key() {
    let mut c = world_with(27, &[(0, plain("stone"), 60)]);
    let full = transfer(0, 5, Dir::FromPlayer, plain("stone"));
    assert_eq!(
        ContainersDomain::check(&c, &full).unwrap_err(),
        Reject::NoSpace {
            key: plain("stone"),
            short: 1
        }
    );
    assert!(matches!(
        run(&mut c, &transfer(0, 1, Dir::ToPlayer, plain("gear"))),
        Err(Reject::Invalid(_))
    ));
    assert!(matches!(
        run(&mut c, &transfer(0, 61, Dir::ToPlayer, plain("stone"))),
        Err(Reject::Invalid(_))
    ));
    assert!(matches!(
        run(&mut c, &transfer(99, 1, Dir::FromPlayer, plain("stone"))),
        Err(Reject::Invalid(_))
    ));
    assert_eq!(slot(&c, 0), Some((plain("stone"), 60)));
}

#[test]
fn data_distinguishes_items_in_slots() {
    let mut c = world_with(27, &[(0, worn("pick", 7), 1)]);
    let other = transfer(0, 1, Dir::FromPlayer, worn("pick", 8));
    assert!(matches!(run(&mut c, &other), Err(Reject::NoSpace { .. })));
    assert!(matches!(
        run(&mut c, &transfer(0, 1, Dir::ToPlayer, worn("pick", 8))),
        Err(Reject::Invalid(_))
    ));
    let take = run(&mut c, &transfer(0, 1, Dir::ToPlayer, worn("pick", 7))).unwrap();
    assert_eq!(take.ledger.0[0].0, worn("pick", 7));
    assert_eq!(slot(&c, 0), None);
}

#[test]
fn clear_returns_exact_contents_with_data_and_removes_chest() {
    let fill = [
        (0, plain("stone"), 64),
        (3, worn("pick", 7), 1),
        (9, plain("gear"), 5),
    ];
    let mut c = world_with(27, &fill);
    let out = run(
        &mut c,
        &Intent::Clear {
            pos: POS,
            expect: None,
        },
    )
    .unwrap();
    let want = [
        (0, plain("stone"), 64),
        (3, worn("pick", 7), 1),
        (9, plain("gear"), 5),
    ];
    assert_eq!(out.plan.contents(), &want[..]);
    assert_eq!(out.ledger.0.len(), 3);
    assert!(out
        .ledger
        .0
        .iter()
        .all(|(_, p, d)| *p == Place::Container(POS) && *d < 0));
    let totals = out.ledger.totals();
    assert_eq!(totals[&worn("pick", 7)], -1);
    assert!(c.get(POS).is_none());
    assert_eq!(
        ContainersDomain::check(
            &c,
            &Intent::Clear {
                pos: POS,
                expect: None
            }
        )
        .unwrap_err(),
        Reject::Missing
    );
}

#[test]
fn stale_pin_is_rejected_with_scope_and_revisions() {
    let mut c = world_with(27, &[]);
    let rev = c.revision(POS);
    let expect = Some(rev);
    let mk = |expect| Intent::Transfer {
        pos: POS,
        slot: 0,
        count: 1,
        dir: Dir::FromPlayer,
        key: plain("stone"),
        expect,
    };
    let checked = ContainersDomain::check(&c, &mk(expect)).unwrap();
    let pin = checked.writes[0];
    assert_eq!(
        pin.scope,
        Scope {
            domain: "base:chests",
            key: ScopeKey::Block(POS)
        }
    );
    assert_eq!(pin.rev, rev);
    run(&mut c, &mk(expect)).unwrap();
    assert_eq!(
        ContainersDomain::check(&c, &mk(expect)).unwrap_err(),
        Reject::Stale {
            scope: pin.scope,
            expected: rev,
            actual: rev + 1
        }
    );
}

#[test]
fn revision_survives_removal_so_recreated_chest_invalidates_old_pin() {
    let mut c = world_with(27, &[]);
    let old = c.revision(POS);
    run(
        &mut c,
        &Intent::Clear {
            pos: POS,
            expect: Some(old),
        },
    )
    .unwrap();
    let create = Intent::Create {
        pos: POS,
        kind: Kind::Relic,
        slots: 4,
    };
    run(&mut c, &create).unwrap();
    assert!(c.revision(POS) > old + 1);
    let stale = Intent::Clear {
        pos: POS,
        expect: Some(old),
    };
    assert!(matches!(
        ContainersDomain::check(&c, &stale),
        Err(Reject::Stale { .. })
    ));
}

#[test]
fn create_validates_slots_and_existing() {
    let mut c = Containers::new(items());
    for bad in [0, 1025] {
        let i = Intent::Create {
            pos: POS,
            kind: Kind::Chest,
            slots: bad,
        };
        assert!(matches!(
            ContainersDomain::check(&c, &i),
            Err(Reject::Invalid(_))
        ));
    }
    run(
        &mut c,
        &Intent::Create {
            pos: POS,
            kind: Kind::Chest,
            slots: 1024,
        },
    )
    .unwrap();
    let again = Intent::Create {
        pos: POS,
        kind: Kind::Chest,
        slots: 27,
    };
    assert!(matches!(run(&mut c, &again), Err(Reject::Invalid(_))));
}

#[test]
fn relic_put_fills_then_overflow_is_no_space_and_changes_nothing() {
    let mut c = world_with(2, &[(0, plain("gear"), 10)]);
    let ok = Intent::Put {
        pos: POS,
        stacks: vec![(plain("gear"), 6), (worn("pick", 3), 1)],
        expect: None,
    };
    let out = run(&mut c, &ok).unwrap();
    assert_eq!(slot(&c, 0), Some((plain("gear"), 16)));
    assert_eq!(slot(&c, 1), Some((worn("pick", 3), 1)));
    assert_eq!(out.ledger.totals()[&plain("gear")], 6);
    // 满箱：再放一件放不下，缺口为 1，状态不变。
    let over = Intent::Put {
        pos: POS,
        stacks: vec![(plain("stone"), 1)],
        expect: None,
    };
    let before = c.encode().unwrap();
    assert_eq!(
        run(&mut c, &over).unwrap_err(),
        Reject::NoSpace {
            key: plain("stone"),
            short: 1
        }
    );
    assert_eq!(c.encode().unwrap(), before);
    // 同一批里后一堆放不下，整批拒绝，前一堆也不落。
    let mut d = world_with(1, &[]);
    let two = Intent::Put {
        pos: POS,
        stacks: vec![(plain("gear"), 10), (plain("stone"), 1)],
        expect: None,
    };
    assert!(matches!(run(&mut d, &two), Err(Reject::NoSpace { .. })));
    assert_eq!(slot(&d, 0), None);
}

//! v2 域行为：稳定键与数据、`Take{id}`、冷却、抢拾、守恒、数据不同不合并、撒落与近处查询。

mod common;

use common::*;
use mw_mod_drops::{DropsDomain, DropsRead, DropsStage, Intent};
use mw_runtime::action::{Domain, Place, Reason, Reject};
use mw_runtime::System;

#[test]
fn spawn_keeps_key_and_data_and_ledger_balances() {
    let mut s = sys();
    let out = run(&mut s, &spawn(dyed("stone", 3), 10, 0)).unwrap();
    let d = s.get(0).unwrap();
    assert_eq!((d.key.clone(), d.count), (dyed("stone", 3), 10));
    let mut all = out.ledger.clone();
    assert_eq!(all.0.len(), 2);
    assert_eq!(all.0[0].1, Place::Mint(Reason::Spawn));
    assert_eq!(all.0[1].1, Place::Ground(0));
    all.push(plain("x"), Place::Ground(1), 0);
    assert_eq!(all.0[0].2 + all.0[1].2, 0);
}

#[test]
fn take_by_id_reduces_and_removes_and_second_taker_sees_the_remainder() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 10, 0)).unwrap();
    let a = run(&mut s, &take(0, 6)).unwrap();
    assert_eq!(a.ledger.0, vec![(plain("stone"), Place::Ground(0), -6)]);
    let b = run(&mut s, &take(0, 6)).unwrap();
    assert_eq!(b.ledger.0, vec![(plain("stone"), Place::Ground(0), -4)]);
    assert_eq!(run(&mut s, &take(0, 1)).unwrap_err(), Reject::Missing);
    assert_eq!(s.snapshot().total_picked, 10);
}

#[test]
fn take_respects_cooldown_zero_max_and_stale_revision() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 5, 800)).unwrap();
    assert!(matches!(run(&mut s, &take(0, 5)), Err(Reject::Invalid(_))));
    assert!(matches!(run(&mut s, &take(0, 0)), Err(Reject::Invalid(_))));
    let stale = Intent::Take {
        id: 0,
        max: 1,
        expect: Some(s.rev() + 1),
    };
    assert!(matches!(run(&mut s, &stale), Err(Reject::Stale { .. })));
    assert_eq!(s.get(0).unwrap().count, 5);
}

#[test]
fn two_takes_in_one_group_cannot_exceed_the_pile() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 10, 0)).unwrap();
    let a = DropsDomain::check(&s, &take(0, 8)).unwrap();
    let b = DropsDomain::check(&s, &take(0, 8)).unwrap();
    let mut stage = DropsStage::default();
    DropsDomain::apply(&s, &mut stage, &a.plan).unwrap();
    assert_eq!(
        DropsDomain::apply(&s, &mut stage, &b.plan).unwrap_err(),
        Reject::Conflict
    );
}

#[test]
fn different_data_never_merges_even_when_adjacent() {
    let mut s = sys();
    run(&mut s, &spawn(dyed("stone", 1), 3, 0)).unwrap();
    run(&mut s, &spawn(dyed("stone", 2), 3, 0)).unwrap();
    run(&mut s, &spawn(dyed("stone", 1), 3, 0)).unwrap();
    s.step(0.5, &Flat, &|_| 64);
    s.step(0.5, &Flat, &|_| 64);
    let snap = s.snapshot();
    let total: u32 = snap.drops.iter().map(|d| d.count).sum();
    assert_eq!(total, 9);
    assert_eq!(snap.drop_count, 2, "同数据合并为一堆，不同数据各自成堆");
    let colors: Vec<_> = snap
        .drops
        .iter()
        .map(|d| s.get(d.id).unwrap().key.data[0].1[0])
        .collect();
    assert_eq!(colors.iter().filter(|c| **c == 1).count(), 1);
}

#[test]
fn scatter_splits_by_registry_stack_limit_and_spawn_over_limit_is_rejected() {
    let mut s = sys();
    let scatter = Intent::Scatter {
        pos: [0.5, 2.5, 0.5],
        key: plain("gear"),
        count: 40,
        delay_ms: 0,
    };
    run(&mut s, &scatter).unwrap();
    let counts: Vec<u32> = s.snapshot().drops.iter().map(|d| d.count).collect();
    assert_eq!(counts, vec![16, 16, 8]);
    assert!(matches!(
        run(&mut s, &spawn(plain("gear"), 17, 0)),
        Err(Reject::Invalid(_))
    ));
    assert!(matches!(
        run(&mut s, &spawn(plain("nope"), 1, 0)),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn near_lists_stacks_by_id_within_radius() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 1, 0)).unwrap();
    let far = Intent::Spawn {
        pos: [50.0, 5.0, 0.5],
        vel: [0.0; 3],
        key: plain("stone"),
        count: 1,
        delay_ms: 0,
    };
    run(&mut s, &far).unwrap();
    let ids: Vec<u64> = s.near([0.5, 5.0, 0.5], 2.0).iter().map(|d| d.id).collect();
    assert_eq!(ids, vec![0]);
}

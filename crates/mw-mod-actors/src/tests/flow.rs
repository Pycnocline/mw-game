//! 切分确定性、停放保持、编号与过期修订。

use super::*;
use mw_runtime::action::Stage;

fn herd() -> ActorsState {
    let mut s = state();
    for i in 0..6 {
        spawn(&mut s, "base:cow", [i * 700, 0, i * 300]);
    }
    s
}

fn grid() -> Vec<mw_runtime::ChunkPos> {
    (-8..8)
        .flat_map(|x| (-8..8).map(move |z| chunk(x, z)))
        .collect()
}

fn advance(s: &mut ActorsState, until: u64, loaded: Vec<mw_runtime::ChunkPos>) {
    run(
        s,
        Op::Advance {
            until_ms: until,
            loaded_regions: loaded,
            sim_regions: None,
        },
    )
    .unwrap();
}

#[test]
fn split_advance_equals_single_advance() {
    let loaded = grid();
    let mut whole = herd();
    advance(&mut whole, 60_000, loaded.clone());
    for step in [1_u64, 7, 999, 1_000, 12_345] {
        let mut split = herd();
        let mut t = 0;
        while t < 60_000 {
            t = (t + step).min(60_000);
            advance(&mut split, t, loaded.clone());
        }
        assert_eq!(split.book, whole.book, "步长 {step}");
        assert_eq!(split.clock_ms, 60_000);
    }
    assert!(whole.book.active().any(|r| r.pose.pos_mm != [0, 0, 0]));
}

#[test]
fn parked_actors_keep_state_and_time() {
    let mut s = herd();
    advance(&mut s, 5_000, grid());
    let before = s.book.clone();
    let chunks: std::collections::BTreeSet<_> = before.active().map(|r| r.pose.chunk()).collect();
    for c in &chunks {
        run(&mut s, Op::Park { region: *c }).unwrap();
    }
    assert!(s.book.is_empty());
    assert_eq!(s.book.parked_len(), 6);
    advance(&mut s, 90_000, vec![]);
    assert_eq!(s.clock_ms, 90_000);
    assert_eq!(s.book.parked_len(), 6);
    for c in &chunks {
        run(&mut s, Op::Unpark { region: *c }).unwrap();
    }
    let a: Vec<_> = before.active().collect();
    let b: Vec<_> = s.book.active().collect();
    assert_eq!(a, b);
    let enc = |b: &mw_runtime::ActorBook| {
        let mut w = mw_runtime::Writer::new();
        b.encode(&mut w);
        w.finish()
    };
    assert_eq!(enc(&before), enc(&s.book));
}

#[test]
fn advance_wakes_parked_in_loaded_regions_and_ephemeral_vanish() {
    let mut s = state();
    spawn(&mut s, "base:cow", [0, 0, 0]);
    spawn(&mut s, "base:moth", [0, 0, 0]);
    advance(&mut s, 1_000, vec![chunk(5, 5)]);
    assert_eq!((s.book.len(), s.book.parked_len()), (0, 1));
    advance(&mut s, 3_000, vec![chunk(0, 0)]);
    assert_eq!((s.book.len(), s.book.parked_len()), (1, 0));
}

#[test]
fn spawn_ids_are_deterministic_and_never_reused() {
    let mut a = state();
    let mut b = state();
    for s in [&mut a, &mut b] {
        spawn(s, "base:cow", [0; 3]);
        spawn(s, "base:moth", [1000; 3]);
        run(s, Op::Despawn { id: 0 }).unwrap();
        spawn(s, "base:cow", [2000; 3]);
    }
    let ids: Vec<u64> = a.book.active().map(|r| r.id).collect();
    assert_eq!(ids, [1, 2]);
    assert_eq!(a.book, b.book);
    assert_eq!(run(&mut a, Op::Despawn { id: 0 }), Err(Reject::Missing));
    let bad = Op::Spawn {
        kind: "base:unknown".into(),
        pos_mm: [0; 3],
    };
    assert_eq!(run(&mut a, bad), Err(Reject::Missing));
    let back = Op::Advance {
        until_ms: 0,
        loaded_regions: vec![],
        sim_regions: None,
    };
    advance(&mut a, 10, vec![]);
    assert!(matches!(run(&mut a, back), Err(Reject::Invalid(_))));
}

#[test]
fn stale_pin_is_rejected_and_events_queue() {
    let mut s = state();
    spawn(&mut s, "base:cow", [0; 3]);
    assert_eq!(s.pending_events(), 1);
    let rev = ActorsRead::entity_rev(&s, 0);
    assert_eq!(rev, 1);
    advance(&mut s, 1_000, vec![chunk(0, 0)]);
    assert_eq!(ActorsRead::entity_rev(&s, 0), 2);
    let stale = Intent {
        op: Op::Despawn { id: 0 },
        expect_rev: Some(rev),
    };
    let err = ActorsDomain::check(&s, &stale).unwrap_err();
    assert!(matches!(
        err,
        Reject::Stale { scope, expected: 1, actual: 2 } if scope == entity(0)
    ));
    let fresh = Intent {
        expect_rev: Some(2),
        ..stale
    };
    let checked = ActorsDomain::check(&s, &fresh).unwrap();
    assert_eq!(checked.writes[0].scope, entity(0));
    let whole_stale = Intent {
        op: Op::Park {
            region: chunk(0, 0),
        },
        expect_rev: Some(0),
    };
    assert!(matches!(
        ActorsDomain::check(&s, &whole_stale),
        Err(Reject::Stale { actual: 2, .. })
    ));
    let evs = s.take_events();
    assert!(matches!(evs[0], ActorEvent::Spawned { id: 0, .. }));
    assert!(evs.iter().any(|e| matches!(e, ActorEvent::Moved { .. })));
    assert_eq!(s.pending_events(), 0);
    let empty = ActorsStage::default();
    assert!(empty.is_empty());
}

#[test]
fn outside_sim_regions_keeps_permanent_and_ephemeral_visible_and_stationary() {
    let mut s = state();
    spawn(&mut s, "base:cow", [160_000, 0, 0]);
    spawn(&mut s, "base:moth", [160_000, 0, 0]);
    let far = chunk(10, 0);
    let near = chunk(0, 0);
    let before: Vec<_> = s.book.active().copied().collect();
    run(
        &mut s,
        Op::Advance {
            until_ms: 10_000,
            loaded_regions: vec![near, far],
            sim_regions: Some(vec![near]),
        },
    )
    .unwrap();
    let evs = s.take_events();
    assert!(!evs.iter().any(|e| matches!(e, ActorEvent::Removed { .. })));
    assert_eq!((s.book.len(), s.book.parked_len()), (2, 0));
    let after: Vec<_> = s.book.active().copied().collect();
    assert_eq!(after, before);
    // 重新进入模拟范围后继续正常推进。
    run(
        &mut s,
        Op::Advance {
            until_ms: 15_000,
            loaded_regions: vec![near, far],
            sim_regions: Some(vec![near, far]),
        },
    )
    .unwrap();
    assert_eq!(s.book.len(), 2);
    assert!(s
        .book
        .active()
        .any(|r| r.pose.pos_mm != before[0].pose.pos_mm));
}

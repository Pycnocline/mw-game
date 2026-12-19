//! 客户端合并规则测试：乱序、往返、位置倒退。

use super::*;
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const B: ChunkPos = ChunkPos { x: 1, y: 0, z: 0 };

pub(super) fn spawn(id: u64, x: i32) -> D {
    D::Spawned {
        id,
        kind_slot: 3,
        pos_mm: [x, 0, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}
pub(super) fn moved(id: u64, x: i32) -> D {
    D::Moved {
        id,
        pos_mm: [x, 0, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}
fn ev(chunk: ChunkPos, seq: u64, res: u64, delta: D) -> Event {
    Event {
        chunk,
        seq,
        res,
        delta,
    }
}

/// 公共例子：序号 1 在 A 出生，序号 2 迁到 B。返回按区块分组的事件。
fn migration() -> (Vec<Event>, Vec<Event>) {
    let mut h = History::new(HistoryConfig::default());
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(100, 10),
    }]);
    h.publish(&[
        Op::Remove {
            chunk: A,
            res: 1,
            id: 100,
        },
        Op::Spawn {
            chunk: B,
            delta: spawn(100, 20),
        },
    ]);
    let take = |r: Read<'_>| match r {
        Read::Frames(fs) => fs.iter().flat_map(|f| f.events.clone()).collect(),
        _ => panic!("expected frames"),
    };
    let a_epoch = h.head(A).unwrap().0;
    let b_epoch = h.head(B).unwrap().0;
    (take(h.read(A, a_epoch, 0)), take(h.read(B, b_epoch, 0)))
}

#[test]
fn migration_in_order_ends_in_b() {
    let (a, b) = migration();
    let mut m = Mirror::new();
    m.apply_all(a.iter().chain(b.iter()));
    let t = m.get(100).unwrap();
    assert_eq!((t.chunk, t.res, t.seq, t.pose.pos_mm[0]), (B, 2, 2, 20));
}

#[test]
fn migration_b_before_a_removal_is_not_duplicated_or_removed() {
    let (a, b) = migration();
    let mut m = Mirror::new();
    m.apply(&a[0]); // 出生 A（序号 1）
    m.apply(&b[0]); // B 的生成（序号 2）先到
    m.apply(&a[1]); // A 的移除后到：驻留号对不上，被忽略
    assert_eq!(m.len(), 1);
    assert_eq!(m.get(100).unwrap().chunk, B);
}

#[test]
fn only_a_authorized_deletes_and_only_b_creates() {
    let (a, b) = migration();
    let mut only_a = Mirror::new();
    only_a.apply_all(a.iter());
    assert!(only_a.is_empty());
    let mut only_b = Mirror::new();
    only_b.apply_all(b.iter());
    assert_eq!(only_b.get(100).unwrap().chunk, B);
}

#[test]
fn round_trip_late_old_events_do_not_overwrite() {
    // 序号 1：A 出生；2：A→B；3：B→A。
    let mut m = Mirror::new();
    let ev1 = ev(A, 1, 1, spawn(7, 1));
    let ev2a = ev(A, 2, 1, D::Removed { id: 7 });
    let ev2b = ev(B, 2, 2, spawn(7, 2));
    let ev3b = ev(B, 3, 2, D::Removed { id: 7 });
    let ev3a = ev(A, 3, 3, spawn(7, 3));
    for e in [&ev3a, &ev2b, &ev1, &ev3b, &ev2a] {
        m.apply(e);
    }
    let t = m.get(7).unwrap();
    assert_eq!((t.chunk, t.res, t.seq, t.pose.pos_mm[0]), (A, 3, 3, 3));
}

#[test]
fn late_move_inside_residency_does_not_rewind() {
    let mut m = Mirror::new();
    m.apply(&ev(A, 1, 1, spawn(5, 0)));
    m.apply(&ev(A, 3, 1, moved(5, 30)));
    assert!(!m.apply(&ev(A, 2, 1, moved(5, 20))));
    assert_eq!(m.get(5).unwrap().pose.pos_mm[0], 30);
}

#[test]
fn move_of_unknown_or_stale_residency_is_dropped() {
    let mut m = Mirror::new();
    assert!(!m.apply(&ev(A, 4, 1, moved(5, 1))));
    m.apply(&ev(A, 1, 1, spawn(5, 0)));
    assert!(!m.apply(&ev(B, 4, 1, moved(5, 1))), "区块不符");
    assert!(!m.apply(&ev(A, 4, 9, moved(5, 1))), "驻留号不符");
}

/// 把各区块内有序的序列任意交错，所有交错都应收敛到与顺序应用相同的状态。
fn interleavings(lanes: &[Vec<Event>]) -> Vec<Vec<Event>> {
    fn go(
        lanes: &[Vec<Event>],
        idx: &mut Vec<usize>,
        cur: &mut Vec<Event>,
        out: &mut Vec<Vec<Event>>,
    ) {
        if idx.iter().zip(lanes).all(|(i, l)| *i == l.len()) {
            out.push(cur.clone());
            return;
        }
        for k in 0..lanes.len() {
            if idx[k] < lanes[k].len() {
                cur.push(lanes[k][idx[k]]);
                idx[k] += 1;
                go(lanes, idx, cur, out);
                idx[k] -= 1;
                cur.pop();
            }
        }
    }
    let mut out = Vec::new();
    go(lanes, &mut vec![0; lanes.len()], &mut Vec::new(), &mut out);
    out
}

#[test]
fn every_cross_chunk_interleaving_converges() {
    // A→B→A 往返，之后在 A 里移动一次，再在 A 里消失。
    let mut h = History::new(HistoryConfig::default());
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(9, 1),
    }]);
    h.publish(&[
        Op::Remove {
            chunk: A,
            res: 1,
            id: 9,
        },
        Op::Spawn {
            chunk: B,
            delta: spawn(9, 2),
        },
    ]);
    h.publish(&[
        Op::Remove {
            chunk: B,
            res: 2,
            id: 9,
        },
        Op::Spawn {
            chunk: A,
            delta: spawn(9, 3),
        },
    ]);
    h.publish(&[Op::Move {
        chunk: A,
        res: 3,
        delta: moved(9, 4),
    }]);
    let lane = |c: ChunkPos| -> Vec<Event> {
        let (epoch, _) = h.head(c).unwrap();
        match h.read(c, epoch, 0) {
            Read::Frames(fs) => fs.iter().flat_map(|f| f.events.clone()).collect(),
            other => panic!("{other:?}"),
        }
    };
    let lanes = [lane(A), lane(B)];
    let mut want = Mirror::new();
    want.apply_all(lanes.iter().flatten());
    let t = *want.get(9).unwrap();
    assert_eq!((t.chunk, t.res, t.pose.pos_mm[0]), (A, 3, 4));
    let all = interleavings(&lanes);
    assert!(all.len() > 10);
    for order in all {
        let mut m = Mirror::new();
        m.apply_all(order.iter());
        let got: BTreeMap<_, _> = m.iter().map(|(k, v)| (*k, *v)).collect();
        assert_eq!(got.get(&9), Some(&t), "{order:?}");
        assert_eq!(got.len(), 1);
    }
}

#[test]
fn late_old_spawn_after_deletion_never_makes_the_entity_visible_again() {
    // B 生成(2) → B 消失(3) → 来自 A 的迟到帧：A 生成(1)、A 移除(2)。
    let mut m = Mirror::new();
    let seen = |m: &Mirror| m.get(5).is_some();
    m.apply(&ev(B, 2, 2, spawn(5, 1)));
    assert!(seen(&m));
    m.apply(&ev(B, 3, 2, D::Removed { id: 5 }));
    assert!(!seen(&m));
    m.apply(&ev(A, 1, 1, spawn(5, 0)));
    assert!(!seen(&m), "迟到的旧生成不能让它重现");
    m.apply(&ev(A, 2, 1, D::Removed { id: 5 }));
    assert!(!seen(&m));
}

#[test]
fn same_sequence_migration_target_is_still_accepted_after_the_source_removal() {
    // 迁移：A 移除(2) 先到，随后 B 生成(2) 必须放行。
    let mut m = Mirror::new();
    m.apply(&ev(A, 1, 1, spawn(5, 0)));
    m.apply(&ev(A, 2, 1, D::Removed { id: 5 }));
    assert!(m.get(5).is_none());
    assert!(m.apply(&ev(B, 2, 2, spawn(5, 7))));
    assert_eq!(m.get(5).unwrap().chunk, B);
}

#[test]
fn deletion_floor_table_is_bounded_and_drops_the_smallest_sequence_first() {
    let mut m = Mirror::with_gone_cap(2);
    for (id, seq) in [(1u64, 10u64), (2, 20), (3, 30)] {
        m.apply(&ev(A, seq - 1, seq - 1, spawn(id, 0)));
        m.apply(&ev(A, seq, seq - 1, D::Removed { id }));
    }
    // 实体 1 的下界已被挤掉，不再受保护；2、3 仍受保护。
    assert!(m.apply(&ev(B, 5, 5, spawn(1, 0))));
    assert!(!m.apply(&ev(B, 5, 5, spawn(2, 0))));
    assert!(!m.apply(&ev(B, 5, 5, spawn(3, 0))));
}

//! 同批归并测试：同一实体在同一驻留内只留最终结果。

use super::tests::{moved, spawn};
use super::*;
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const B: ChunkPos = ChunkPos { x: 1, y: 0, z: 0 };

fn cfg(frames: usize, bytes: usize) -> HistoryConfig {
    HistoryConfig {
        frames_per_chunk: frames,
        total_bytes: bytes,
    }
}
fn mv(chunk: ChunkPos, res: u64, id: u64, x: i32) -> Op {
    Op::Move {
        chunk,
        res,
        delta: moved(id, x),
    }
}

#[test]
fn same_batch_two_moves_keep_only_the_final_pose() {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(7, 0),
    }]);
    h.publish(&[mv(A, 1, 7, 10), mv(A, 1, 7, 20)]);
    let (epoch, _) = h.head(A).unwrap();
    let Read::Frames(frames) = h.read(A, epoch, 0) else {
        panic!()
    };
    assert_eq!(frames[1].events.len(), 1, "同批两次移动合成一条");
    let mut m = Mirror::new();
    for f in &frames {
        m.apply_all(f.events.iter());
    }
    assert_eq!(m.get(7).unwrap().pose.pos_mm[0], 20);
    assert_eq!(h.read(A, epoch, 2), Read::Current);
}

#[test]
fn spawn_then_move_in_one_batch_is_one_spawn_with_the_final_pose() {
    let mut h = History::new(cfg(256, usize::MAX));
    let seq = h
        .publish(&[
            Op::Spawn {
                chunk: A,
                delta: spawn(7, 0),
            },
            mv(A, 1, 7, 5),
        ])
        .unwrap();
    assert_eq!(seq, 1);
    let (epoch, _) = h.head(A).unwrap();
    let Read::Frames(frames) = h.read(A, epoch, 0) else {
        panic!()
    };
    assert_eq!(frames[0].events.len(), 1);
    assert_eq!(frames[0].events[0].delta, spawn(7, 5));
}

#[test]
fn move_then_remove_keeps_only_the_removal_and_spawn_then_remove_cancels() {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(7, 0),
    }]);
    h.publish(&[
        mv(A, 1, 7, 5),
        Op::Remove {
            chunk: A,
            res: 1,
            id: 7,
        },
        mv(A, 1, 7, 9),
    ]);
    let (epoch, _) = h.head(A).unwrap();
    let Read::Frames(frames) = h.read(A, epoch, 1) else {
        panic!()
    };
    assert_eq!(frames[0].events.len(), 1);
    assert_eq!(
        frames[0].events[0].delta,
        mw_wire::WireActorDelta::Removed { id: 7 }
    );
    // 本批内出生又消失：没有任何客户端见过，整体抵消，但序号照常消耗。
    let before = h.head(B).is_none();
    let seq = h
        .publish(&[
            Op::Spawn {
                chunk: B,
                delta: spawn(8, 0),
            },
            Op::Remove {
                chunk: B,
                res: 3,
                id: 8,
            },
        ])
        .unwrap();
    assert!(before && seq == 3 && h.head(B).is_none());
}

#[test]
fn replaying_a_whole_frame_is_idempotent() {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(7, 0),
    }]);
    h.publish(&[mv(A, 1, 7, 10), mv(A, 1, 7, 20)]);
    let (epoch, _) = h.head(A).unwrap();
    let Read::Frames(frames) = h.read(A, epoch, 0) else {
        panic!()
    };
    let mut once = Mirror::new();
    let mut twice = Mirror::new();
    for f in &frames {
        once.apply_all(f.events.iter());
        twice.apply_all(f.events.iter());
        twice.apply_all(f.events.iter());
    }
    let a: Vec<_> = once.iter().map(|(k, v)| (*k, *v)).collect();
    let b: Vec<_> = twice.iter().map(|(k, v)| (*k, *v)).collect();
    assert_eq!(a, b);
}

//! 服务端分区历史测试：序号、代次、淘汰与读取。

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
fn one_publish_shares_one_sequence_and_spawn_residency_equals_it() {
    let mut h = History::new(cfg(256, usize::MAX));
    assert_eq!(h.publish(&[]), None);
    assert_eq!(h.next_seq(), 1, "空批不消耗序号");
    let s = h
        .publish(&[
            Op::Spawn {
                chunk: A,
                delta: spawn(1, 0),
            },
            Op::Spawn {
                chunk: B,
                delta: spawn(2, 0),
            },
        ])
        .unwrap();
    assert_eq!(s, 1);
    let (ea, _) = h.head(A).unwrap();
    let Read::Frames(fs) = h.read(A, ea, 0) else {
        panic!()
    };
    assert_eq!((fs[0].events[0].seq, fs[0].events[0].res), (1, 1));
    assert_eq!(h.publish(&[mv(A, 1, 1, 5)]), Some(2));
    assert_eq!(h.head(A).unwrap().1, 2, "A 修订号加一");
    assert_eq!(h.head(B).unwrap().1, 1, "B 未变");
}

#[test]
fn read_states_current_frames_and_snapshot() {
    let mut h = History::new(cfg(4, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(1, 0),
    }]);
    let (epoch, r) = h.head(A).unwrap();
    assert_eq!(h.read(A, epoch, r), Read::Current);
    for x in 0..6 {
        h.publish(&[mv(A, 1, 1, x)]);
    }
    // 只保留最近 4 帧（修订 4..=7）。
    assert!(matches!(h.read(A, epoch, 3), Read::Frames(f) if f.len() == 4));
    assert_eq!(
        h.read(A, epoch, 2),
        Read::NeedSnapshot,
        "落后到保留范围之前"
    );
    assert_eq!(h.read(A, epoch + 1, 7), Read::NeedSnapshot, "代次不符");
    assert_eq!(h.read(A, epoch, 99), Read::NeedSnapshot, "修订号超前");
    assert_eq!(h.read(B, 1, 0), Read::NeedSnapshot, "区块无历史");
    assert_eq!(h.stats().trimmed_frames, 3);
}

#[test]
fn unload_and_recreate_gets_new_epoch() {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(1, 0),
    }]);
    let (old, rev) = h.head(A).unwrap();
    h.unload(A);
    assert_eq!(h.stats().bytes, 0);
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(2, 0),
    }]);
    let (new, new_rev) = h.head(A).unwrap();
    assert_ne!(old, new);
    assert_eq!(new_rev, 1, "修订号重置，但代次不同所以不会混淆");
    assert_eq!(h.read(A, old, rev), Read::NeedSnapshot);
}

/// 单事件帧的实际计费：与实现相同的口径（帧头加事件槽容量）。
fn one_event_frame() -> usize {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[mv(A, 1, 1, 0)]);
    h.stats().bytes
}

#[test]
fn byte_budget_evicts_from_largest_chunk() {
    let frame = one_event_frame();
    let mut h = History::new(cfg(256, frame * 4));
    h.publish(&[Op::Spawn {
        chunk: B,
        delta: spawn(2, 0),
    }]);
    for x in 0..10 {
        h.publish(&[mv(A, 1, 1, x)]);
        assert!(h.stats().bytes <= frame * 4);
    }
    // B 只有一帧，A 占用更大，淘汰落在 A 上。
    let (eb, rb) = h.head(B).unwrap();
    assert!(matches!(h.read(B, eb, rb - 1), Read::Frames(f) if f.len() == 1));
    let (ea, ra) = h.head(A).unwrap();
    assert_eq!(h.read(A, ea, 0), Read::NeedSnapshot, "被挤掉的客户端要快照");
    assert!(matches!(h.read(A, ea, ra - 1), Read::Frames(f) if f.len() == 1));
    assert!(h.stats().evicted_frames > 0);
}

#[test]
fn oversize_single_frame_is_evicted_but_epoch_and_rev_survive() {
    let frame = one_event_frame();
    // 预算只容得下半帧：同批两个实体的大帧发布后不能留在历史里。
    let mut h = History::new(cfg(256, frame / 2));
    h.publish(&[
        Op::Spawn {
            chunk: A,
            delta: spawn(1, 0),
        },
        Op::Spawn {
            chunk: A,
            delta: spawn(2, 0),
        },
    ]);
    assert_eq!(h.stats().bytes, 0, "预算始终成立");
    let (epoch, rev) = h.head(A).unwrap();
    assert_eq!(rev, 1, "修订号保留");
    assert_eq!(h.read(A, epoch, rev), Read::Current, "追平的客户端无需快照");
    assert_eq!(
        h.read(A, epoch, 0),
        Read::NeedSnapshot,
        "落后的客户端要快照"
    );
}

#[test]
fn one_frame_per_chunk_across_many_chunks_stays_within_budget() {
    let frame = one_event_frame();
    let mut h = History::new(cfg(256, frame * 3));
    for x in 0..20 {
        let c = ChunkPos { x, y: 0, z: 0 };
        h.publish(&[Op::Spawn {
            chunk: c,
            delta: spawn(x as u64 + 1, 0),
        }]);
        assert!(h.stats().bytes <= frame * 3, "第 {x} 个区块后超预算");
    }
    assert_eq!(h.stats().bytes, frame * 3);
}

#[test]
fn eviction_ties_break_by_smallest_coordinate_first() {
    let frame = one_event_frame();
    let mut h = History::new(cfg(256, frame * 2));
    let (c0, c1, c2) = (
        ChunkPos { x: 0, y: 0, z: 0 },
        ChunkPos { x: 1, y: 0, z: 0 },
        ChunkPos { x: 2, y: 0, z: 0 },
    );
    for c in [c2, c1, c0] {
        h.publish(&[Op::Spawn {
            chunk: c,
            delta: spawn(c.x as u64 + 1, 0),
        }]);
    }
    // 三个区块同占用，超一帧：坐标最小的 c0 被淘汰。
    let (e0, r0) = h.head(c0).unwrap();
    assert_eq!(h.read(c0, e0, r0 - 1), Read::NeedSnapshot);
    let (e1, r1) = h.head(c1).unwrap();
    assert!(matches!(h.read(c1, e1, r1 - 1), Read::Frames(_)));
}

#[test]
fn eviction_keeps_index_and_stats_consistent_under_churn() {
    let frame = one_event_frame();
    let mut h = History::new(cfg(8, frame * 40));
    for n in 0..2000u64 {
        let c = ChunkPos {
            x: (n % 17) as i32,
            y: 0,
            z: 0,
        };
        h.publish(&[Op::Spawn {
            chunk: c,
            delta: spawn(n + 1, 0),
        }]);
        if n % 97 == 0 {
            h.unload(ChunkPos {
                x: (n % 5) as i32,
                y: 0,
                z: 0,
            });
        }
        assert!(h.stats().bytes <= frame * 40);
    }
}

#[test]
fn frame_queue_never_grows_past_the_per_chunk_limit() {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(1, 0),
    }]);
    for x in 0..600 {
        h.publish(&[mv(A, 1, 1, x)]);
    }
    assert_eq!(h.head(A).unwrap().1, 601);
    assert!(
        h.queue_capacity(A) <= 256,
        "队列容量 {} 超过帧数上限，第 257 帧不能触发翻倍扩容",
        h.queue_capacity(A)
    );
}

#[test]
fn fully_evicted_chunk_releases_its_queue_capacity() {
    let frame = one_event_frame();
    let mut h = History::new(cfg(256, frame));
    for x in 0..200 {
        h.publish(&[mv(A, 1, 1, x)]);
    }
    assert!(h.queue_capacity(A) >= 1);
    // 同占用时坐标小的先淘汰：B 的新帧让 A 的唯一一帧被挤掉。
    h.publish(&[Op::Spawn {
        chunk: B,
        delta: spawn(2, 0),
    }]);
    assert_eq!(h.stats().bytes, frame);
    assert_eq!(h.queue_capacity(A), 0, "清空后不再保留队列槽位");
    assert!(h.queue_capacity(B) >= 1);
}

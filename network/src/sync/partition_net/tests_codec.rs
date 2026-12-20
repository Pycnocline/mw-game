//! `MWA2` 编解码测试：往返、精确大小、截断、超限、自洽校验。

use super::codec::*;
use super::decode::*;
use super::msg::*;
use crate::sync::{PartEvent, PartPose, PartTracked};
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: -1, y: 2, z: 3 };
const B: ChunkPos = ChunkPos { x: 4, y: 0, z: -5 };

fn ev(seq: u64, delta: D) -> PartEvent {
    PartEvent {
        chunk: A,
        seq,
        res: 7,
        delta,
    }
}
fn spawn(id: u64) -> D {
    D::Spawned {
        id,
        kind_slot: 9,
        pos_mm: [1, -2, 3],
        vel_mm_s: [4, 5, -6],
        yaw_mdeg: 90,
    }
}
fn snap(next: u32, offset: u32, n: usize) -> Payload {
    let pose = PartPose {
        pos_mm: [1, 2, 3],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    Payload::Snapshot {
        sub_epoch: 1,
        stream_epoch: 2,
        rev: 3,
        snapshot: 4,
        offset,
        next,
        entities: (0..n as u64)
            .map(|i| {
                (
                    i,
                    PartTracked {
                        chunk: B,
                        res: 1,
                        seq: 2,
                        kind_slot: 3,
                        pose,
                    },
                )
            })
            .collect(),
    }
}
pub(super) fn one(status: Status, payload: Option<Payload>) -> Reply {
    Reply {
        server_seq: 1,
        table_len: 0,
        table: TableUpdate::default(),
        chunks: vec![ChunkReply {
            chunk: A,
            status,
            payload,
        }],
    }
}
fn sample() -> Reply {
    Reply {
        server_seq: 123,
        table_len: 12,
        table: TableUpdate {
            base_len: 2,
            names: vec!["base:wanderer".into(), "a:b".into()],
        },
        chunks: vec![
            ChunkReply {
                chunk: A,
                status: Status::Partial,
                payload: Some(Payload::Frames {
                    sub_epoch: 2,
                    stream_epoch: 3,
                    frames: vec![(
                        5,
                        vec![
                            ev(10, spawn(1)),
                            ev(
                                11,
                                D::Moved {
                                    id: 1,
                                    pos_mm: [2; 3],
                                    vel_mm_s: [0; 3],
                                    yaw_mdeg: 1,
                                },
                            ),
                            ev(12, D::Removed { id: 1 }),
                        ],
                    )],
                }),
            },
            ChunkReply {
                chunk: B,
                status: Status::Complete,
                payload: Some(snap(NO_NEXT, 0, 1)),
            },
        ],
    }
}

#[test]
fn reply_round_trips_and_every_chunk_size_is_exact() {
    let raw = encode_reply(&sample());
    assert_eq!(decode_reply(&raw, &[A, B]).unwrap(), sample());
    let r = sample();
    let total =
        table_bytes(&r.table) + REPLY_HEAD + r.chunks.iter().map(chunk_bytes).sum::<usize>();
    assert_eq!(raw.len(), total, "计算的大小必须等于实际编码");
    for c in [
        ChunkReply {
            chunk: A,
            status: Status::Deferred,
            payload: None,
        },
        ChunkReply {
            chunk: A,
            status: Status::NoAccess,
            payload: Some(Payload::Revoked { through: 2 }),
        },
        ChunkReply {
            chunk: A,
            status: Status::Complete,
            payload: Some(Payload::Restart),
        },
        ChunkReply {
            chunk: A,
            status: Status::Complete,
            payload: Some(Payload::Current {
                sub_epoch: 1,
                stream_epoch: 2,
                rev: 3,
            }),
        },
    ] {
        let mut out = Vec::new();
        encode_chunk(&mut out, &c);
        assert_eq!(out.len(), chunk_bytes(&c), "{c:?}");
    }
    assert_eq!(
        chunk_bytes(&ChunkReply {
            chunk: A,
            status: Status::Deferred,
            payload: None
        }),
        RECORD_MIN
    );
}

#[test]
fn every_truncation_of_a_reply_is_rejected() {
    let raw = encode_reply(&sample());
    for cut in 0..raw.len() {
        assert!(decode_reply(&raw[..cut], &[A, B]).is_err(), "cut {cut}");
    }
    let mut extra = raw.clone();
    extra.push(0);
    assert!(decode_reply(&extra, &[A, B]).is_err(), "多余字节");
}

#[test]
fn reply_must_match_the_requested_chunks_exactly() {
    let raw = encode_reply(&sample());
    assert!(decode_reply(&raw, &[B, A]).is_err(), "顺序不同");
    assert!(decode_reply(&raw, &[A]).is_err(), "少请求");
    assert!(decode_reply(&raw, &[A, B, A]).is_err(), "多请求");
}

#[test]
fn hostile_counts_cannot_force_allocation() {
    let head = |kind: u8| {
        let mut raw = encode_reply(&one(Status::Deferred, None));
        raw.truncate(raw.len() - 1);
        raw.push(0); // Complete
        raw.push(kind);
        raw
    };
    let mut frames = head(1);
    frames.extend([0u8; 16]);
    frames.extend(u16::MAX.to_le_bytes());
    assert!(decode_reply(&frames, &[A]).is_err());
    let mut ents = head(2);
    ents.extend([0u8; 32 + 4 + 4]);
    ents.extend(u32::MAX.to_le_bytes());
    assert!(decode_reply(&ents, &[A]).is_err());
    // 声明很多名称、没有内容。
    let mut table = 1u64.to_le_bytes().to_vec();
    table.extend(u32::MAX.to_le_bytes());
    table.extend(0u32.to_le_bytes());
    table.extend(u16::MAX.to_le_bytes());
    assert!(decode_reply(&table, &[]).is_err());
    assert!(decode_reply(&vec![0u8; MAX_REPLY_BYTES + 1], &[]).is_err());
}

#[test]
fn status_and_payload_must_agree_or_the_whole_reply_is_rejected() {
    let cur = Payload::Current {
        sub_epoch: 1,
        stream_epoch: 2,
        rev: 3,
    };
    let ok = |r: Reply| decode_reply(&encode_reply(&r), &[A]).is_ok();
    assert!(ok(one(Status::Complete, Some(cur.clone()))));
    assert!(
        !ok(one(Status::Partial, Some(cur))),
        "Current 不能是 Partial"
    );
    assert!(!ok(one(Status::Partial, Some(Payload::Restart))));
    assert!(!ok(one(Status::Complete, None)), "缺负载");
    assert!(
        !ok(one(Status::Deferred, Some(Payload::Restart))),
        "多出负载"
    );
    assert!(
        !ok(one(Status::Complete, Some(snap(5, 0, 5)))),
        "还有后续页却标 Complete"
    );
    assert!(ok(one(Status::Partial, Some(snap(5, 0, 5)))));
    assert!(
        !ok(one(Status::Partial, Some(snap(7, 0, 5)))),
        "下一页偏移没接在本页之后"
    );
    assert!(
        !ok(one(Status::Partial, Some(snap(0, 0, 0)))),
        "空页不能有后续"
    );
    assert!(
        ok(one(Status::Partial, Some(snap(NO_NEXT, 5, 2)))),
        "末页装完仍落后：Partial"
    );
}

#[test]
fn frames_must_be_contiguous_and_within_the_frame_limit() {
    let f = |revs: &[u64]| Payload::Frames {
        sub_epoch: 1,
        stream_epoch: 2,
        frames: revs.iter().map(|r| (*r, vec![ev(1, spawn(1))])).collect(),
    };
    let ok =
        |p: Payload| decode_reply(&encode_reply(&one(Status::Complete, Some(p))), &[A]).is_ok();
    assert!(ok(f(&[4, 5, 6])));
    assert!(!ok(f(&[4, 6])), "跳号");
    assert!(!ok(f(&[5, 4])), "倒序");
    assert!(!ok(f(&[])), "空帧列表");
    // 单帧超过 1 MiB：20,000 个出生事件。
    let big = Payload::Frames {
        sub_epoch: 1,
        stream_epoch: 2,
        frames: vec![(1, (0..20_000).map(|i| ev(1, spawn(i))).collect())],
    };
    assert!(!ok(big), "超过单帧上限");
}

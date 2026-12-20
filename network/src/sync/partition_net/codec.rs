//! `MWA2` 编码。小端。服务端按区块增量写入并用这里的精确大小控制预算。

use super::msg::*;
use crate::sync::{PartEvent, PartPose, PartTracked};
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;

pub(super) const TAG_SPAWN: u8 = 0;
pub(super) const TAG_MOVE: u8 = 1;
pub(super) const TAG_REMOVE: u8 = 2;

/// 一个快照实体的编码字节数。
pub const ENTITY_BYTES: usize = 8 + 8 + 8 + 4 + 28;
/// `Current` 负载（含种类字节）的编码字节数。
pub const CURRENT_PAYLOAD: usize = 1 + 24;
/// `Frames` 负载头：种类、两个代次、帧数。
pub const FRAMES_HEAD: usize = 1 + 16 + 2;
/// 每帧头：修订号加事件数。
pub const FRAME_HEAD: usize = 8 + 4;
/// `Snapshot` 负载头：种类、四个 u64、三个 u32。
pub const SNAPSHOT_HEAD: usize = 1 + 32 + 12;
/// `Restart` 负载的编码字节数。
pub const RESTART_PAYLOAD: usize = 1;

/// 编码请求。区块不得重复，数量不得超过 [`MAX_REQUEST_CHUNKS`]。
pub fn encode_request(ticket: &[u8; 32], have_table: u32, items: &[Item]) -> Vec<u8> {
    assert!(items.len() <= MAX_REQUEST_CHUNKS);
    let mut out = REQUEST.to_vec();
    out.extend(ticket);
    out.extend(have_table.to_le_bytes());
    out.extend((items.len() as u16).to_le_bytes());
    for i in items {
        chunk(&mut out, i.chunk);
        out.extend(i.sub_epoch.to_le_bytes());
        out.extend(i.stream_epoch.to_le_bytes());
        out.extend(i.rev.to_le_bytes());
        out.extend(i.snapshot.to_le_bytes());
        out.extend(i.offset.to_le_bytes());
    }
    out
}

/// 线缆上的请求：标记、票据、维度作用域，然后是 [`encode_request`] 的请求体。
/// 作用域不并入请求体，所以直接对着请求体工作的服务入口与测试不受影响。
pub fn encode_scoped_request(
    ticket: &[u8; 32],
    scope: &crate::dimension::DimScope,
    have_table: u32,
    items: &[Item],
) -> Vec<u8> {
    let mut out = encode_request(ticket, have_table, items);
    let tail = out.split_off(REQUEST.len() + 32);
    scope.encode_into(&mut out);
    out.extend(tail);
    out
}

fn chunk(out: &mut Vec<u8>, c: ChunkPos) {
    for v in [c.x, c.y, c.z] {
        out.extend(v.to_le_bytes());
    }
}

fn pose(out: &mut Vec<u8>, p: &PartPose) {
    for v in p.pos_mm.iter().chain(&p.vel_mm_s) {
        out.extend(v.to_le_bytes());
    }
    out.extend(p.yaw_mdeg.to_le_bytes());
}

/// 一个事件的精确编码字节数。
pub fn event_bytes(e: &PartEvent) -> usize {
    8 + 8
        + 1
        + 8
        + match e.delta {
            D::Spawned { .. } => 4 + 28,
            D::Moved { .. } => 28,
            D::Removed { .. } => 0,
        }
}

/// 一帧的精确编码字节数（含帧头）。
pub fn frame_bytes(events: &[PartEvent]) -> usize {
    FRAME_HEAD + events.iter().map(event_bytes).sum::<usize>()
}

fn event(out: &mut Vec<u8>, e: &PartEvent) {
    out.extend(e.seq.to_le_bytes());
    out.extend(e.res.to_le_bytes());
    match e.delta {
        D::Spawned {
            id,
            kind_slot,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            out.push(TAG_SPAWN);
            out.extend(id.to_le_bytes());
            out.extend(kind_slot.to_le_bytes());
            pose(
                out,
                &PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            );
        }
        D::Moved {
            id,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            out.push(TAG_MOVE);
            out.extend(id.to_le_bytes());
            pose(
                out,
                &PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            );
        }
        D::Removed { id } => {
            out.push(TAG_REMOVE);
            out.extend(id.to_le_bytes());
        }
    }
}

fn entity(out: &mut Vec<u8>, id: u64, t: &PartTracked) {
    out.extend(id.to_le_bytes());
    out.extend(t.res.to_le_bytes());
    out.extend(t.seq.to_le_bytes());
    out.extend(t.kind_slot.to_le_bytes());
    pose(out, &t.pose);
}

/// 一个区块回复的精确编码字节数。
pub fn chunk_bytes(r: &ChunkReply) -> usize {
    RECORD_MIN
        + match &r.payload {
            None => 0,
            Some(Payload::Revoked { .. }) => 8,
            Some(Payload::Current { .. }) => CURRENT_PAYLOAD,
            Some(Payload::Frames { frames, .. }) => {
                FRAMES_HEAD + frames.iter().map(|(_, e)| frame_bytes(e)).sum::<usize>()
            }
            Some(Payload::Snapshot { entities, .. }) => {
                SNAPSHOT_HEAD + entities.len() * ENTITY_BYTES
            }
            Some(Payload::Restart) => RESTART_PAYLOAD,
        }
}

/// 编码一个区块回复。
pub fn encode_chunk(out: &mut Vec<u8>, r: &ChunkReply) {
    chunk(out, r.chunk);
    out.push(match r.status {
        Status::Complete => 0,
        Status::Partial => 1,
        Status::Deferred => 2,
        Status::NoAccess => 3,
    });
    let Some(p) = &r.payload else { return };
    match p {
        Payload::Revoked { through } => out.extend(through.to_le_bytes()),
        Payload::Current {
            sub_epoch,
            stream_epoch,
            rev,
        } => {
            out.push(0);
            for v in [sub_epoch, stream_epoch, rev] {
                out.extend(v.to_le_bytes());
            }
        }
        Payload::Frames {
            sub_epoch,
            stream_epoch,
            frames,
        } => {
            out.push(1);
            out.extend(sub_epoch.to_le_bytes());
            out.extend(stream_epoch.to_le_bytes());
            out.extend(
                u16::try_from(frames.len())
                    .expect("bounded frame count")
                    .to_le_bytes(),
            );
            for (rev, events) in frames {
                out.extend(rev.to_le_bytes());
                out.extend((events.len() as u32).to_le_bytes());
                for e in events {
                    event(out, e);
                }
            }
        }
        Payload::Snapshot {
            sub_epoch,
            stream_epoch,
            rev,
            snapshot,
            offset,
            next,
            entities,
        } => {
            out.push(2);
            for v in [sub_epoch, stream_epoch, rev, snapshot] {
                out.extend(v.to_le_bytes());
            }
            out.extend(offset.to_le_bytes());
            out.extend(next.to_le_bytes());
            out.extend((entities.len() as u32).to_le_bytes());
            for (id, t) in entities {
                entity(out, *id, t);
            }
        }
        Payload::Restart => out.push(3),
    }
}

/// 名称表增量的编码字节数。
pub fn table_bytes(t: &TableUpdate) -> usize {
    4 + 2 + t.names.iter().map(|n| 2 + n.len()).sum::<usize>()
}

/// 编码回复头。名称表按页发送，整张表的长度随每一页下发。
pub fn encode_head(
    out: &mut Vec<u8>,
    server_seq: u64,
    table_len: u32,
    table: &TableUpdate,
    chunks: usize,
) {
    out.extend(server_seq.to_le_bytes());
    out.extend(table_len.to_le_bytes());
    out.extend(table.base_len.to_le_bytes());
    out.extend((table.names.len() as u16).to_le_bytes());
    for n in &table.names {
        out.extend((n.len() as u16).to_le_bytes());
        out.extend(n.as_bytes());
    }
    out.extend((chunks as u16).to_le_bytes());
}

/// 编码整个回复。服务端按区块增量写入，这个整体版本给测试用。
#[cfg(test)]
pub fn encode_reply(r: &Reply) -> Vec<u8> {
    let mut out = Vec::new();
    encode_head(
        &mut out,
        r.server_seq,
        r.table_len,
        &r.table,
        r.chunks.len(),
    );
    for c in &r.chunks {
        encode_chunk(&mut out, c);
    }
    out
}

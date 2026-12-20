//! `MWA2` 解码。所有长度先对照剩余字节和上限再分配，不信任对端声明的数量。

use super::codec::*;
use super::msg::*;
use crate::sync::{PartEvent, PartPose, PartTracked};
use anyhow::{bail, ensure, Context, Result};
use mw_wire::{WireActorDelta as D, MAX_FRAME};
use mw_world::ChunkPos;

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (head, rest) = self
            .0
            .split_at_checked(N)
            .context("truncated actor message")?;
        self.0 = rest;
        Ok(head.try_into()?)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
    fn chunk(&mut self) -> Result<ChunkPos> {
        Ok(ChunkPos {
            x: self.i32()?,
            y: self.i32()?,
            z: self.i32()?,
        })
    }
    fn pose(&mut self) -> Result<PartPose> {
        let mut v = [0i32; 7];
        for x in &mut v {
            *x = self.i32()?;
        }
        Ok(PartPose {
            pos_mm: [v[0], v[1], v[2]],
            vel_mm_s: [v[3], v[4], v[5]],
            yaw_mdeg: v[6],
        })
    }
    fn left(&self) -> usize {
        self.0.len()
    }
}

/// 解码请求（不含标记和票据，调用方已读走）：返回客户端已有的名称表长度和各区块请求项。
/// `max_chunks` 是服务端允许的区块数。
pub fn decode_request(body: &[u8], max_chunks: usize) -> Result<(u32, Vec<Item>)> {
    let mut r = Reader(body);
    let have_table = r.u32()?;
    let n = r.u16()? as usize;
    ensure!(n <= max_chunks.min(MAX_REQUEST_CHUNKS), "too many chunks");
    ensure!(r.left() == n * 48, "bad actor request length");
    let mut items = Vec::with_capacity(n);
    for _ in 0..n {
        let it = Item {
            chunk: r.chunk()?,
            sub_epoch: r.u64()?,
            stream_epoch: r.u64()?,
            rev: r.u64()?,
            snapshot: r.u64()?,
            offset: r.u32()?,
        };
        ensure!(
            !items.iter().any(|o: &Item| o.chunk == it.chunk),
            "duplicate chunk"
        );
        items.push(it);
    }
    Ok((have_table, items))
}

fn read_event(r: &mut Reader, chunk: ChunkPos) -> Result<PartEvent> {
    let (seq, res, tag, id) = (r.u64()?, r.u64()?, r.u8()?, r.u64()?);
    let delta = match tag {
        TAG_SPAWN => {
            let kind_slot = r.u32()?;
            let p = r.pose()?;
            D::Spawned {
                id,
                kind_slot,
                pos_mm: p.pos_mm,
                vel_mm_s: p.vel_mm_s,
                yaw_mdeg: p.yaw_mdeg,
            }
        }
        TAG_MOVE => {
            let p = r.pose()?;
            D::Moved {
                id,
                pos_mm: p.pos_mm,
                vel_mm_s: p.vel_mm_s,
                yaw_mdeg: p.yaw_mdeg,
            }
        }
        TAG_REMOVE => D::Removed { id },
        _ => bail!("bad actor event tag"),
    };
    Ok(PartEvent {
        chunk,
        seq,
        res,
        delta,
    })
}

fn read_payload(r: &mut Reader, chunk: ChunkPos) -> Result<Payload> {
    Ok(match r.u8()? {
        0 => Payload::Current {
            sub_epoch: r.u64()?,
            stream_epoch: r.u64()?,
            rev: r.u64()?,
        },
        1 => {
            let (sub_epoch, stream_epoch) = (r.u64()?, r.u64()?);
            let n = r.u16()? as usize;
            // 每帧至少 12 字节，先用剩余字节限制声明的数量。
            ensure!(n * 12 <= r.left(), "bad actor frame count");
            let mut frames = Vec::with_capacity(n);
            for _ in 0..n {
                let (rev, count) = (r.u64()?, r.u32()? as usize);
                ensure!(count <= r.left() / 25, "bad actor event count");
                let mut events = Vec::with_capacity(count);
                for _ in 0..count {
                    events.push(read_event(r, chunk)?);
                }
                frames.push((rev, events));
            }
            Payload::Frames {
                sub_epoch,
                stream_epoch,
                frames,
            }
        }
        2 => {
            let (sub_epoch, stream_epoch, rev, snapshot) = (r.u64()?, r.u64()?, r.u64()?, r.u64()?);
            let (offset, next, count) = (r.u32()?, r.u32()?, r.u32()? as usize);
            ensure!(
                count <= r.left().min(MAX_FRAME - RECORD_MIN - SNAPSHOT_HEAD) / ENTITY_BYTES,
                "bad snapshot entity count"
            );
            let mut entities = Vec::with_capacity(count);
            for _ in 0..count {
                let (id, res, seq, kind_slot) = (r.u64()?, r.u64()?, r.u64()?, r.u32()?);
                let pose = r.pose()?;
                entities.push((
                    id,
                    PartTracked {
                        chunk,
                        res,
                        seq,
                        kind_slot,
                        pose,
                    },
                ));
            }
            Payload::Snapshot {
                sub_epoch,
                stream_epoch,
                rev,
                snapshot,
                offset,
                next,
                entities,
            }
        }
        3 => Payload::Restart,
        _ => bail!("bad actor payload kind"),
    })
}

fn read_table(r: &mut Reader) -> Result<TableUpdate> {
    let base_len = r.u32()?;
    let n = r.u16()? as usize;
    ensure!(n * 3 <= r.left(), "bad actor table count");
    let mut names = Vec::with_capacity(n);
    let mut bytes = 6;
    for _ in 0..n {
        let len = r.u16()? as usize;
        ensure!(
            (1..=MAX_NAME_BYTES).contains(&len),
            "bad actor kind name length"
        );
        let raw = r.0.get(..len).context("truncated actor message")?;
        let name = std::str::from_utf8(raw)
            .context("actor kind name is not utf-8")?
            .to_owned();
        r.0 = &r.0[len..];
        bytes += 2 + len;
        ensure!(bytes <= MAX_TABLE_BYTES, "actor table exceeds budget");
        names.push(name);
    }
    Ok(TableUpdate { base_len, names })
}

/// 状态与负载必须自洽，否则整条回复拒绝：
/// `Complete` 配 `Current`/`Frames`/`Restart` 或末页快照，`Partial` 配 `Frames` 或任意快照页，
/// `Deferred`、`NoAccess` 没有负载；帧的修订号必须连续、每帧不超过单帧上限；
/// 非末页快照的下一页偏移必须正好接在本页之后。
fn check(status: Status, payload: &Option<Payload>) -> Result<()> {
    match (status, payload) {
        (Status::Deferred | Status::NoAccess, None) => Ok(()),
        (Status::Deferred | Status::NoAccess, Some(_)) => bail!("unexpected actor payload"),
        (_, None) => bail!("missing actor payload"),
        (Status::Complete, Some(Payload::Current { .. } | Payload::Restart)) => Ok(()),
        (Status::Partial, Some(Payload::Current { .. } | Payload::Restart)) => {
            bail!("partial status with a terminal payload")
        }
        (_, Some(Payload::Frames { frames, .. })) => {
            ensure!(!frames.is_empty(), "empty actor frames");
            for w in frames.windows(2) {
                ensure!(
                    Some(w[1].0) == w[0].0.checked_add(1),
                    "actor frames are not contiguous"
                );
            }
            for (_, events) in frames {
                ensure!(frame_bytes(events) <= MAX_FRAME, "oversized actor frame");
            }
            Ok(())
        }
        (
            status,
            Some(Payload::Snapshot {
                offset,
                next,
                entities,
                ..
            }),
        ) => {
            if *next == NO_NEXT {
                return Ok(());
            }
            ensure!(
                status == Status::Partial,
                "complete status with more snapshot pages"
            );
            ensure!(
                !entities.is_empty() && Some(*next) == offset.checked_add(entities.len() as u32),
                "bad snapshot page offsets"
            );
            Ok(())
        }
    }
}

/// 解码回复。`expected` 是请求的区块，回复必须按同样的顺序、同样的集合给出，多一个少一个都拒绝。
pub fn decode_reply(raw: &[u8], expected: &[ChunkPos]) -> Result<Reply> {
    ensure!(raw.len() <= MAX_REPLY_BYTES, "actor reply exceeds budget");
    let mut r = Reader(raw);
    let table = read_table(&mut r)?;
    let n = r.u16()? as usize;
    ensure!(n == expected.len(), "unexpected chunk count");
    let mut chunks = Vec::with_capacity(n);
    for want in expected {
        let chunk = r.chunk()?;
        ensure!(chunk == *want, "unexpected chunk in actor reply");
        let status = match r.u8()? {
            0 => Status::Complete,
            1 => Status::Partial,
            2 => Status::Deferred,
            3 => Status::NoAccess,
            _ => bail!("bad actor status"),
        };
        let payload = match status {
            Status::Complete | Status::Partial => Some(read_payload(&mut r, chunk)?),
            _ => None,
        };
        check(status, &payload)?;
        chunks.push(ChunkReply {
            chunk,
            status,
            payload,
        });
    }
    ensure!(r.left() == 0, "trailing actor reply bytes");
    Ok(Reply { table, chunks })
}

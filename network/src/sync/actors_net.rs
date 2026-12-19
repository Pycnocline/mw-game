//! 生物种类名称表与增量位姿的加密传输服务与客户端拉取入口。

use super::actor_client::ActorClient;
use super::actors::{ActorPublication, MAX_BATCHES_PER_REPLY, MAX_REPLY_BYTES};
use super::take;
use crate::{limits::REQUEST_DEADLINE, session::Session, trust::Trust, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_wire::{ActorUndoLog, MAX_FRAME};
use std::sync::Mutex;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    time::timeout,
};

pub(crate) const ACTOR_REQUEST: &[u8; 4] = b"MWA1";
const MAX_REPLY_FRAMES: usize = MAX_BATCHES_PER_REPLY + 1;

/// 可挂载到 [`crate::Server`] 的只读生物增量同步服务。
pub struct ActorSyncService {
    pub(crate) publication: Mutex<ActorPublication>,
}

impl ActorSyncService {
    /// 以初始发布器创建同步服务。
    pub fn new(publication: ActorPublication) -> Self {
        Self {
            publication: Mutex::new(publication),
        }
    }

    /// 对发布器执行一次更新（如推进生物并发布增量）。
    pub fn update<R>(&self, f: impl FnOnce(&mut ActorPublication) -> Result<R>) -> Result<R> {
        let mut guard = self
            .publication
            .lock()
            .map_err(|_| anyhow::anyhow!("actor publication unavailable"))?;
        f(&mut guard)
    }

    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let have_table = reader.read_u32_le().await?;
        let have_rev = reader.read_u64_le().await?;
        let frames =
            self.update(|pub_| pub_.updates_within(have_table, have_rev, MAX_REPLY_BYTES))?;
        let mut out = (frames.len() as u32).to_le_bytes().to_vec();
        for frame in frames {
            out.extend((frame.len() as u32).to_le_bytes());
            out.extend(frame);
        }
        Ok(out)
    }
}

/// 通过加密连接拉取增量生物名称表和差量的客户端入口。
pub async fn sync_actors(
    addr: std::net::SocketAddr,
    mode: Mode,
    trust: Trust,
    client: &mut ActorClient,
) -> Result<(Transport, usize)> {
    sync_actors_with(&Session::new(addr, trust), mode, client).await
}

/// 在调用方持有的会话上拉取，轮询时复用同一条连接。
pub async fn sync_actors_with(
    session: &Session,
    mode: Mode,
    client: &mut ActorClient,
) -> Result<(Transport, usize)> {
    let mut query = ACTOR_REQUEST.to_vec();
    query.extend(client.remote_table_len().to_le_bytes());
    query.extend(client.revision().to_le_bytes());
    let (transport, mut reply) = session.request(mode, &query).await?;
    let raw = timeout(REQUEST_DEADLINE, read_frames(&mut reply))
        .await
        .context("actor sync timed out")??;
    let count = apply_reply_frames(client, &raw)?;
    Ok((transport, count))
}

fn apply_reply_frames(client: &mut ActorClient, raw: &[u8]) -> Result<usize> {
    let mut rest = raw;
    let count = u32::from_le_bytes(take(&mut rest)?) as usize;
    ensure!(count <= MAX_REPLY_FRAMES, "too many actor frames");
    if count == 0 {
        ensure!(rest.is_empty(), "trailing actor sync bytes");
        return Ok(0);
    }
    let mut undo = ActorUndoLog::default();
    let res = (|| -> Result<()> {
        for _ in 0..count {
            let len = u32::from_le_bytes(take(&mut rest)?) as usize;
            ensure!(len <= MAX_FRAME, "oversized actor frame");
            let (frame, tail) = rest
                .split_at_checked(len)
                .context("truncated actor frame")?;
            rest = tail;
            client.apply_frame_logged(frame, &mut undo)?;
        }
        ensure!(rest.is_empty(), "trailing actor sync bytes");
        Ok(())
    })();
    if let Err(err) = res {
        client.rollback(&mut undo);
        return Err(err);
    }
    Ok(count)
}

async fn read_frames(reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let count = reader.read_u32_le().await?;
    ensure!(count as usize <= MAX_REPLY_FRAMES, "too many actor frames");
    let mut buf = count.to_le_bytes().to_vec();
    for _ in 0..count {
        let len = reader.read_u32_le().await? as usize;
        ensure!(len <= MAX_FRAME, "oversized actor frame");
        // 累计大小先检查再分配，不信任对端声明的长度。
        ensure!(
            buf.len() + 4 + len <= MAX_REPLY_BYTES,
            "actor reply exceeds budget"
        );
        buf.extend((len as u32).to_le_bytes());
        let start = buf.len();
        buf.resize(start + len, 0);
        reader.read_exact(&mut buf[start..]).await?;
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(frames: usize, len: usize) -> Vec<u8> {
        let mut out = (frames as u32).to_le_bytes().to_vec();
        for _ in 0..frames {
            out.extend((len as u32).to_le_bytes());
            out.extend(vec![0u8; len]);
        }
        out
    }

    #[tokio::test]
    async fn client_caps_cumulative_reply_size() {
        // 3 帧 × 1 MiB + 前缀 = 3 MiB + 16 字节，在预算内。
        let ok = reply(3, MAX_FRAME);
        assert!(read_frames(&mut ok.as_slice()).await.is_ok());
        // 4 帧 × 1 MiB 加上长度前缀已经超过 4 MiB，必须在读完前拒绝。
        let over = reply(4, MAX_FRAME);
        let error = read_frames(&mut over.as_slice()).await.unwrap_err();
        assert!(error.to_string().contains("budget"), "{error}");
    }

    fn pack_frames(frames: &[Vec<u8>]) -> Vec<u8> {
        let mut out = (frames.len() as u32).to_le_bytes().to_vec();
        for f in frames {
            out.extend((f.len() as u32).to_le_bytes());
            out.extend(f);
        }
        out
    }

    #[test]
    fn apply_reply_frames_handles_empty_and_rolls_back_cross_frame_failures() {
        use mw_runtime::NameTable;
        use mw_wire::{
            encode_actor_deltas, encode_actor_table, try_seal, ActorDeltaBatch, ActorKindTable,
            Kind, WireActorDelta, WIRE_VERSION,
        };

        let local = NameTable::from_names(vec!["base:alpha".into(), "base:beta".into()]).unwrap();
        let mut client = ActorClient::new(&local);
        assert_eq!(
            apply_reply_frames(&mut client, &pack_frames(&[])).unwrap(),
            0
        );
        assert_eq!(client.revision(), 0);
        assert_eq!(client.remote_table_len(), 0);

        let table_frame = try_seal(
            WIRE_VERSION,
            Kind::ActorTable,
            &encode_actor_table(&ActorKindTable {
                base_len: 0,
                names: vec!["base:alpha".into()],
            }),
        )
        .unwrap();
        let good_delta = try_seal(
            WIRE_VERSION,
            Kind::ActorDelta,
            &encode_actor_deltas(&ActorDeltaBatch {
                base_rev: 0,
                new_rev: 1,
                deltas: vec![WireActorDelta::Spawned {
                    id: 1,
                    kind_slot: 0,
                    pos_mm: [1, 2, 3],
                    vel_mm_s: [0, 0, 0],
                    yaw_mdeg: 0,
                }],
            }),
        )
        .unwrap();
        let bad_delta = try_seal(
            WIRE_VERSION,
            Kind::ActorDelta,
            &encode_actor_deltas(&ActorDeltaBatch {
                base_rev: 1,
                new_rev: 2,
                deltas: vec![WireActorDelta::Removed { id: 999 }],
            }),
        )
        .unwrap();
        let failed = pack_frames(&[table_frame.clone(), good_delta.clone(), bad_delta]);
        assert!(apply_reply_frames(&mut client, &failed).is_err());
        assert_eq!(client.remote_table_len(), 0);
        assert_eq!(client.revision(), 0);
        assert!(client.is_empty());

        // 末尾多余字节同样整次同步回滚。
        let mut trailing = pack_frames(&[table_frame, good_delta]);
        trailing.push(0xAA);
        assert!(apply_reply_frames(&mut client, &trailing).is_err());
        assert_eq!(client.remote_table_len(), 0);
        assert_eq!(client.revision(), 0);
        assert!(client.is_empty());
    }
}

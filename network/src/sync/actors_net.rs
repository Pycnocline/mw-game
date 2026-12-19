//! 生物种类名称表与增量位姿的加密传输服务与客户端拉取入口。

use super::actors::{ActorClient, ActorPublication, MAX_BATCHES_PER_REPLY};
use super::take;
use crate::{
    client::{connect, Channel},
    trust::Trust,
    Mode, Transport, DEADLINE,
};
use anyhow::{ensure, Context, Result};
use mw_wire::MAX_FRAME;
use std::sync::Mutex;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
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
        let frames = self.update(|pub_| pub_.updates_since(have_table, have_rev))?;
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
    let mut query = ACTOR_REQUEST.to_vec();
    query.extend(client.remote_table_len().to_le_bytes());
    query.extend(client.revision().to_le_bytes());
    let channel = connect(addr, mode, trust).await?;
    let (transport, raw) = timeout(DEADLINE, async {
        match channel {
            Channel::Quic(conn) => {
                let (mut send, mut recv) = conn.open_bi().await?;
                send.write_all(&query).await?;
                send.finish()?;
                Ok::<_, anyhow::Error>((Transport::Quic, read_frames(&mut recv).await?))
            }
            Channel::Tcp(mut stream) => {
                stream.write_all(&query).await?;
                stream.flush().await?;
                Ok((Transport::Tcp, read_frames(&mut stream).await?))
            }
        }
    })
    .await
    .context("actor sync timed out")??;
    let mut rest = raw.as_slice();
    let count = u32::from_le_bytes(take(&mut rest)?) as usize;
    ensure!(count <= MAX_REPLY_FRAMES, "too many actor frames");
    let mut staged = client.clone();
    for _ in 0..count {
        let len = u32::from_le_bytes(take(&mut rest)?) as usize;
        ensure!(len <= MAX_FRAME, "oversized actor frame");
        let (frame, tail) = rest
            .split_at_checked(len)
            .context("truncated actor frame")?;
        rest = tail;
        staged.apply_frame(frame)?;
    }
    ensure!(rest.is_empty(), "trailing actor sync bytes");
    *client = staged;
    Ok((transport, count))
}

async fn read_frames(reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let count = reader.read_u32_le().await?;
    ensure!(count as usize <= MAX_REPLY_FRAMES, "too many actor frames");
    let mut buf = count.to_le_bytes().to_vec();
    for _ in 0..count {
        let len = reader.read_u32_le().await? as usize;
        ensure!(len <= MAX_FRAME, "oversized actor frame");
        buf.extend((len as u32).to_le_bytes());
        let start = buf.len();
        buf.resize(start + len, 0);
        reader.read_exact(&mut buf[start..]).await?;
    }
    Ok(buf)
}

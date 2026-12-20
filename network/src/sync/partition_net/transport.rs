//! 分区同步的传输入口与回复字节上限。
use super::{codec::encode_scoped_request, msg::*, PartClient, PartReport};
use crate::dimension::DimScope;
use crate::{limits::REQUEST_DEADLINE, session::Session, trust::Trust, Mode, Transport};
use anyhow::{ensure, Result};
use mw_world::ChunkPos;
use std::net::SocketAddr;
use tokio::{io::AsyncReadExt, time::timeout};

/// 通过加密连接同步一批区块（每次新建会话）。
pub async fn sync_partition(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    ticket: [u8; 32],
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    sync_partition_with(&Session::new(addr, trust), mode, ticket, client, chunks).await
}

/// 在调用方持有的会话上同步主维度，轮询时复用同一条连接。
pub async fn sync_partition_with(
    session: &Session,
    mode: Mode,
    ticket: [u8; 32],
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    sync_partition_scoped(session, mode, ticket, &DimScope::main(), client, chunks).await
}

/// 带显式维度作用域的同步。权威端按玩家当前的维度与代次判定：代次过期报
/// [`crate::RequestError::StaleDimension`]，且不读取任何生物。
pub async fn sync_partition_scoped(
    session: &Session,
    mode: Mode,
    ticket: [u8; 32],
    scope: &DimScope,
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    ensure!(
        chunks.len() <= MAX_REQUEST_CHUNKS,
        "at most {MAX_REQUEST_CHUNKS} chunks per request"
    );
    let req = client.request(chunks);
    let query = encode_scoped_request(&ticket, scope, req.have_table, &req.items);
    let (transport, mut reply) = session.request(mode, &query).await?;
    let raw = read_reply(&mut reply, REQUEST_DEADLINE).await?;
    let report = client.apply(&req, &raw)?;
    Ok((transport, report))
}

/// 回复没有总长度前缀，读到流结束；总量先限制再收，不信任对端。
async fn read_reply(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
    deadline: std::time::Duration,
) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut bounded = reader.take(MAX_REPLY_BYTES as u64 + 1);
    timeout(deadline, bounded.read_to_end(&mut buf))
        .await
        .map_err(|_| crate::RequestError::Timeout)??;
    ensure!(buf.len() <= MAX_REPLY_BYTES, "actor reply exceeds budget");
    Ok(buf)
}

#[tokio::test]
async fn stalled_reply_body_reports_a_retryable_timeout() {
    use crate::RequestError;
    use tokio::io::AsyncWriteExt;

    let (mut tx, mut rx) = tokio::io::duplex(8);
    tx.write_all(&[1]).await.unwrap();
    let err = read_reply(&mut rx, std::time::Duration::ZERO)
        .await
        .unwrap_err();
    assert_eq!(RequestError::of(&err), Some(RequestError::Timeout));
}

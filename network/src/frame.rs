//! TCP 上的分帧：`类型 u8 · 载荷长度 u32（小端）· 载荷`。
//!
//! 一条连接同一时刻只有一个请求在途：客户端发 `REQ`，服务端回 `RESP`。`PING`/`PONG`
//! 用来确认连接存活，`CLOSE` 带一个应用层关闭码（`0` 正常，`2` 过载，`3` 服务端关机）。
//! `RESP` 的载荷是一个状态字节加回复体，与 QUIC 流上的回复相同。
use crate::limits::MAX_RESPONSE;
use anyhow::{ensure, Result};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub(crate) const REQ: u8 = 1;
pub(crate) const RESP: u8 = 2;
pub(crate) const PING: u8 = 3;
pub(crate) const PONG: u8 = 4;
pub(crate) const CLOSE: u8 = 5;

/// 关闭码：正常、过载、服务端关机。
pub(crate) const CLOSE_NORMAL: u8 = 0;
pub(crate) const CLOSE_OVERLOAD: u8 = 2;
pub(crate) const CLOSE_SHUTDOWN: u8 = 3;

pub(crate) async fn write(
    w: &mut (impl AsyncWrite + Unpin),
    kind: u8,
    payload: &[u8],
) -> std::io::Result<()> {
    write_parts(w, kind, &[], payload).await
}

/// 将状态和回复直接拼入最终帧，避免为添加一个状态字节再复制整份场景。
pub(crate) async fn write_reply(
    w: &mut (impl AsyncWrite + Unpin),
    status: u8,
    body: &[u8],
) -> std::io::Result<()> {
    write_parts(w, RESP, &[status], body).await
}

async fn write_parts(
    w: &mut (impl AsyncWrite + Unpin),
    kind: u8,
    prefix: &[u8],
    payload: &[u8],
) -> std::io::Result<()> {
    let size = prefix.len() + payload.len();
    let len = (size as u32).to_le_bytes();
    // 帧头与载荷合成一次写出：分两次写会触发 Nagle 与延迟确认，每个小请求多等约 40 毫秒。
    let mut frame = Vec::with_capacity(5 + size);
    frame.push(kind);
    frame.extend_from_slice(&len);
    frame.extend_from_slice(prefix);
    frame.extend_from_slice(payload);
    w.write_all(&frame).await?;
    w.flush().await
}

/// 读帧头。长度超过回复上限、类型未知都拒绝，不会按对端声明的长度分配内存。
pub(crate) async fn read_header(r: &mut (impl AsyncRead + Unpin)) -> Result<(u8, usize)> {
    let kind = r.read_u8().await?;
    read_header_rest(kind, r).await
}

/// 帧头第一个字节已经读到，读完剩下的长度字段并校验。
pub(crate) async fn read_header_rest(
    kind: u8,
    r: &mut (impl AsyncRead + Unpin),
) -> Result<(u8, usize)> {
    let len = r.read_u32_le().await? as usize;
    ensure!((REQ..=CLOSE).contains(&kind), "unknown frame type");
    ensure!(len <= MAX_RESPONSE, "frame too large");
    Ok((kind, len))
}

pub(crate) async fn read_payload(r: &mut (impl AsyncRead + Unpin), len: usize) -> Result<Vec<u8>> {
    let mut data = vec![0u8; len];
    r.read_exact(&mut data).await?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn round_trip_and_limits() {
        let mut wire = Vec::new();
        write(&mut wire, RESP, b"abc").await.unwrap();
        let mut input = wire.as_slice();
        let (kind, len) = read_header(&mut input).await.unwrap();
        assert_eq!((kind, len), (RESP, 3));
        assert_eq!(read_payload(&mut input, len).await.unwrap(), b"abc");

        let mut huge = vec![RESP];
        huge.extend(((MAX_RESPONSE + 1) as u32).to_le_bytes());
        assert!(read_header(&mut huge.as_slice()).await.is_err());
        assert!(read_header(&mut [9u8, 0, 0, 0, 0].as_slice())
            .await
            .is_err());
    }
}
